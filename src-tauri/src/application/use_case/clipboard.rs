//! 剪贴板历史相关用例：查询、复制、预览、打开、置顶、删除与捕获。

use std::convert::Infallible;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use crate::application::service::AppState;
use crate::domain::entity::ClipboardItem;
use crate::domain::value_object::{ContentKind, HistoryFilter, single_http_url};

/// 前端筛选值对应的查询口径
enum KindFilter {
    /// 不限内容类型
    All,
    /// 只看文本条目
    Text,
    /// 只看图片条目
    Image,
    /// 只看含 URL 的文本条目
    Url,
}

/// 未知值回退 All；Err 为 Infallible，便于直接配合 parse 使用
impl FromStr for KindFilter {
    type Err = Infallible;

    /// 把前端筛选字符串解析为查询口径。
    ///
    /// # 参数
    /// - `value`: 前端传入的类型字符串（`text` / `image` / `url`）
    ///
    /// # 返回
    /// 恒为 `Ok`；未知值回退为 `All`。
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Ok(match value {
            "text" => Self::Text,
            "image" => Self::Image,
            "url" => Self::Url,
            _ => Self::All,
        })
    }
}

/// 分页查询历史：取页与统计拆开，翻页时不再重复 COUNT
///
/// # 参数
/// - `state`: 应用共享状态，提供历史仓储
/// - `keyword`: 前端传入的关键词，首尾空白会被忽略
/// - `kind`: 前端传入的类型筛选值，未知值视为全部
/// - `offset`: 分页偏移量，负数按 0 处理
/// - `limit`: 每页条数，被夹到 1..=500 之间
///
/// # 返回
/// 当前页的条目列表；仓储查询失败返回错误信息。
pub fn list_history_page(
    state: &AppState,
    keyword: &str,
    kind: &str,
    offset: i64,
    limit: i64,
    tag: Option<&str>,
) -> Result<Vec<ClipboardItem>, String> {
    let filter = history_filter(keyword, kind, tag);
    // limit 做边界保护，避免前端传异常值
    state.repository.page(&filter, offset.max(0), limit.clamp(1, 500))
}

/// 当前筛选条件下的总条数；只在首屏与筛选变化时调用
///
/// # 参数
/// - `state`: 应用共享状态，提供历史仓储
/// - `keyword`: 前端传入的关键词，首尾空白会被忽略
/// - `kind`: 前端传入的类型筛选值，未知值视为全部
///
/// # 返回
/// 满足筛选条件的条目总数；仓储查询失败返回错误信息。
pub fn count_history(state: &AppState, keyword: &str, kind: &str, tag: Option<&str>) -> Result<i64, String> {
    state.repository.count(&history_filter(keyword, kind, tag))
}

/// 前端筛选值 → 仓储筛选条件
///
/// # 参数
/// - `keyword`: 前端传入的关键词，trim 后为空则视为不过滤
/// - `kind`: 前端传入的类型筛选值，未知值回退为不限类型
///
/// # 返回
/// 供分页与计数复用的仓储筛选条件。
fn history_filter(keyword: &str, kind: &str, tag: Option<&str>) -> HistoryFilter {
    let keyword = keyword.trim();
    let keyword = (!keyword.is_empty()).then(|| keyword.to_owned());
    // 标签名 trim 后为空视为不限，避免前端传空白串时筛出空结果
    let tag = tag.map(str::trim).filter(|name| !name.is_empty()).map(str::to_owned);
    match kind.parse::<KindFilter>().unwrap_or(KindFilter::All) {
        KindFilter::All => HistoryFilter {
            keyword,
            kind: None,
            url_only: false,
            tag,
        },
        KindFilter::Text => HistoryFilter {
            keyword,
            kind: Some(ContentKind::Text),
            url_only: false,
            tag,
        },
        KindFilter::Image => HistoryFilter {
            keyword,
            kind: Some(ContentKind::Image),
            url_only: false,
            tag,
        },
        KindFilter::Url => HistoryFilter {
            keyword,
            kind: None,
            url_only: true,
            tag,
        },
    }
}

/// 复制条目到剪贴板
///
/// # 参数
/// - `state`: 应用共享状态，提供仓储与捕获器
/// - `id`: 待复制条目的主键
///
/// # 返回
/// 复制成功返回 `Ok(())`；条目不存在、图片数据缺失或写剪贴板失败返回错误信息。
pub fn copy_to_clipboard(state: &AppState, id: i64) -> Result<(), String> {
    let item = state
        .repository
        .get_by_id(id)?
        .ok_or_else(|| format!("条目 {id} 不存在"))?;
    state.capture.copy_item(&item)?;
    log::debug!("复制条目 id={id}（{:?}）到剪贴板", item.kind);
    Ok(())
}

/// 复制任意文本到剪贴板（分词结果等非原始条目内容）
///
/// # 参数
/// - `state`: 应用共享状态，提供捕获器的写回能力
/// - `text`: 待复制的文本；为空时捕获器直接跳过
///
/// # 返回
/// 写回成功返回 `Ok(())`；剪贴板写入失败返回错误信息。
pub fn copy_text(state: &AppState, text: &str) -> Result<(), String> {
    log::debug!("复制派生文本，长度 {} 字符", text.chars().count());
    state.capture.copy_text(text)
}

