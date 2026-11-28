//! 平台能力探测：只描述“能不能”，具体实现按平台替换。
//!
//! 这里是后续 macOS / Linux 适配的落点：
//! - macOS：粘贴需要 CGEvent / AppleScript，并处理辅助功能授权
//! - Linux X11：可用 XTest；Wayland 需要 portal 或 ydotool
//! - 光标位置：macOS 用 CGEvent，Linux X11 用 XQueryPointer

use crate::application::port::{PlatformCapabilities, PlatformPort};

/// 平台能力探测实现：只声明当前平台支持哪些能力，具体行为由其他端口实现。
pub struct SystemPlatform;

impl PlatformPort for SystemPlatform {
    /// 探测当前平台能力：仅 Windows 支持焦点恢复/按键注入、光标定位与窗口材质；
    /// macOS 默认快捷键使用 Cmd，其他平台使用 Ctrl。
    ///
    /// # 返回
    /// 当前平台的 `PlatformCapabilities` 快照，供前端展示与上层降级决策。
    fn capabilities(&self) -> PlatformCapabilities {
        let macos = cfg!(target_os = "macos");
        let windows = cfg!(target_os = "windows");

        PlatformCapabilities {
            os: std::env::consts::OS.to_owned(),
            // 目前只有 Windows 实现了焦点恢复与按键注入；其他平台先用“仅复制”降级
            paste_supported: windows,
            cursor_position_supported: windows,
            window_effects_supported: windows,
            default_shortcut: if macos {
                "Cmd+Shift+V".to_owned()
            } else {
                "Ctrl+Shift+V".to_owned()
            },
            shortcut_modifier: if macos { "Cmd" } else { "Ctrl" }.to_owned(),
        }
    }
}
