//! 系统集成用例：Win+V 让位、管理员重启、提权自启。
//! 只做编排：所有系统操作经 AppState 注入的 SystemPort 执行。

use crate::application::service::AppState;

/// 查询当前是否已提权
pub fn is_elevated(state: &AppState) -> bool {
    state.system.is_elevated()
}

/// 以管理员身份重启
pub fn restart_as_admin(state: &AppState) -> Result<(), String> {
    state.system.restart_as_admin()
}

/// 查询 Win+V 让位状态
pub fn is_win_v_optimized(state: &AppState) -> Result<bool, String> {
    state.system.is_win_v_optimized()
}

/// 让位/恢复 Win+V
pub fn set_win_v_optimized(state: &AppState, enable: bool) -> Result<bool, String> {
    state.system.set_win_v_optimized(enable)
}

/// 重启资源管理器，让 Win+V 让位改动生效；
/// 资源管理器重启后热键占用才释放，顺势按新的让位状态切换全局快捷键。
pub fn restart_explorer(state: &AppState) -> Result<(), String> {
    state.system.restart_explorer()?;
    if let Err(e) = crate::application::use_case::shortcut::sync_toggle_shortcut(state) {
        log::warn!("Win+V 让位后切换全局快捷键失败，保留当前组合: {e}");
    }
    Ok(())
}

/// 查询提权自启状态
pub fn is_elevated_autostart_enabled(state: &AppState) -> bool {
    state.system.is_elevated_autostart_enabled()
}

/// 开关提权自启
pub fn set_elevated_autostart(state: &AppState, enable: bool) -> Result<(), String> {
    state.system.set_elevated_autostart(enable)
}
