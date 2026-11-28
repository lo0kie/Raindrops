//! 图片编解码：剪贴板捕获与备份导入共用同一套指纹、缩略图和 data URL 口径。
//! 所有解码入口都带尺寸/内存上限，避免超大图片或 PNG 炸弹拖垮进程。

use std::io::Cursor;

use base64::Engine;
use image::codecs::png::PngEncoder;
use image::{DynamicImage, ExtendedColorType, ImageEncoder, RgbaImage};

use crate::application::port::{ClipboardImage, ImageCodecPort, PreparedImage, RawClipboardImage};
use crate::domain::value_object::{ContentFingerprint, ImageMeta};

/// 缩略图单边最大像素数，超过后等比缩放。
const THUMB_MAX: u32 = 160;
/// 图片单边上限
const MAX_IMAGE_DIMENSION: u32 = 8192;
/// 图片总像素上限（RGBA 约 160MB）
const MAX_IMAGE_PIXELS: u64 = 40_000_000;
/// 解码器单次可用内存上限
const MAX_DECODE_ALLOC: u64 = 256 * 1024 * 1024;

/// 带限制地解码 PNG；剪贴板写回与备份导入共用。
/// 解码前设置宽高/内存上限，解码后再校验像素总量，防御 PNG 炸弹。
///
/// # 参数
/// - `png`: PNG 编码的字节流。
///
/// # 返回
/// `Ok(DynamicImage)` 为解码结果；`Err` 为格式错误、尺寸/内存超限等信息。
pub(crate) fn decode_png_limited(png: &[u8]) -> Result<DynamicImage, String> {
    let mut reader = image::ImageReader::with_format(Cursor::new(png), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_DIMENSION);
    limits.max_image_height = Some(MAX_IMAGE_DIMENSION);
    limits.max_alloc = Some(MAX_DECODE_ALLOC);
    reader.limits(limits);
    let decoded = reader.decode().map_err(|e| format!("解析图片失败: {e}"))?;
    ensure_dimensions(decoded.width(), decoded.height())?;
    Ok(decoded)
}

/// 校验图片尺寸与总像素是否在上限内，供所有解码/编码入口共用。
///
/// # 参数
/// - `width`: 图片宽度（像素）。
/// - `height`: 图片高度（像素）。
///
/// # 返回
/// `Ok(())` 表示尺寸合规；`Err` 说明为 0 尺寸、单边超限或总像素超限。
fn ensure_dimensions(width: u32, height: u32) -> Result<(), String> {
    if width == 0 || height == 0 {
        return Err("图片尺寸为 0".to_owned());
    }
    if width > MAX_IMAGE_DIMENSION || height > MAX_IMAGE_DIMENSION {
        return Err(format!(
            "图片尺寸超出限制（{width}×{height}，单边上限 {MAX_IMAGE_DIMENSION}）"
        ));
    }
    if u64::from(width) * u64::from(height) > MAX_IMAGE_PIXELS {
        return Err(format!("图片像素过多（{width}×{height}）"));
    }
    Ok(())
}

/// 图片编解码实现：统一 PNG 编码、缩略图与指纹口径，并为解码设置尺寸/内存上限。
pub struct SystemImageCodec;

impl SystemImageCodec {
    /// 把 RGBA 图像编码为原图 PNG + 缩略图 PNG，并生成前端可直接展示的 data URL。
    ///
    /// # 参数
    /// - `full`: 已解码的完整 RGBA 动态图像。
    /// - `width`: 原图宽度，需与 `full` 的像素数据一致。
    /// - `height`: 原图高度，需与 `full` 的像素数据一致。
    ///
    /// # 返回
    /// `Ok(ClipboardImage)` 含原图/缩略图字节与缩略图 data URL；`Err` 为 PNG 编码失败信息。
    fn encode_rgba(full: &DynamicImage, width: u32, height: u32) -> Result<ClipboardImage, String> {
        let mut png = Vec::new();
        PngEncoder::new(&mut png)
            .write_image(full.as_bytes(), width, height, ExtendedColorType::Rgba8)
            .map_err(|e| format!("生成 PNG 失败: {e}"))?;

        let thumb = full.thumbnail(THUMB_MAX, THUMB_MAX);
        let (tw, th) = (thumb.width(), thumb.height());
        let mut thumb_png = Vec::new();
        PngEncoder::new(&mut thumb_png)
            .write_image(thumb.as_bytes(), tw, th, ExtendedColorType::Rgba8)
            .map_err(|e| format!("生成缩略图失败: {e}"))?;

        Ok(ClipboardImage {
            width,
            height,
            thumbnail: png_to_data_url(&thumb_png),
            png,
            thumb_png,
        })
    }
}

impl ImageCodecPort for SystemImageCodec {
    /// 校验剪贴板原始像素尺寸后编码为原图与缩略图 PNG。
    ///
    /// # 参数
    /// - `raw`: 剪贴板读取的原始 RGBA 像素、宽高。
    ///
    /// # 返回
    /// `Ok(ClipboardImage)` 为编码结果；`Err` 为尺寸非法、像素数不匹配或编码失败信息。
    fn encode_pixels(&self, raw: RawClipboardImage) -> Result<ClipboardImage, String> {
        ensure_dimensions(raw.width, raw.height)?;
        let rgba =
            RgbaImage::from_raw(raw.width, raw.height, raw.pixels).ok_or_else(|| "图片像素尺寸不匹配".to_owned())?;
        let full = DynamicImage::ImageRgba8(rgba);
        Self::encode_rgba(&full, raw.width, raw.height)
    }

    /// 限制解码备份 PNG，按解码像素计算内容指纹，并生成缩略图与图片元信息。
    ///
    /// # 参数
    /// - `png`: 备份文件中读出的 PNG 字节流。
    ///
    /// # 返回
    /// `Ok(PreparedImage)` 含指纹、宽高、缩略图 data URL 与缩略图字节；`Err` 为解码或编码失败信息。
    fn prepare_png(&self, png: &[u8]) -> Result<PreparedImage, String> {
        let decoded = decode_png_limited(png)?;
        let rgba = decoded.to_rgba8();
        let (width, height) = (rgba.width(), rgba.height());
        let full = DynamicImage::ImageRgba8(rgba);
        let fingerprint = ContentFingerprint::from_image_pixels(full.as_bytes())
            .as_str()
            .to_owned();

        let encoded = Self::encode_rgba(&full, width, height)?;
        Ok(PreparedImage {
            fingerprint,
            meta: ImageMeta {
                width,
                height,
                thumbnail: encoded.thumbnail,
            },
            thumb_png: encoded.thumb_png,
        })
    }
}

/// 把 PNG 字节转为 data URL（供前端展示缩略图）。
///
/// # 参数
/// - `png`: 待编码的 PNG 字节流。
///
/// # 返回
/// 形如 `data:image/png;base64,...` 的字符串，可直接作为前端 `img.src`。
pub fn png_to_data_url(png: &[u8]) -> String {
    let encoded = base64::engine::general_purpose::STANDARD.encode(png);
    format!("data:image/png;base64,{encoded}")
}
