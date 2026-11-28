//! 剪贴板访问实现：基于 arboard 的文本与图片读写。
//! 只封装 IO，不含业务规则；监听循环在 application 层编排。

use arboard::Clipboard;
use std::borrow::Cow;
use std::sync::{Arc, Mutex, MutexGuard};

use crate::application::port::{ClipboardMeta, ClipboardPort, RawClipboardImage};

/// 系统剪贴板访问器。arboard 的 Clipboard 非 Sync，用 Arc<Mutex> 包装以便跨线程共享。
#[derive(Clone)]
pub struct SystemClipboard {
    /// 共享的 arboard 剪贴板实例；`Mutex` 保证跨线程串行访问，`Arc` 支持克隆共享。
    inner: Arc<Mutex<Clipboard>>,
}

impl SystemClipboard {
    /// 初始化系统剪贴板后端，失败时返回可读错误（如平台无剪贴板支持）。
    ///
    /// # 返回
    /// `Ok(Self)` 为可跨线程共享的访问器；`Err` 为初始化失败原因。
    pub fn new() -> Result<Self, String> {
        let clipboard = Clipboard::new().map_err(|e| format!("初始化剪贴板失败: {e}"))?;
        Ok(Self {
            inner: Arc::new(Mutex::new(clipboard)),
        })
    }

    /// 锁中毒后继续使用内部数据：剪贴板是独立资源，没必要因为一次 panic 永久失效
    ///
    /// # 返回
    /// 剪贴板互斥锁的守卫，用于读写底层 `Clipboard`。
    fn lock(&self) -> MutexGuard<'_, Clipboard> {
        self.inner.lock().unwrap_or_else(|poisoned| {
            log::warn!("剪贴板锁已中毒，继续使用内部数据");
            poisoned.into_inner()
        })
    }

    /// 读取剪贴板文本；剪贴板无文本或为空时返回 None
    ///
    /// # 返回
    /// `Some(text)` 为非空文本；内容为其他类型或读取失败时为 `None`。
    pub fn read_text(&self) -> Option<String> {
        let mut clipboard = self.lock();
        match clipboard.get_text() {
            Ok(text) if !text.is_empty() => Some(text),
            _ => None,
        }
    }

    /// 写入文本到剪贴板
    ///
    /// # 参数
    /// - `text`: 要写入的 UTF-8 文本内容。
    ///
    /// # 返回
    /// `Ok(())` 表示写入成功；`Err` 为系统剪贴板错误。
    pub fn write_text(&self, text: &str) -> Result<(), String> {
        let mut clipboard = self.lock();
        clipboard.set_text(text).map_err(|e| format!("写入剪贴板失败: {e}"))
    }

    /// 阶段一：只读原始 RGBA 像素，不编码；重复图片轮询的成本降到一次读取 + MD5
    ///
    /// # 返回
    /// `Some(RawClipboardImage)` 含宽高与 RGBA 像素；剪贴板无图片、尺寸非法或读取失败时为 `None`。
    pub fn read_image_pixels(&self) -> Option<RawClipboardImage> {
        let mut clipboard = self.lock();
        let image = clipboard.get_image().ok()?;
        let width = u32::try_from(image.width).ok()?;
        let height = u32::try_from(image.height).ok()?;
        if width == 0 || height == 0 {
            return None;
        }
        Some(RawClipboardImage {
            width,
            height,
            pixels: image.bytes.into_owned(),
        })
    }

    /// 把 PNG 数据写回剪贴板：先按大小限制解码为 RGBA，再交给 `arboard` 设为图片。
    ///
    /// # 参数
    /// - `png`: 待写入的 PNG 字节流。
    ///
    /// # 返回
    /// `Ok(())` 表示写入成功；`Err` 为解码或系统剪贴板错误。
    pub fn write_image(&self, png: &[u8]) -> Result<(), String> {
        let decoded = super::image_codec::decode_png_limited(png).map_err(|e| format!("解码图片失败: {e}"))?;
        let rgba = decoded.to_rgba8();
        let (width, height) = (rgba.width() as usize, rgba.height() as usize);

        let mut clipboard = self.lock();
        clipboard
            .set_image(arboard::ImageData {
                width,
                height,
                bytes: Cow::Owned(rgba.into_raw()),
            })
            .map_err(|e| format!("写入图片失败: {e}"))
    }
}

impl ClipboardPort for SystemClipboard {
    /// 端口转发到同名固有方法，读取剪贴板文本。
    ///
    /// # 返回
    /// `Some(text)` 为非空文本，否则 `None`。
    fn read_text(&self) -> Option<String> {
        SystemClipboard::read_text(self)
    }

