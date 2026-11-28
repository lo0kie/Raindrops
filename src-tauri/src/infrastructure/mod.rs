//! 基础设施层（Infrastructure）
//!
//! 框架与 IO 实现：剪贴板监听、本地持久化。
//! 实现 domain 层定义的仓储 trait；不被 domain 依赖。

pub mod clipboard;
pub mod clipboard_watcher;
pub mod file_dialog;
pub mod file_storage;
pub mod fonts;
pub mod image_codec;
pub mod metrics;
pub mod persistence;
pub mod platform;
pub mod schema;
pub mod shell;
pub mod shortcut_registry;
pub mod webdav;
pub mod window_effects;
pub mod window_focus;
pub mod window_visibility;
pub mod windows_system;
