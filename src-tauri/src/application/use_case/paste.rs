//! 粘贴用例：写回剪贴板、隐藏窗口、恢复前台并注入按键。

use std::time::Instant;

use crate::application::service::AppState;
use crate::application::use_case::clipboard::copy_to_clipboard;
use crate::domain::entity::now_millis;
use crate::domain::service::keys;

/// 粘贴条目：写回剪贴板、按需隐藏窗口，再恢复前台并注入粘贴按键。
/// 窗口隐藏通过端口完成，命令层不再持有窗口 API。
///
/// # 参数
/// - `state`: 应用共享状态，提供仓储、窗口控制与可见性端口
/// - `id`: 待粘贴条目的主键
///
/// # 返回
/// 粘贴流程完成返回 `Ok(true)` 表示条目已移到最前、`Ok(false)` 表示保持原位；
/// 条目不存在、写回剪贴板或刷新时间失败返回错误信息。
pub fn paste_item(state: &AppState, id: i64) -> Result<bool, String> {
    let started = Instant::now();
    copy_to_clipboard(state, id)?;
    // 设置缺失或值异常时按默认开启处理，与 shared/settings.json 一致
    let move_to_front = state
        .settings
        .get(keys::MOVE_TO_FRONT_ON_PASTE)?
        .and_then(|value| value.parse::<bool>().ok())
        .unwrap_or(true);
    if move_to_front {
        state.repository.touch_item(id, now_millis())?;
        log::debug!("粘贴后已把条目 id={id} 移到最前");
    }
    // 屏蔽本次粘贴引发的失焦，避免把目标窗口/桌面误记成用户的应用
    state.window_control.set_paste_in_progress(true);
    let hide_window = state.window_control.paste_supported() && !state.is_window_pinned();
    if hide_window {
        state.window_visibility.hide_main();
    }
    state.window_control.restore_foreground_and_paste();
    state.window_control.set_paste_in_progress(false);
    log::debug!(
        "粘贴条目 id={id}，隐藏窗口={hide_window}，耗时 {}ms",
        started.elapsed().as_millis()
    );
    Ok(move_to_front)
}