/// 读取原图 PNG 字节，供表现层按需转成 data URL
///
/// # 参数
/// - `state`: 应用共享状态，提供仓储的图片读取能力
/// - `id`: 待读取图片条目的主键
///
/// # 返回
/// 有图片时返回 PNG 字节；条目无图片返回 `None`；读取失败返回错误信息。
pub fn get_image_png(state: &AppState, id: i64) -> Result<Option<Vec<u8>>, String> {
    let png = state.repository.get_image_png(id)?;
    log::debug!("读取原图 id={id}，{} 字节", png.as_ref().map_or(0, Vec::len));
    Ok(png)
}

/// 打开条目的目标：本地文件或 URL
pub enum OpenTarget {
    /// 已导出到本地的临时文件路径（图片或文本）
    Path(PathBuf),
    /// 单个 http(s) 链接，交给系统浏览器打开
    Url(String),
}

/// 准备「打开条目」所需的目标：图片导出为临时 PNG，文本 URL 直接打开，其余导出为临时 txt。
/// 只做 IO 与编排，实际调用系统应用由 presentation 层完成。
///
/// # 参数
/// - `state`: 应用共享状态，提供仓储与文件写入能力
/// - `cache_dir`: 临时文件目录，导出文件写入此处
/// - `id`: 待打开条目的主键
///
/// # 返回
/// 返回打开目标（本地路径或 URL）；条目不存在、图片数据缺失或导出失败返回错误信息。
pub fn open_item(state: &AppState, cache_dir: &Path, id: i64) -> Result<OpenTarget, String> {
    let item = state
        .repository
        .get_by_id(id)?
        .ok_or_else(|| format!("条目 {id} 不存在"))?;
    match item.kind {
        ContentKind::Image => {
            let png = state
                .repository
                .get_image_png(item.id)?
                .ok_or_else(|| "图片数据不存在".to_owned())?;
            state.file_storage.ensure_dir(cache_dir)?;
            let path = cache_dir.join(format!("clipboard-{id}.png"));
            state
                .file_storage
                .write(&path, &png)
                .map_err(|e| format!("导出图片失败: {e}"))?;
            log::debug!("打开图片条目 id={id}，已导出到 {}", path.display());
            Ok(OpenTarget::Path(path))
        }
        ContentKind::Text => {
            let text = item.content.trim();
            if let Some(url) = single_http_url(text) {
                log::debug!("打开链接条目 id={id}");
                return Ok(OpenTarget::Url(url));
            }
            state.file_storage.ensure_dir(cache_dir)?;
            let path = cache_dir.join(format!("clipboard-{id}.txt"));
            state
                .file_storage
                .write(&path, item.content.as_bytes())
                .map_err(|e| format!("导出文本失败: {e}"))?;
            log::debug!("打开文本条目 id={id}，已导出到 {}", path.display());
            Ok(OpenTarget::Path(path))
        }
    }
}

/// 切换置顶
///
/// # 参数
/// - `state`: 应用共享状态，提供仓储
/// - `id`: 待切换条目的主键
///
/// # 返回
/// 切换成功返回 `Ok(())`；条目不存在或更新失败返回错误信息。
pub fn toggle_pin(state: &AppState, id: i64) -> Result<(), String> {
    let item = state
        .repository
        .get_by_id(id)?
        .ok_or_else(|| format!("条目 {id} 不存在"))?;
    let pinned = !item.pinned;
    state.repository.set_pinned(id, pinned)?;
    log::debug!("条目 id={id} 置顶状态改为 {pinned}");
    Ok(())
}

/// 删除条目：先记下指纹并抑制捕获，避免当前剪贴板内容被轮询再次插回
///
/// # 参数
/// - `state`: 应用共享状态，提供仓储与捕获抑制
/// - `id`: 待删除条目的主键
///
/// # 返回
/// 删除成功返回 `Ok(())`；仓储删除失败返回错误信息。
pub fn delete_item(state: &AppState, id: i64) -> Result<(), String> {
    if let Some(item) = state.repository.get_by_id(id)? {
        state.capture.suppress(&item.fingerprint);
    }
    state.repository.delete(id)?;
    log::debug!("已删除条目 id={id}");
    Ok(())
}

/// 按给定 id 顺序重排历史
///
/// # 参数
/// - `state`: 应用共享状态，提供仓储
/// - `ordered_ids`: 期望的条目顺序，索引即新的排序值
///
/// # 返回
/// 重排成功返回 `Ok(())`；仓储更新失败返回错误信息。
pub fn reorder_history(state: &AppState, ordered_ids: &[i64]) -> Result<(), String> {
    log::debug!("重排历史，共 {} 条", ordered_ids.len());
    state.repository.reorder(ordered_ids)
}

/// 清空历史：抑制当前所有条目指纹，避免被轮询重新捕获
///
/// # 参数
/// - `state`: 应用共享状态，提供仓储、历史上限与捕获抑制
///
/// # 返回
/// 清空成功返回 `Ok(())`；读取指纹或清空失败返回错误信息。
pub fn clear_history(state: &AppState) -> Result<(), String> {
    // 只读指纹列，不加载正文与缩略图
    let fingerprints = state.repository.fingerprints(state.max_items())?;
    for fingerprint in &fingerprints {
        state.capture.suppress(fingerprint);
    }
    state.repository.clear()?;
    log::debug!("已清空历史，抑制 {} 条指纹", fingerprints.len());
    Ok(())
}

/// 手动触发一次剪贴板捕获（前端可调用，也供监听循环复用）
///
/// # 参数
/// - `state`: 应用共享状态，提供捕获器
///
/// # 返回
/// `Ok(true)` 表示捕获到新条目，`Ok(false)` 表示内容未变或被抑制；捕获失败返回错误信息。
pub fn capture_once(state: &AppState) -> Result<bool, String> {
    Ok(state.capture.capture()?.is_some())
}
