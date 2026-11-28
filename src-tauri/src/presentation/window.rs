//! 表现层窗口行为：置顶/隐藏与全局快捷键回调。
//! 原生材质已下沉到 application 的 WindowEffectsPort。

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use obfstr::obfstring;
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{Shortcut, ShortcutEvent, ShortcutState};

use crate::application::service::AppState;

/// 前端是否已经完成首帧渲染并显示过窗口；启动兜底据此判断是否还需要介入
static WINDOW_READY: AtomicBool = AtomicBool::new(false);

/// 开机自启时由 autostart 插件注入的命令行参数，用于区分静默启动与用户手动启动。
/// 编译期混淆，避免直接通过字符串扫描定位静默启动逻辑；插件要求 `'static`，首次使用时解密并持有。
///
/// # 返回
/// 解密后的自启动命令行标记字符串引用，进程内只初始化一次。
pub fn autostart_arg() -> &'static str {
    static ARG: OnceLock<&'static str> = OnceLock::new();
    ARG.get_or_init(|| Box::leak(obfstring!("--from-autostart").into_boxed_str()))
}

/// 本次是否由开机自启拉起：托盘/快捷键的主动显示不经过此判断。
///
/// # 返回
/// `true` 表示命令行参数中包含混淆的自启动标记，即静默启动。
fn is_autostart_launch() -> bool {
    let marker = autostart_arg();
    std::env::args_os().any(|arg| arg.to_string_lossy() == marker)
}

/// 前端就绪后显示主窗口。
/// 窗口在 tauri.conf.json 里以隐藏状态创建，等主题与持久化尺寸应用、首帧渲染完成后
/// 再显示，避免用户看到“居中 → 还原位置 → 还原尺寸”的连续跳变。
/// 开机自启时保持隐藏（仅托盘运行），用户通过托盘或热键主动唤起时才显示。
/// 前端调用 `invoke('show_main_window')` 表示首帧渲染与主题应用已完成。
///
/// # 参数
/// - `app`: Tauri 应用句柄，用于定位主窗口并控制显示/聚焦。
///
/// # 返回
/// `Ok(())` 表示就绪状态已记录且窗口处理完成；`Err` 为主窗口不存在、显示或聚焦失败信息。
#[tauri::command]
pub fn show_main_window(app: AppHandle) -> Result<(), String> {
    WINDOW_READY.store(true, Ordering::SeqCst);
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "主窗口不存在".to_owned())?;
    // 此时前端已应用持久化尺寸，记录真正显示出来的几何信息
    crate::presentation::diagnostics::log_window_state(&window);
    if is_autostart_launch() {
        log::info!("开机自启启动，主窗口保持隐藏，仅驻留托盘");
        return Ok(());
    }
    window.show().map_err(|e| format!("显示窗口失败: {e}"))?;
    window.set_focus().map_err(|e| format!("聚焦窗口失败: {e}"))?;
    log::info!("前端首帧就绪，显示主窗口");
    Ok(())
}

/// 启动兜底：前端脚本异常导致一直未显示时，超时后直接显示，避免应用只剩托盘图标。
/// 开机自启时不做兜底显示，否则会破坏静默启动。
///
/// # 参数
/// - `window`: 主窗口句柄，被移动到新线程持有，8 秒后检查是否仍需强制显示。
///
/// # 返回
/// 无返回值；函数立即返回，后续检查在后台线程执行。
pub fn spawn_show_fallback(window: tauri::WebviewWindow) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(8));
        if is_autostart_launch() || WINDOW_READY.load(Ordering::SeqCst) || window.is_visible().unwrap_or(true) {
            return;
        }
        log::warn!("前端未在预期时间内显示窗口，执行兜底显示");
        let _ = window.show();
        let _ = window.set_focus();
    });
}

/// 隐藏前取消置顶：置顶状态下同样允许隐藏，并保持前端状态一致。
///
/// # 参数
/// - `app`: Tauri 应用句柄，用于读取应用状态中的置顶标志。
/// - `window`: 即将隐藏的 WebView 窗口，必要时对其取消置顶。
///
/// # 返回
/// 无返回值；未置顶或状态不可用时不做任何操作。
pub fn unpin_before_hide(app: &AppHandle, window: &tauri::WebviewWindow) {
    if let Some(state) = app.try_state::<AppState>()
        && state.is_window_pinned()
    {
        log::debug!("隐藏前取消窗口置顶");
        let _ = window.set_always_on_top(false);
        state.set_window_pinned(false);
    }
}

/// 显示 / 隐藏窗口的全局快捷键回调，注册在主线程的消息循环上。
/// 只在按键按下（非抬起）时触发；隐藏时先取消置顶，显示时复用托盘的鼠标定位逻辑。
///
/// # 参数
/// - `app`: Tauri 应用句柄，用于查找并切换主窗口。
/// - `_shortcut`: 触发的快捷键组合，本回调不区分具体组合，仅占位。
/// - `event`: 快捷键事件，仅 `ShortcutState::Pressed` 会执行切换。
///
/// # 返回
/// 无返回值；窗口不存在或操作失败只记日志。
pub fn on_toggle_shortcut(app: &AppHandle, _shortcut: &Shortcut, event: ShortcutEvent) {
    if event.state != ShortcutState::Pressed {
        return;
    }
    if let Some(window) = app.get_webview_window("main") {
        if window.is_visible().unwrap_or(false) {
            log::debug!("快捷键隐藏窗口");
            unpin_before_hide(app, &window);
            if let Err(e) = window.hide() {
                log::warn!("快捷键隐藏窗口失败: {e}");
            }
        } else {
            log::debug!("快捷键显示窗口");
            crate::presentation::tray::show_window(app);
        }
    }
}
