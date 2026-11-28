//! 领域服务：设置项的领域定义与默认值。
//! 纯领域逻辑，不依赖 IO。

use std::collections::HashMap;
use std::convert::Infallible;
use std::fmt;
use std::str::FromStr;
use std::sync::OnceLock;

use serde::Deserialize;

/// 设置键常量
pub mod keys {
    /// 配色风格（旧库键 `theme`，由迁移改写）
    pub const COLOR_STYLE: &str = "color_style";
    /// 排版预设 id（参数在前端 layouts.json，后端只做字符串校验）
    pub const LAYOUT: &str = "layout";
    /// 历史保留条数上限
    pub const MAX_ITEMS: &str = "max_items";
    /// 开机自启开关
    pub const AUTO_START: &str = "auto_start";
    /// 背景模糊开关
    pub const BACKGROUND_BLUR: &str = "background_blur";
    /// 界面语言
    pub const LANGUAGE: &str = "language";
    /// 是否跟随鼠标显示窗口
    pub const SHOW_AT_CURSOR: &str = "show_at_cursor";
    /// 列表字号
    pub const FONT_SIZE: &str = "font_size";
    /// 卡片圆角
    pub const CORNER_RADIUS: &str = "corner_radius";
    /// 列表项间距
    pub const LIST_GAP: &str = "list_gap";
    /// 列表内容左右边距
    pub const LIST_PADDING: &str = "list_padding";
    /// 显示/隐藏快捷键
    pub const TOGGLE_SHORTCUT: &str = "toggle_shortcut";
    /// 是否隐藏托盘图标
    pub const HIDE_TRAY_ICON: &str = "hide_tray_icon";
    /// 是否显示悬停预览
    pub const SHOW_HOVER_PREVIEW: &str = "show_hover_preview";
    /// 窗口大小档位
    pub const WINDOW_SIZE: &str = "window_size";
    /// 紧凑列表开关
    pub const COMPACT_LIST: &str = "compact_list";
    /// 卡片正文最大行数
    pub const CONTENT_MAX_LINES: &str = "content_max_lines";
    /// 是否显示搜索栏
    pub const SHOW_SEARCH_BAR: &str = "show_search_bar";
    /// 是否显示底栏
    pub const SHOW_BOTTOM_BAR: &str = "show_bottom_bar";
    /// 粘贴后是否把条目移到列表最前
    pub const MOVE_TO_FRONT_ON_PASTE: &str = "move_to_front_on_paste";
    /// 主题强调色
    pub const ACCENT_COLOR: &str = "accent_color";
    /// 自定义强调色（#rrggbb）
    pub const ACCENT_CUSTOM_COLOR: &str = "accent_custom_color";
    /// 列表字体
    pub const FONT_FAMILY: &str = "font_family";
}

/// 默认显示/隐藏快捷键
pub const DEFAULT_TOGGLE_SHORTCUT: &str = "Ctrl+Shift+V";

/// 主题模式：与前端四套配色保持一致
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColorStyle {
    #[default]
    Glass,
    Finder,
    Nord,
    Dracula,
}

impl ColorStyle {
    /// 从持久化字符串还原主题；未知值回退到 glass，避免旧配置导致启动失败
    pub fn from_value(value: &str) -> Self {
        match value {
            "finder" => Self::Finder,
            "nord" => Self::Nord,
            "dracula" => Self::Dracula,
            _ => Self::Glass,
        }
    }

    /// 主题标识的稳定字符串形式，用于落库与前端契约
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Glass => "glass",
            Self::Finder => "finder",
            Self::Nord => "nord",
            Self::Dracula => "dracula",
        }
    }
}

impl fmt::Display for ColorStyle {
    /// 输出稳定的主题标识字符串，与持久化值一致。
    /// - `f`: 格式化输出目标
    /// - 返回：写入结果
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// 未知值回退 Glass，与既有持久化行为保持一致
impl FromStr for ColorStyle {
    type Err = Infallible;

    /// 解析持久化字符串；未知值回退 Glass，错误类型不可达。
    /// - `value`: 持久化字符串
    /// - 返回：解析后的主题，恒为 Ok
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Ok(match value {
            "finder" => Self::Finder,
            "nord" => Self::Nord,
            "dracula" => Self::Dracula,
            _ => Self::Glass,
        })
    }
}

