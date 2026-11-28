//! 设置副作用注册表：新增带系统副作用的设置项时，只需在 EFFECTS 追加一项。
//! 持久化仍由 set_setting 统一完成，这里只负责同步外部状态。

use crate::application::service::AppState;
use crate::domain::service::keys;

/// 单个设置副作用的签名：接收共享状态与设置值，返回处理结果。
type Effect = fn(&AppState, &str) -> Result<(), String>;

/// 一条设置副作用登记项：把设置键映射到对应处理函数。
struct SettingEffect {
    /// 触发副作用的设置键
    key: &'static str,
    /// 该键对应的副作用处理函数
    apply: Effect,
}

/// 已登记的设置副作用表；新增带副作用的设置项只需在此追加一项。
const EFFECTS: &[SettingEffect] = &[
    SettingEffect {
        key: keys::AUTO_START,
        apply: apply_auto_start,
    },
    SettingEffect {
        key: keys::SHOW_AT_CURSOR,
        apply: apply_show_at_cursor,
    },
    SettingEffect {
        key: keys::HIDE_TRAY_ICON,
        apply: apply_hide_tray_icon,
    },
    SettingEffect {
        key: keys::MAX_ITEMS,
        apply: apply_max_items,
    },
];

/// 应用某个设置的副作用；没有登记的键直接返回 Ok。
/// 新增设置项时：在 EFFECTS 里加一行，或在模块里加一个 fn。
///
/// # 参数
/// - `state`: 应用共享状态，副作用通过它操作外部能力
/// - `key`: 发生变更的设置键
/// - `value`: 校验后的设置值（字符串形式）
///
/// # 返回
/// 无登记键返回 `Ok(())`；有登记键时转交处理函数，返回其结果。
pub fn apply(state: &AppState, key: &str, value: &str) -> Result<(), String> {
    for effect in EFFECTS {
        if effect.key == key {
            return (effect.apply)(state, value);
        }
    }
    Ok(())
}

/// 应用开机自启副作用：按设置值开启/关闭自启并同步缓存。
///
/// # 参数
/// - `state`: 应用共享状态，提供自启端口与缓存
/// - `value`: `"true"` 开启、`"false"` 关闭，其他值报错
///
/// # 返回
/// 成功返回 `Ok(())`；值非法或系统设置失败返回错误信息。
fn apply_auto_start(state: &AppState, value: &str) -> Result<(), String> {
    let enabled = value.parse::<bool>().map_err(|_| "自启动设置必须是布尔值".to_owned())?;
    if enabled {
        state.auto_start.enable()?;
    } else {
        state.auto_start.disable()?;
    }
    state.set_auto_start_enabled(enabled);
    Ok(())
}

/// 应用「跟随鼠标显示」副作用：只更新热路径缓存，无系统级操作。
///
/// # 参数
/// - `state`: 应用共享状态，提供开关缓存
/// - `value`: `"true"` 开启、`"false"` 关闭
///
/// # 返回
/// 恒返回 `Ok(())`。
fn apply_show_at_cursor(state: &AppState, value: &str) -> Result<(), String> {
    state.set_show_at_cursor(value == "true");
    Ok(())
}

/// 应用隐藏托盘图标副作用：把设置值取反后设置托盘可见性。
///
/// # 参数
/// - `state`: 应用共享状态，提供托盘端口
/// - `value`: `"true"` 表示隐藏、`"false"` 表示显示
///
/// # 返回
/// 托盘设置成功返回 `Ok(())`；值非法或设置失败返回错误信息。
fn apply_hide_tray_icon(state: &AppState, value: &str) -> Result<(), String> {
    let hidden = value.parse::<bool>().map_err(|_| "托盘设置必须是布尔值".to_owned())?;
    state.tray.set_visible(!hidden)
}

/// 应用历史条数上限副作用：更新共享上限并立即裁剪历史。
///
/// # 参数
/// - `state`: 应用共享状态，提供上限缓存与仓储
/// - `value`: 大于 0 的十进制整数字符串
///
/// # 返回
/// 裁剪成功返回 `Ok(())`；值非法或仓储失败返回错误信息。
fn apply_max_items(state: &AppState, value: &str) -> Result<(), String> {
    let parsed: i64 = value.parse().map_err(|_| "历史条数必须是整数".to_owned())?;
    if parsed <= 0 {
        return Err("历史条数必须大于 0".to_owned());
    }
    state.set_max_items(parsed);
    state.repository.trim_to(parsed)
}