    /// 端口转发到同名固有方法，读取原始图片像素。
    ///
    /// # 返回
    /// `Some(RawClipboardImage)` 为图片数据，否则 `None`。
    fn read_image_pixels(&self) -> Option<RawClipboardImage> {
        SystemClipboard::read_image_pixels(self)
    }

    /// 端口转发到同名固有方法，写入文本。
    ///
    /// # 参数
    /// - `text`: 要写入的文本。
    ///
    /// # 返回
    /// 写入成功为 `Ok(())`，否则为错误信息。
    fn write_text(&self, text: &str) -> Result<(), String> {
        SystemClipboard::write_text(self, text)
    }

    /// 端口转发到同名固有方法，写入 PNG 图片。
    ///
    /// # 参数
    /// - `png`: PNG 字节流。
    ///
    /// # 返回
    /// 写入成功为 `Ok(())`，否则为错误信息。
    fn write_image(&self, png: &[u8]) -> Result<(), String> {
        SystemClipboard::write_image(self, png)
    }

    /// 读取剪贴板变更序号，供轮询端跳过无变化的重复读取。
    ///
    /// # 返回
    /// `Some(序号)` 表示内容可能变化，由调用方进一步比较；`None` 表示平台不支持、需退回内容比对。
    fn change_token(&self) -> Option<u64> {
        change_token()
    }

    /// 读取 HTML 富文本与复制来源（应用名、窗口标题）。
    ///
    /// # 返回
    /// 各字段采集失败时为 None，不影响主内容捕获。
    fn read_meta(&self) -> ClipboardMeta {
        let html = {
            let mut clipboard = self.lock();
            clipboard.get().html().ok().filter(|s| !s.is_empty())
        };
        let (source_app, source_title) = foreground_info();
        ClipboardMeta {
            html,
            source_app,
            source_title,
        }
    }
}

/// Windows 提供剪贴板变更序号：一次系统调用即可判断内容是否变过，
/// 避免每 400ms 把图片像素整块读出来做 MD5。其他平台返回 None。
///
/// # 返回
/// `Some(序号)` 为当前剪贴板序列号（非 0）；序号为 0 或获取失败时为 `None`。
#[cfg(windows)]
fn change_token() -> Option<u64> {
    use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;
    let sequence = unsafe { GetClipboardSequenceNumber() };
    (sequence != 0).then_some(u64::from(sequence))
}

/// 非 Windows 平台没有剪贴板序号 API，空实现让上层统一走内容比对降级路径。
///
/// # 返回
/// 恒为 `None`。
#[cfg(not(windows))]
fn change_token() -> Option<u64> {
    None
}

/// Windows 读取前台窗口的应用名与标题，作为复制来源。
/// 本应用的窗口失焦即隐藏，因此捕获时前台窗口通常是用户正在复制的程序。
///
/// # 返回
/// `(应用名, 窗口标题)`，各自采集失败时为 None。
#[cfg(windows)]
fn foreground_info() -> (Option<String>, Option<String>) {
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId};

    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return (None, None);
        }

        // 窗口标题：UTF-16 缓冲，GetWindowTextW 返回实际写入的字符数
        let mut title_buf = [0u16; 512];
        let title_len = GetWindowTextW(hwnd, &mut title_buf) as usize;
        let title = if title_len > 0 {
            let text = String::from_utf16_lossy(&title_buf[..title_len.min(title_buf.len())]);
            let trimmed = text.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_owned())
        } else {
            None
        };

        // 应用名：进程文件路径的文件名部分（如 chrome.exe）
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let app = if pid != 0 {
            match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                Ok(process) => {
                    let mut name_buf = [0u16; 260];
                    let mut size = name_buf.len() as u32;
                    let result = QueryFullProcessImageNameW(
                        process,
                        PROCESS_NAME_FORMAT(0),
                        windows::core::PWSTR(name_buf.as_mut_ptr()),
                        &mut size,
                    );
                    let _ = windows::Win32::Foundation::CloseHandle(process);
                    if result.is_ok() && size > 0 {
                        let full = String::from_utf16_lossy(&name_buf[..(size as usize).min(name_buf.len())]);
                        full.rsplit(['\\', '/']).next().map(|name| name.to_owned())
                    } else {
                        None
                    }
                }
                Err(_) => None,
            }
        } else {
            None
        };

        (app, title)
    }
}

/// 非 Windows 平台暂不采集来源信息，让上层统一走 None 降级。
///
/// # 返回
/// 恒为 `(None, None)`。
#[cfg(not(windows))]
fn foreground_info() -> (Option<String>, Option<String>) {
    (None, None)
}