/// 设置契约文件（shared/settings.json）的运行时视图
#[derive(Debug, Deserialize)]
struct ContractFile {
    settings: HashMap<String, ContractEntry>,
}

#[derive(Debug, Deserialize)]
struct ContractEntry {
    /// 持久化键（snake_case）
    key: String,
    default: serde_json::Value,
}

/// 契约只解析一次；文件缺失或格式错误属于开发期错误，直接 panic 暴露
fn contract() -> &'static ContractFile {
    static CONTRACT: OnceLock<ContractFile> = OnceLock::new();
    CONTRACT.get_or_init(|| {
        serde_json::from_str(include_str!("../../../shared/settings.json"))
            .expect("shared/settings.json 必须是合法的设置契约")
    })
}

/// 契约里的默认值统一转成设置表使用的字符串形式
fn default_as_string(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// 设置值对象：默认值、合并与统一校验都收在这里。
/// 应用层只负责把校验后的值写入仓储并处理系统副作用。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    values: HashMap<String, String>,
}

impl Settings {
    /// 完整默认值；新增设置键时必须同步这里
    /// 默认值来自前后端共享的 shared/settings.json，避免双端各写一份
    pub fn defaults() -> Self {
        Self {
            values: contract()
                .settings
                .values()
                .map(|entry| (entry.key.clone(), default_as_string(&entry.default)))
                .collect(),
        }
    }

    /// 合并已持久化的值，缺失键自动回退默认值
    pub fn from_map(raw: HashMap<String, String>) -> Self {
        let mut settings = Self::defaults();
        settings.values.extend(raw);
        settings
    }

    /// 读取单个设置值；未知键返回 None
    pub fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }

    /// 取出全部设置的键值对，供持久化层一次性写入
    pub fn into_map(self) -> HashMap<String, String> {
        self.values
    }

    /// 校验并规范化单个设置；返回可以直接持久化的值。
    /// 未知键保持原值，保证未来新增设置不会被旧后端拒绝。
    pub fn validate(key: &str, value: &str) -> Result<String, String> {
        let value = value.trim();
        match key {
            keys::LANGUAGE => match value {
                "zh-CN" | "system" => Ok(value.to_owned()),
                _ => Err("不支持的语言".to_owned()),
            },
            keys::COLOR_STYLE => Ok(match value {
                "finder" | "nord" | "dracula" => value.to_owned(),
                _ => ColorStyle::Glass.as_str().to_owned(),
            }),
            keys::LAYOUT => {
                // 预设参数在前端 JSON；这里只过滤空值并限制长度，未知 id 由前端回退 default
                let layout = value;
                if layout.is_empty() || layout.chars().count() > 32 {
                    Err("排版预设 id 非法".to_owned())
                } else {
                    Ok(layout.to_owned())
                }
            }
            keys::WINDOW_SIZE => match value {
                "tiny" | "small" | "medium" | "large" => Ok(value.to_owned()),
                _ => Err("不支持的窗口大小".to_owned()),
            },
            keys::ACCENT_COLOR => Ok(match value {
                "blue" | "violet" | "teal" | "rose" | "custom" => value.to_owned(),
                _ => "style".to_owned(),
            }),
            keys::ACCENT_CUSTOM_COLOR => {
                let hex = value.strip_prefix('#').unwrap_or(value);
                if hex.len() == 6 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                    Ok(format!("#{}", hex.to_ascii_lowercase()))
                } else {
                    Err("强调色格式必须是 #RRGGBB".to_owned())
                }
            }
            keys::FONT_FAMILY => {
                if value.is_empty() {
                    Ok("system".to_owned())
                } else if value.chars().count() > 128 {
                    Err("字体名称过长".to_owned())
                } else {
                    Ok(value.to_owned())
                }
            }
            keys::TOGGLE_SHORTCUT => {
                if value.is_empty() {
                    Err("快捷键不能为空".to_owned())
                } else {
                    Ok(value.to_owned())
                }
            }
            keys::MAX_ITEMS => {
                let parsed: i64 = value.parse().map_err(|_| "历史条数必须是整数".to_owned())?;
                if parsed <= 0 {
                    return Err("历史条数必须大于 0".to_owned());
                }
                Ok(parsed.to_string())
            }
            keys::FONT_SIZE => {
                let parsed: i64 = value.parse().map_err(|_| "字号必须是整数".to_owned())?;
                Ok(parsed.clamp(12, 20).to_string())
            }
            keys::CORNER_RADIUS => {
                let parsed: i64 = value.parse().map_err(|_| "圆角必须是整数".to_owned())?;
                Ok(parsed.clamp(0, 24).to_string())
            }
            keys::LIST_GAP => {
                let parsed: i64 = value.parse().map_err(|_| "间距必须是整数".to_owned())?;
                Ok(parsed.clamp(0, 24).to_string())
            }
            keys::LIST_PADDING => {
                let parsed: i64 = value.parse().map_err(|_| "左右边距必须是整数".to_owned())?;
                Ok(parsed.clamp(0, 24).to_string())
            }
            keys::CONTENT_MAX_LINES => {
                let parsed: i64 = value.parse().map_err(|_| "正文行数必须是整数".to_owned())?;
                Ok(parsed.clamp(1, 5).to_string())
            }
            keys::AUTO_START
            | keys::BACKGROUND_BLUR
            | keys::SHOW_AT_CURSOR
            | keys::HIDE_TRAY_ICON
            | keys::SHOW_HOVER_PREVIEW
            | keys::COMPACT_LIST
            | keys::SHOW_SEARCH_BAR
            | keys::SHOW_BOTTOM_BAR
            | keys::MOVE_TO_FRONT_ON_PASTE => match value {
                "true" | "false" => Ok(value.to_owned()),
                _ => Err(format!("{key} 必须是布尔值")),
            },
            _ => Ok(value.to_owned()),
        }
    }
}

