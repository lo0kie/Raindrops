//! 设置读写用例。

use std::collections::HashMap;

use crate::application::service::AppState;
use crate::domain::service::Settings;

/// 读取全部设置：合并默认值，保证前端拿到完整键
///
/// # 参数
/// - `state`: 应用共享状态，提供设置仓储
///
/// # 返回
/// 返回合并默认值后的完整键值对；读取仓储失败返回错误信息。
pub fn get_settings(state: &AppState) -> Result<HashMap<String, String>, String> {
    let settings = Settings::from_map(state.settings.get_all()?).into_map();
    log::debug!("读取设置，共 {} 项", settings.len());
    Ok(settings)
}

/// 更新单条设置
///
/// # 参数
/// - `state`: 应用共享状态，提供设置仓储与副作用分发
/// - `key`: 待更新的设置键
/// - `value`: 待写入的设置值，先经领域校验与规范化
///
/// # 返回
/// 校验、副作用与持久化均成功返回 `Ok(())`，否则返回错误信息。
pub fn set_setting(state: &AppState, key: String, value: String) -> Result<(), String> {
    let value = Settings::validate(&key, &value)?;
    // 副作用由注册表分发：新增带副作用的设置项只需扩展 settings_effects
    crate::application::settings_effects::apply(state, &key, &value)?;
    state.settings.set(&key, &value)?;
    log::info!("设置更新: {key}={value}");
    Ok(())
}
