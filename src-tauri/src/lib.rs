//! raindrops - 应用入口壳
//!
//! 分层（DDD）：
//! - domain         领域层：实体 / 值对象 / 仓储 trait / 领域服务
//! - application    应用层：用例编排
//! - infrastructure 基础设施层：剪贴板、持久化等 IO 实现
//! - presentation   表现层：Tauri 命令，暴露给前端

pub mod application;
pub mod composition;
pub mod domain;
pub mod infrastructure;
pub mod presentation;

use std::time::Duration;

use tauri::{Emitter, Manager};
use tauri_plugin_autostart::MacosLauncher;
use tauri_plugin_log::{RotationStrategy, Target, TargetKind, TimezoneStrategy};
use tauri_plugin_window_state::StateFlags;

use crate::domain::service::keys;

/// 剪贴板事件监听不可用时的轮询兜底间隔
const POLL_INTERVAL: Duration = Duration::from_millis(400);
/// 历史变化事件名（与表现层命令共用）
use crate::presentation::EVENT_HISTORY_CHANGED;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
/// 应用入口：注册插件、装配各层依赖、启动剪贴板监听与托盘，并运行 Tauri 事件循环。
/// 单实例插件保证同时只有一个进程操作数据库与全局快捷键；启动时按持久化设置还原自启、
/// 托盘可见性、窗口材质与热键，最后把 Tauri 命令注册给前端。
///
/// # 返回
/// 无返回值；函数内部持有事件循环直到应用退出。
pub fn run() {
    // 提权 helper / 提权任务交接必须在单实例插件之前处理：
    // 这两个分支都以独立进程启动、只做系统操作或把启动交给提权任务后立即退出，
    // 不能走正常的单实例转发与 UI 初始化流程。
    let startup_args: Vec<String> = std::env::args().collect();
    if crate::infrastructure::windows_system::handle_startup_args(&startup_args) {
        return;
    }
    // 管理员重启的新进程带独立标记；旧进程会在 ShellExecute 成功后退出。
    // 先释放单实例锁，否则新进程会被当成第二个实例转交后立刻退出，用户看到的仍是普通权限窗口。
    let elevated_restart = startup_args
        .iter()
        .any(|arg| arg == crate::infrastructure::windows_system::ELEVATED_RESTART_ARG);

    tauri::Builder::default()
        // 单实例：必须第一个注册。第二个进程会把参数转交给已运行实例后立即退出，
        // 避免重复占用数据库、重复轮询剪贴板和重复注册全局快捷键。
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            crate::presentation::tray::show_window(app);
        }))
        // 日志：开发时输出到控制台，安装版落盘到系统日志目录，5MB 轮转保留 5 份
        .plugin(
            tauri_plugin_log::Builder::new()
                .targets([
                    Target::new(TargetKind::Stdout),
                    Target::new(TargetKind::LogDir {
                        file_name: Some("raindrops".to_owned()),
                    }),
                ])
                .level(log::LevelFilter::Info)
                // 开发期把应用自身模块放宽到 Debug 补齐流程日志；生产只保留 Info 及以上。
                // 第三方库维持 Info，避免框架调试输出淹没关键信息
                .level_for(
                    "raindrops_lib",
                    if cfg!(debug_assertions) {
                        log::LevelFilter::Debug
                    } else {
                        log::LevelFilter::Info
                    },
                )
                // 系统字体目录里可能有个别损坏/非标准的字体文件，fontdb 会逐条打 WARN；
                // 跳过这些文件不影响字体列表，降到 Error 避免每次枚举都刷日志
                .level_for("fontdb", log::LevelFilter::Error)
                .max_file_size(5_000_000)
                .rotation_strategy(RotationStrategy::KeepSome(5))
                .timezone_strategy(TimezoneStrategy::UseLocal)
                .build(),
        )
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        // 自启时带标记参数，供窗口逻辑区分「开机静默启动」与「用户手动启动」
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![presentation::window::autostart_arg()]),
        ))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        // 只恢复位置：尺寸由应用自己的窗口档位控制，避免两套状态互相覆盖
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(StateFlags::POSITION)
                .build(),
        )
        .setup(move |app| {
            if elevated_restart {
                crate::infrastructure::windows_system::release_single_instance(app.handle());
            }
            // 1. 准备路径并输出启动横幅
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir).map_err(|e| e.to_string())?;
            let db_path = data_dir.join("history.db");
            // 启动横幅放在最前面：环境、路径与版本一次性写入日志头
            crate::presentation::diagnostics::log_startup_banner(app.handle(), &data_dir, &db_path);

            // 2. 组合根装配基础设施与 AppState
            let composed = crate::composition::compose(app.handle(), &data_dir, &db_path)?;
            let state = composed.state;
            let persisted_settings = composed.persisted_settings;
            log::debug!("已加载 {} 条设置", persisted_settings.len());
            crate::presentation::diagnostics::log_settings(&persisted_settings);
            app.manage(state.clone());

            // 3. 启动时抑制当前剪贴板内容，避免旧内容被轮询反复插入
            state.capture.suppress_current();

            // 4. 剪贴板监听：Windows 走事件驱动；其他平台或启动失败时退回轮询。
            //    事件只负责唤醒串行 worker，捕获本身仍在 application 层完成
            let event_state = state.clone();
            let event_app = app.handle().clone();
            let event_driven = crate::infrastructure::clipboard_watcher::spawn_listener(move || {
                crate::application::watcher::capture_and_notify(&event_state, &|| {
                    if let Err(e) = event_app.emit(EVENT_HISTORY_CHANGED, ()) {
                        log::warn!("通知前端刷新历史失败: {e}");
                    }
                });
            });
            if !event_driven {
                let watcher_app = app.handle().clone();
                crate::application::watcher::spawn_clipboard_watcher(state.clone(), POLL_INTERVAL, move || {
                    if let Err(e) = watcher_app.emit(EVENT_HISTORY_CHANGED, ()) {
                        log::warn!("通知前端刷新历史失败: {e}");
                    }
                });
            }

            // 5. 创建托盘图标（左键切换窗口，右键菜单）
            crate::presentation::tray::setup_tray(app.handle())?;
            // 同步持久化的自启动与托盘可见性
            let auto_start_enabled = persisted_settings
                .get(keys::AUTO_START)
                .map(|v| v.parse::<bool>().unwrap_or(false))
                .unwrap_or(false);
            let autostart_result = if auto_start_enabled {
                state.auto_start.enable()
            } else {
                state.auto_start.disable()
            };
            if let Err(e) = autostart_result {
                log::warn!("同步开机自启状态失败: {e}");
            };
            let hide_tray = persisted_settings
                .get(keys::HIDE_TRAY_ICON)
                .map(|v| v.parse::<bool>().unwrap_or(false))
                .unwrap_or(false);
            if let Err(e) = state.tray.set_visible(!hide_tray) {
                log::warn!("同步托盘可见性失败: {e}");
            }

            // 6. 按持久化的设置应用 Windows 原生材质（默认开启）
            let blur_enabled = persisted_settings
                .get("background_blur")
                .map(|v| v.parse::<bool>().unwrap_or(true))
                .unwrap_or(true);
            if let Err(e) = state.window_effects.set_blur(blur_enabled) {
                log::warn!("应用窗口材质失败: {e}");
            }

            // 7. 窗口失焦时隐藏到托盘；钉住（置顶）状态下保持显示
            if let Some(window) = app.get_webview_window("main") {
                // 窗口以隐藏状态创建，由前端首帧就绪后调用 show_main_window 显示；
                // 这里保留超时兜底，避免前端脚本异常时应用只剩托盘图标
                crate::presentation::window::spawn_show_fallback(window.clone());
                let watcher = window.clone();
                let pin_state = state.clone();
                let focus_state = state.clone();
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::Focused(false) = event {
                        // 用户切走时更新粘贴目标；粘贴流程自身造成的失焦已被抑制
                        focus_state.window_control.remember_foreground_on_blur();
                        if pin_state.is_window_pinned() {
                            log::debug!("窗口失焦，已固定，保持显示");
                            return;
                        }
                        log::debug!("窗口失焦，隐藏到托盘");
                        if let Err(e) = watcher.hide() {
                            log::warn!("失焦隐藏窗口失败: {e}");
                        }
                    }
                });
            }

            // 8. 注册显示/隐藏快捷键；Win+V 让位时固定用 Win+V，否则用持久化组合
            let platform_default = state.platform.capabilities().default_shortcut;
            let toggle_shortcut = persisted_settings
                .get(keys::TOGGLE_SHORTCUT)
                .cloned()
                .unwrap_or_else(|| platform_default.clone());
            state.set_toggle_shortcut(&toggle_shortcut);
            let effective_shortcut = if state.system.is_win_v_optimized().unwrap_or(false) {
                crate::application::use_case::WIN_V_SHORTCUT
            } else {
                toggle_shortcut.as_str()
            };
            state.shortcut_registry.replace(effective_shortcut, &platform_default)?;
            log::info!("全局快捷键已注册: {effective_shortcut}");

            log::info!("初始化完成，等待前端首帧就绪后显示窗口");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            presentation::command::list_history_page,
            presentation::command::count_history,
            presentation::command::copy_to_clipboard,
            presentation::command::paste_item,
            presentation::command::write_clipboard_text,
            presentation::command::export_history,
            presentation::command::import_history,
            presentation::command::toggle_pin,
            presentation::command::delete_item,
            presentation::command::clear_history,
            presentation::command::reorder_history,
            presentation::command::open_item,
            presentation::command::get_platform_capabilities,
            presentation::window::show_main_window,
            presentation::command::list_system_fonts,
            presentation::command::get_settings,
            presentation::command::set_setting,
            presentation::command::is_window_pinned,
            presentation::command::set_window_pinned,
            presentation::command::set_window_blur,
            presentation::command::set_toggle_shortcut,
            presentation::command::get_image_data_url,
            presentation::command::log_frontend_error,
            presentation::command::get_system_metrics,
            presentation::command::get_metric_history,
            presentation::command::webdav_test_connection,
            presentation::command::webdav_upload,
            presentation::command::webdav_download,
            presentation::command::webdav_list,
            presentation::command::list_tags,
            presentation::command::create_tag,
            presentation::command::rename_tag,
            presentation::command::delete_tag,
            presentation::command::add_item_tag,
            presentation::command::remove_item_tag,
            presentation::command::set_win_v_optimized,
            presentation::command::is_win_v_optimized,
            presentation::command::restart_explorer,
            presentation::command::is_elevated,
            presentation::command::restart_as_admin,
            presentation::command::is_elevated_autostart_enabled,
            presentation::command::set_elevated_autostart,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|_app, event| {
            if let tauri::RunEvent::Exit = event {
                log::info!("应用退出");
            }
        });
}
