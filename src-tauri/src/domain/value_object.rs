//! 值对象：内容类型与内容指纹。
//! 无标识、不可变，以值相等。

use std::convert::Infallible;
use std::fmt;
use std::str::FromStr;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

/// URL 识别正则：匹配 http(s):// 或 www. 开头的串，用于落库标记与筛选
static URL_PATTERN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(?:https?://|www\.)[^\s<>]+").expect("URL 正则必须合法"));

/// 文本是否包含 URL（不做严格合法性校验）
///
/// # 参数
/// - `text`: 待检测的文本
///
/// # 返回
/// 匹配到 http(s):// 或 www. 开头的串返回 `true`，否则返回 `false`。
pub fn contains_url(text: &str) -> bool {
    URL_PATTERN.is_match(text)
}

/// 整段文本是否是单个 http(s) / www. 链接（内部不能有空白）。
/// 用于「打开条目」：只把真正的单条链接交给系统打开，避免把混合文本交给 ShellExecute。
///
/// # 参数
/// - `text`: 待判断的文本，首尾空白会被忽略
///
/// # 返回
/// 是单个链接时返回规范化 URL（`www.` 前缀补 `https://`），否则返回 `None`。
pub fn single_http_url(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        Some(trimmed.to_owned())
    } else if lower.starts_with("www.") {
        Some(format!("https://{trimmed}"))
    } else {
        None
    }
}

/// 剪贴板内容类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentKind {
    /// 文本内容（默认类型）
    #[default]
    Text,
    /// 图片内容
    Image,
}

impl ContentKind {
    /// 全部内容类型：遍历与校验的唯一来源，新增类型时同步扩展
    pub const ALL: [Self; 2] = [Self::Text, Self::Image];

    /// 内容类型的持久化字符串表示
    ///
    /// # 返回
    /// 文本返回 `"text"`，图片返回 `"image"`。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Image => "image",
        }
    }

    /// 是否为文本类型
    ///
    /// # 返回
    /// 是文本返回 `true`，否则返回 `false`。
    pub fn is_text(self) -> bool {
        matches!(self, Self::Text)
    }

    /// 是否为图片类型
    ///
    /// # 返回
    /// 是图片返回 `true`，否则返回 `false`。
    pub fn is_image(self) -> bool {
        matches!(self, Self::Image)
    }

    /// 是否需要单独的二进制附件（图片等）；新增类型时在此声明
    ///
    /// # 返回
    /// 需要独立附件（当前仅图片）返回 `true`，否则返回 `false`。
    pub fn has_attachment(self) -> bool {
        self.is_image()
    }

    /// 从持久化字符串还原类型，未知值回退 Text
    ///
    /// # 参数
    /// - `value`: 数据库或备份中的类型字符串
    ///
    /// # 返回
    /// `"image"` 映射为图片，其余一律回退为文本。
    pub fn from_value(value: &str) -> Self {
        match value {
            "image" => Self::Image,
            _ => Self::Text,
        }
    }
}

impl fmt::Display for ContentKind {
    /// 输出稳定的类型标识字符串，与数据库存储值一致。
    /// - `f`: 格式化输出目标
    /// - 返回：写入结果
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// 未知值回退 Text，与既有数据库行转换保持一致
impl FromStr for ContentKind {
    type Err = Infallible;

    /// 解析存储字符串；未知值回退 Text，错误类型不可达。
    /// - `value`: 数据库存储的类型字符串
    /// - 返回：解析后的内容类型，恒为 Ok
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Ok(match value {
            "image" => Self::Image,
            _ => Self::Text,
        })
    }
}

/// 内容指纹：用于去重比对（对内容字节做 FNV-1a 64 位哈希）
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentFingerprint(String);

impl ContentFingerprint {
    /// 从文本计算指纹（FNV-1a，用于文本去重）
    pub fn new(content: &str) -> Self {
        Self::from_bytes(content.as_bytes())
    }

    /// 从二进制数据计算指纹（图片去重）
    pub fn from_bytes(bytes: &[u8]) -> Self {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x100_0000_01b3);
        }
        Self(format!("{hash:016x}"))
    }

    /// 图片指纹：对解码后的 RGBA 像素做 MD5。
    /// 不能用 PNG 字节——剪贴板往返会被重新编码，字节不同而像素相同。
    pub fn from_image_pixels(pixels: &[u8]) -> Self {
        Self(format!("{:x}", md5::compute(pixels)))
    }

    /// 指纹的十六进制字符串形式，用于持久化与仓储比对
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// 历史列表筛选条件：SQL 侧与内存侧共用同一套口径。
///
/// 单独成值对象，让「取一页」和「取总数」两个查询复用同一份条件，
/// 避免翻页时每页都重算一次总数。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HistoryFilter {
    /// 内容模糊匹配；None 表示不按关键词过滤
    pub keyword: Option<String>,
    /// 内容类型；None 表示不限
    pub kind: Option<ContentKind>,
    /// 只看含 URL 的文本条目
    pub url_only: bool,
    /// 只看挂有指定标签的条目；None 表示不限标签
    pub tag: Option<String>,
}

/// 图片元数据值对象
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageMeta {
    pub width: u32,
    pub height: u32,
    /// PNG 缩略图的 base64 data URL（供前端直接展示）
    pub thumbnail: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FromStr 与 Display 两个 trait 实现共享回退语义。
    #[test]
    fn content_kind_traits_keep_fallback() {
        assert_eq!("image".parse::<ContentKind>().unwrap(), ContentKind::Image);
        assert_eq!("unknown".parse::<ContentKind>().unwrap(), ContentKind::Text);
        assert_eq!(ContentKind::Image.to_string(), "image");
    }

    /// 各 ContentKind 的 as_str 与 from_value 互逆。
    #[test]
    fn content_kind_all_round_trips() {
        for kind in ContentKind::ALL {
            assert_eq!(kind.as_str().parse::<ContentKind>().unwrap(), kind);
        }
        assert!(ContentKind::Image.has_attachment());
        assert!(!ContentKind::Text.has_attachment());
    }

    /// 单链接值对象拒绝包含多个 URL 的输入。
    #[test]
    fn single_http_url_only_accepts_one_link() {
        assert_eq!(
            single_http_url(" https://example.com/a ").as_deref(),
            Some("https://example.com/a")
        );
        assert_eq!(
            single_http_url("www.example.com").as_deref(),
            Some("https://www.example.com")
        );
        assert!(single_http_url("看这个 https://example.com").is_none());
        assert!(single_http_url("file:///C:/Windows/System32/calc.exe https://x.com").is_none());
        assert!(single_http_url("").is_none());
    }
}
