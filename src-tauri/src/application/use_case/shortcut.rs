//! 全局快捷键用例：注册成功后持久化，失败回滚。

use crate::application::service::AppState;
use crate::application::use_case::settings::set_setting;
use crate::domain::service::{Settings, keys};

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
