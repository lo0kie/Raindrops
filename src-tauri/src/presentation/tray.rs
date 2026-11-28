//! 托盘图标：左键显示/隐藏窗口，右键弹出菜单，菜单项处理。
//! 属于 presentation 层——UI 入口，不含业务逻辑。

use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition};

use crate::application::service::AppState;
use crate::application::use_case;
use crate::domain::service::keys;

/// 托盘菜单项 ID
const MENU_SHOW: &str = "tray-show";
/// 托盘菜单项 ID：打开设置页。
const MENU_SETTINGS: &str = "tray-settings";
/// 托盘菜单项 ID：切换开机自启。
const MENU_AUTO_START: &str = "tray-auto-start";
/// 托盘菜单项 ID：退出应用。
const MENU_QUIT: &str = "tray-quit";

/// 前端导航事件：通知设置页
const EVENT_NAV_SETTINGS: &str = "navigate-settings";
/// 托盘切换开机自启后的反馈事件
const EVENT_AUTO_START_CHANGED: &str = "tray-auto-start-changed";
/// 主窗口固定尺寸（与 tauri.conf.json 一致）
const WINDOW_WIDTH: i32 = 340;
/// 主窗口固定高度，与 `WINDOW_WIDTH` 配套用于计算居中位置。
const WINDOW_HEIGHT: i32 = 600;

/// 显示主窗口：按设置把窗口定位到鼠标位置，并收敛到当前显示器范围内。
/// 窗口已显示时只聚焦、不重新定位；状态不可用或平台不支持光标定位时退回默认显示。
///
/// # 参数
/// - `app`: Tauri 应用句柄，用于查找窗口与读取应用状态。
///
/// # 返回
/// 无返回值；窗口不存在或操作失败均静默降级。
pub fn show_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let was_visible = window.is_visible().unwrap_or(false);
    let Some(state) = app.try_state::<AppState>() else {
        let _ = window.show();
        let _ = window.set_focus();
        return;
    };

    state.window_control.remember_foreground();
    // 已经打开时只聚焦，不再移动到鼠标位置
    let target = if !was_visible && state.show_at_cursor() {
        state.window_control.cursor_position().map(|(x, y)| {
            // 用实际物理尺寸计算中心点（DPI 缩放下 340×600 是逻辑像素）
            let size = window
                .inner_size()
                .unwrap_or_else(|_| tauri::PhysicalSize::new(WINDOW_WIDTH as u32, WINDOW_HEIGHT as u32));
            let width = i32::try_from(size.width).unwrap_or(WINDOW_WIDTH);
            let height = i32::try_from(size.height).unwrap_or(WINDOW_HEIGHT);
            // 让窗口中心对准鼠标，再收敛到显示器范围内
            clamp_to_monitor(app, &window, x - width / 2, y - height / 2, width, height)
        })
    } else {
        None
    };
    log::debug!("显示主窗口: was_visible={was_visible}, 光标定位={}", target.is_some());

    let _ = window.show();
    // show 之后再定位，避免窗口配置 center:true 在显示时重新居中
    if let Some((x, y)) = target {
        let _ = window.set_position(PhysicalPosition::new(x, y));
    }
    let _ = window.set_focus();
}

/// 窗口尺寸固定 340×600，定位后不允许整体跑出显示器。
/// 优先取窗口所在显示器，取不到时退回主显示器；全部失败时原样返回。
///
/// # 参数
/// - `app`: Tauri 应用句柄，用于获取主显示器作为回退。
/// - `window`: 待定位的 WebView 窗口，用于查询当前显示器。
/// - `x`: 期望的窗口左上角横坐标。
/// - `y`: 期望的窗口左上角纵坐标。
/// - `width`: 窗口物理宽度。
/// - `height`: 窗口物理高度。
///
/// # 返回
/// 收敛到显示器范围内的 `(x, y)` 坐标。
fn clamp_to_monitor(
    app: &AppHandle,
    window: &tauri::WebviewWindow,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
) -> (i32, i32) {
    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| app.primary_monitor().ok().flatten());
    if let Some(monitor) = monitor {
        let base_x = monitor.position().x;
        let base_y = monitor.position().y;
        let max_x = base_x + i32::try_from(monitor.size().width).unwrap_or(i32::MAX) - width;
        let max_y = base_y + i32::try_from(monitor.size().height).unwrap_or(i32::MAX) - height;
        return (x.clamp(base_x, max_x.max(base_x)), y.clamp(base_y, max_y.max(base_y)));
    }
    (x, y)
}

