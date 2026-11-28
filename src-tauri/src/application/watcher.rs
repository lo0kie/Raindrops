//! 剪贴板监听编排：捕获、落库与变化通知分离，通知方式由调用方注入。

use std::time::Duration;

use crate::application::service::AppState;
use crate::application::use_case;

/**
 * 执行一次捕获，并在确实写入新条目时触发通知。
 *
 * # 参数
 * - `state`: 应用共享状态，供捕获逻辑读取剪贴板并落库
 * - `on_change`: 捕获到新内容时触发的回调，由表现层决定通知前端的方式
 *
 * # 返回
 * 无返回值；读取失败只记日志，不向监听循环抛出。
 */
pub fn capture_and_notify(state: &AppState, on_change: &dyn Fn()) {
    log::debug!("检测到剪贴板变化，开始捕获");
    match use_case::capture_once(state) {
        Ok(true) => on_change(),
        Ok(false) => {}
        Err(e) => log::error!("剪贴板捕获失败: {e}"),
    }
}

/// 启动后台轮询线程；on_change 由表现层决定如何通知前端。
///
/// 事件驱动不可用的平台（或 Windows 消息窗口启动失败时）使用此兜底：
/// 有变更序号的平台只在序号变化时才读剪贴板内容，避免空闲时反复读取与哈希。
///
/// # 参数
/// - `state`: 应用共享状态，供后台线程执行捕获
/// - `interval`: 轮询间隔，两次检查之间的休眠时长
/// - `on_change`: 捕获到新内容时触发的回调，由表现层决定通知前端的方式
///
/// # 返回
/// 无返回值；线程启动后本函数立即返回，监听循环在后台持续运行。
pub fn spawn_clipboard_watcher<F>(state: AppState, interval: Duration, on_change: F)
where
    F: Fn() + Send + 'static,
{
    std::thread::spawn(move || {
        log::debug!("剪贴板轮询兜底启动，间隔 {interval:?}");
        let mut last_token = state.clipboard.change_token();
        loop {
            std::thread::sleep(interval);
            let token = state.clipboard.change_token();
            // 序号可用且没变化：内容一定没变，直接跳过
            if token.is_some() && token == last_token {
                continue;
            }
            last_token = token;
            capture_and_notify(&state, &on_change);
        }
    });
}
