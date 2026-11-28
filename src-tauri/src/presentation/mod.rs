//! 表现层（Presentation）
//!
//! 暴露给前端的 Tauri 命令与事件，只做参数转换与用例调用。

pub mod command;
pub mod diagnostics;
pub mod tray;
pub mod window;

/// 历史发生变化时通知前端重新取列表的事件名。
/// 剪贴板捕获与粘贴后上移都会发射，前端只需订阅这一处。
pub const EVENT_HISTORY_CHANGED: &str = "history-changed";
