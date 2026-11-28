//! 实体：剪贴板条目。
//! 有唯一标识、有生命周期，携带领域行为（置顶切换）。

use serde::{Deserialize, Serialize};

use crate::domain::value_object::{ContentFingerprint, ContentKind, ImageMeta};

/// 剪贴板条目实体
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipboardItem {
    /// 条目主键，由仓储分配（未持久化时为 0）
    pub id: i64,
    /// 文本内容，或图片的描述文本（便于搜索/显示）
    pub content: String,
    /// 内容类型：文本或图片
    pub kind: ContentKind,
    /// 内容指纹，用于去重比对
    pub fingerprint: String,
    /// 是否置顶：置顶条目在列表中优先展示
    pub pinned: bool,
    /// Unix 毫秒时间戳
    pub created_at: i64,
    /// 图片条目的元数据（文本条目为 None）
    pub image_meta: Option<ImageMeta>,
    /// 复制时所在应用名（Windows 取前台进程文件名），采集不到为 None
    pub source_app: Option<String>,
    /// 复制时所在窗口标题，采集不到为 None
    pub source_title: Option<String>,
    /// 原始 HTML 富文本（仅文本条目可能有），纯文本为 None
    pub html: Option<String>,
    /// 用户自定义标签名列表（按名称排序），无标签为空
    pub tags: Vec<String>,
}

impl ClipboardItem {
    /// 从一段文本构造待持久化条目（id 由仓储分配，故用 0 占位）
    ///
    /// # 参数
    /// - `content`: 文本内容，同时作为指纹计算依据
    ///
    /// # 返回
    /// 文本类型条目：未置顶、创建时间为当前时刻、无图片元数据。
    pub fn new_text(content: String) -> Self {
        let fingerprint = ContentFingerprint::new(&content);
        Self {
            id: 0,
            content,
            kind: ContentKind::Text,
            fingerprint: fingerprint.as_str().to_owned(),
            pinned: false,
            created_at: now_millis(),
            image_meta: None,
            source_app: None,
            source_title: None,
            html: None,
            tags: Vec::new(),
        }
    }

    /// 从图片数据构造条目：fingerprint 基于原始字节，content 为可搜索的描述
    ///
    /// # 参数
    /// - `fingerprint`: 由解码像素计算出的图片指纹
    /// - `meta`: 图片宽高与缩略图元数据
    ///
    /// # 返回
    /// 图片类型条目：描述文本为「宽×高」、未置顶、创建时间为当前时刻。
    pub fn new_image(fingerprint: &ContentFingerprint, meta: ImageMeta) -> Self {
        Self {
            id: 0,
            content: format!("{}×{}", meta.width, meta.height),
            kind: ContentKind::Image,
            fingerprint: fingerprint.as_str().to_owned(),
            pinned: false,
            created_at: now_millis(),
            image_meta: Some(meta),
            source_app: None,
            source_title: None,
            html: None,
            tags: Vec::new(),
        }
    }

    /// 切换置顶状态（领域行为）
    ///
    /// # 返回
    /// 无返回值；直接翻转当前条目的 `pinned` 字段。
    pub fn toggle_pin(&mut self) {
        self.pinned = !self.pinned;
    }
}

/// 自定义标签实体：用户给历史条目打的标记，名称全局唯一。
/// `item_count` 为派生值（查询时统计），不落库。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tag {
    /// 标签主键，由仓储分配
    pub id: i64,
    /// 标签名（全局唯一，前后去空白）
    pub name: String,
    /// 可选颜色（约定 `#rrggbb`，由用例层校验）
    pub color: Option<String>,
    /// 挂有该标签的条目数，查询时统计得出
    pub item_count: i64,
}

/// 当前 Unix 毫秒时间戳（领域层只依赖标准库）
///
/// # 返回
/// 当前时间距 Unix 纪元的毫秒数；时钟早于纪元时返回 0，溢出时取 `i64::MAX`。
pub fn now_millis() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 验证新建文本条目默认未置顶，且两次切换后回到原状态。
    #[test]
    fn toggle_pin_flips_state() {
        let mut item = ClipboardItem::new_text("hello".to_owned());
        assert!(!item.pinned);
        item.toggle_pin();
        assert!(item.pinned);
        item.toggle_pin();
        assert!(!item.pinned);
    }
}
