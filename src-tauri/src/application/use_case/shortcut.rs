//! 全局快捷键用例：注册成功后持久化，失败回滚。

use crate::application::service::AppState;
use crate::application::use_case::settings::set_setting;
use crate::domain::service::{Settings, keys};

/// Win+V 让位后接管的显示/隐藏快捷键
pub const WIN_V_SHORTCUT: &str = "Super+V";

/// 按 Win+V 让位状态同步实际注册的快捷键：
/// 让位时固定为 Win+V，恢复时回到用户配置的组合；注册失败会回退到配置值。
///
/// # 参数
/// - `state`: 应用共享状态，提供系统集成端口与快捷键注册端口
///
/// # 返回
/// 成功注册目标组合返回 `Ok(())`；注册失败返回错误信息（已尝试回退）。
pub fn sync_toggle_shortcut(state: &AppState) -> Result<(), String> {
    let fallback = state.toggle_shortcut();
    let desired = if state.system.is_win_v_optimized().unwrap_or(false) {
        WIN_V_SHORTCUT.to_owned()
    } else {
        fallback.clone()
    };
    state.shortcut_registry.replace(&desired, &fallback)
}

/// 修改显示/隐藏快捷键：注册成功后持久化，失败则回滚注册并保持旧值
///
/// # 参数
/// - `state`: 应用共享状态，提供快捷键注册端口与设置仓储
/// - `shortcut`: 待注册的新快捷键组合
///
/// # 返回
/// 成功返回 `Ok(())`；校验失败、注册失败或持久化失败返回错误信息（失败时尽力回滚）。
pub fn set_toggle_shortcut(state: &AppState, shortcut: String) -> Result<(), String> {
    let shortcut = Settings::validate(keys::TOGGLE_SHORTCUT, &shortcut)?;
    let previous = state.toggle_shortcut();
    if previous == shortcut {
        return Ok(());
    }
    // Win+V 让位期间实际注册的是 Win+V：配置值只落库，等恢复让位后再生效
    if state.system.is_win_v_optimized().unwrap_or(false) {
        set_setting(state, keys::TOGGLE_SHORTCUT.to_owned(), shortcut.clone())?;
        state.set_toggle_shortcut(&shortcut);
        return Ok(());
    }
    state.shortcut_registry.replace(&shortcut, &previous)?;
    if let Err(e) = set_setting(state, keys::TOGGLE_SHORTCUT.to_owned(), shortcut.clone()) {
        if let Err(rollback_err) = state.shortcut_registry.replace(&previous, &previous) {
            log::error!("快捷键回滚失败，注册状态可能与设置不一致: {rollback_err}");
        }
        return Err(e);
    }
    state.set_toggle_shortcut(&shortcut);
    Ok(())
}