/// 默认设置（兼容旧调用点）
pub fn default_settings() -> HashMap<String, String> {
    Settings::defaults().into_map()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 契约是唯一来源：keys 常量必须与 shared/settings.json 完全对齐
    #[test]
    fn settings_keys_match_contract() {
        let declared = [
            keys::COLOR_STYLE,
            keys::LAYOUT,
            keys::MAX_ITEMS,
            keys::AUTO_START,
            keys::BACKGROUND_BLUR,
            keys::LANGUAGE,
            keys::SHOW_AT_CURSOR,
            keys::FONT_SIZE,
            keys::CORNER_RADIUS,
            keys::LIST_GAP,
            keys::LIST_PADDING,
            keys::TOGGLE_SHORTCUT,
            keys::HIDE_TRAY_ICON,
            keys::SHOW_HOVER_PREVIEW,
            keys::WINDOW_SIZE,
            keys::COMPACT_LIST,
            keys::CONTENT_MAX_LINES,
            keys::SHOW_SEARCH_BAR,
            keys::SHOW_BOTTOM_BAR,
            keys::MOVE_TO_FRONT_ON_PASTE,
            keys::ACCENT_COLOR,
            keys::ACCENT_CUSTOM_COLOR,
            keys::FONT_FAMILY,
        ];
        let contract = contract();
        assert_eq!(declared.len(), contract.settings.len(), "契约条目数与 keys 不一致");
        for key in declared {
            assert!(
                contract.settings.values().any(|entry| entry.key == key),
                "shared/settings.json 缺少键 {key}"
            );
        }
    }

    /// 每个契约条目都必须能落到默认值表里
    #[test]
    fn contract_defaults_cover_every_key() {
        let defaults = Settings::defaults().into_map();
        for entry in contract().settings.values() {
            assert!(defaults.contains_key(&entry.key), "默认值缺少 {}", entry.key);
        }
        assert_eq!(defaults.get(keys::COLOR_STYLE).map(String::as_str), Some("glass"));
        assert_eq!(defaults.get(keys::FONT_SIZE).map(String::as_str), Some("16"));
    }

    /// 未知主题值统一回退 Glass，保证旧配置可用。
    #[test]
    fn unknown_style_falls_back_to_glass() {
        assert_eq!(ColorStyle::from_value("system"), ColorStyle::Glass);
        assert_eq!(ColorStyle::from_value(""), ColorStyle::Glass);
    }

    /// FromStr 与 Display 两个 trait 实现共享回退语义。
    #[test]
    fn style_traits_keep_fallback() {
        assert_eq!("finder".parse::<ColorStyle>().unwrap(), ColorStyle::Finder);
        assert_eq!("system".parse::<ColorStyle>().unwrap(), ColorStyle::Glass);
        assert_eq!(ColorStyle::Nord.to_string(), "nord");
    }

    /// 四套主题的 as_str 与 from_value 互逆。
    #[test]
    fn known_styles_round_trip() {
        for theme in [
            ColorStyle::Glass,
            ColorStyle::Finder,
            ColorStyle::Nord,
            ColorStyle::Dracula,
        ] {
            assert_eq!(ColorStyle::from_value(theme.as_str()), theme);
        }
    }

    /// 数值越界收敛到区间端点，非法枚举回退默认值，非法布尔报错。
    #[test]
    fn settings_validation_clamps_and_normalizes() {
        assert_eq!(Settings::validate(keys::FONT_SIZE, "99").unwrap(), "20");
        assert_eq!(Settings::validate(keys::FONT_SIZE, "8").unwrap(), "12");
        assert_eq!(Settings::validate(keys::CORNER_RADIUS, "99").unwrap(), "24");
        assert_eq!(Settings::validate(keys::CORNER_RADIUS, "-3").unwrap(), "0");
        assert_eq!(Settings::validate(keys::LIST_GAP, "-3").unwrap(), "0");
        assert_eq!(Settings::validate(keys::LIST_PADDING, "99").unwrap(), "24");
        assert_eq!(Settings::validate(keys::LIST_PADDING, "-3").unwrap(), "0");
        assert_eq!(Settings::validate(keys::CONTENT_MAX_LINES, "9").unwrap(), "5");
        assert_eq!(Settings::validate(keys::CONTENT_MAX_LINES, "0").unwrap(), "1");
        assert_eq!(Settings::validate(keys::CONTENT_MAX_LINES, "1").unwrap(), "1");
        assert!(Settings::validate(keys::CONTENT_MAX_LINES, "三").is_err());
        assert_eq!(Settings::validate(keys::FONT_FAMILY, "  ").unwrap(), "system");
        assert_eq!(Settings::validate(keys::COLOR_STYLE, "unknown").unwrap(), "glass");
        assert_eq!(Settings::validate(keys::ACCENT_COLOR, "custom").unwrap(), "custom");
        assert_eq!(
            Settings::validate(keys::ACCENT_CUSTOM_COLOR, " #A1B2C3 ").unwrap(),
            "#a1b2c3"
        );
        assert!(Settings::validate(keys::ACCENT_CUSTOM_COLOR, "#12345").is_err());
        assert!(Settings::validate(keys::ACCENT_CUSTOM_COLOR, "#gggggg").is_err());
        assert!(Settings::validate(keys::MAX_ITEMS, "0").is_err());
        assert!(Settings::validate(keys::AUTO_START, "yes").is_err());
    }

    /// 从持久化 map 还原时，缺失键仍取默认值。
    #[test]
    fn settings_from_map_keeps_defaults_for_missing_keys() {
        let mut raw = HashMap::new();
        raw.insert(keys::FONT_SIZE.to_owned(), "18".to_owned());
        let settings = Settings::from_map(raw);
        assert_eq!(settings.get(keys::FONT_SIZE), Some("18"));
        assert_eq!(settings.get(keys::MAX_ITEMS), Some("10000"));
    }

    /// 后端默认值与前端契约保持一致，避免首次启动两端不一致。
    #[test]
    fn default_settings_match_frontend() {
        let defaults = default_settings();
        assert_eq!(defaults.get(keys::COLOR_STYLE).unwrap(), "glass");
        assert_eq!(defaults.get(keys::MAX_ITEMS).unwrap(), "10000");
        assert_eq!(defaults.get(keys::FONT_SIZE).unwrap(), "16");
        assert_eq!(defaults.get(keys::AUTO_START).unwrap(), "false");
        assert_eq!(defaults.get(keys::BACKGROUND_BLUR).unwrap(), "true");
        assert_eq!(defaults.get(keys::LANGUAGE).unwrap(), "zh-CN");
    }
}