/// 读取持久化的开机自启设置，用于托盘菜单勾选状态。
///
/// # 参数
/// - `app`: Tauri 应用句柄，用于获取应用状态。
///
/// # 返回
/// `true` 表示已启用开机自启；状态未就绪或读取失败时为 `false`。
fn auto_start_enabled(app: &AppHandle) -> bool {
    app.try_state::<AppState>()
        .map(|state| state.auto_start_enabled())
        .unwrap_or(false)
}

/// 创建并显示托盘图标，注册左键切换窗口与右键菜单事件。
/// 菜单项包括显示窗口、设置、开机自启勾选与退出；状态变化通过事件同步给前端。
///
/// # 参数
/// - `app`: Tauri 应用句柄，用于构建菜单与托盘图标。
///
/// # 返回
/// `Ok(())` 表示托盘创建成功；`Err` 为菜单或托盘构建失败信息。
pub fn setup_tray(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    // 构建右键菜单
    let show = MenuItem::with_id(app, MENU_SHOW, "显示窗口", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, MENU_SETTINGS, "设置", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let auto_start = CheckMenuItem::with_id(
        app,
        MENU_AUTO_START,
        "开机自启",
        true,
        auto_start_enabled(app),
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, MENU_QUIT, "退出", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &settings, &separator, &auto_start, &quit])?;

    // 两个事件回调都需要更新勾选状态
    let auto_start_for_tray = auto_start.clone();
    let auto_start_for_menu = auto_start.clone();

    // 托盘图标：编译时嵌入，避免运行时路径差异
    let icon = tauri::include_image!("icons/32x32.png");

    let tray = TrayIconBuilder::with_id("main-tray")
        .icon(icon)
        .tooltip("Raindrops")
        .menu(&menu)
        // Windows 上右键由系统弹出菜单；关闭"左键弹菜单"以便左键自己处理
        .show_menu_on_left_click(false)
        .on_tray_icon_event(move |tray, event| {
            match event {
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } => toggle_window(tray.app_handle()),
                // 右键菜单弹出前刷新勾选，和设置页保持同步
                TrayIconEvent::Click {
                    button: MouseButton::Right,
                    ..
                } => {
                    let _ = auto_start_for_tray.set_checked(auto_start_enabled(tray.app_handle()));
                }
                _ => {}
            }
        })
        .on_menu_event(move |app, event| {
            log::debug!("托盘菜单事件: {:?}", event.id.as_ref());
            match event.id.as_ref() {
                MENU_SHOW => show_window(app),
                MENU_SETTINGS => {
                    show_window(app);
                    let _ = app.emit(EVENT_NAV_SETTINGS, ());
                }
                MENU_AUTO_START => {
                    // 以持久化设置为准，避免菜单项勾选状态不同步导致反复设为同一个值
                    let next = !auto_start_enabled(app);
                    log::info!("托盘开机自启点击，目标状态: {next}");
                    if let Some(state) = app.try_state::<AppState>() {
                        match use_case::set_setting(&state, keys::AUTO_START.to_owned(), next.to_string()) {
                            Ok(()) => {
                                let _ = auto_start_for_menu.set_checked(next);
                                let _ = app.emit(EVENT_AUTO_START_CHANGED, next);
                            }
                            Err(e) => log::error!("开机自启设置失败: {e}"),
                        }
                    }
                }
                MENU_QUIT => {
                    // 退出前先清理剪贴板监听不需要特殊处理（线程随进程结束）
                    log::info!("托盘退出应用");
                    app.exit(0);
                }
                _ => {}
            }
        })
        .build(app)?;

    // 持有引用防止被 drop
    let _tray = tray;
    log::info!("托盘图标已创建");
    Ok(())
}

/// 显示/切换主窗口：托盘左键点击时，可见则先取消置顶再隐藏，不可见则调用 `show_window` 显示。
///
/// # 参数
/// - `app`: Tauri 应用句柄，用于查找主窗口。
///
/// # 返回
/// 无返回值；窗口不存在时静默跳过。
fn toggle_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        if window.is_visible().unwrap_or(false) {
            log::debug!("托盘切换：隐藏窗口");
            crate::presentation::window::unpin_before_hide(app, &window);
            let _ = window.hide();
        } else {
            log::debug!("托盘切换：显示窗口");
            show_window(app);
        }
    }
}
