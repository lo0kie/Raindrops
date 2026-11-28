//! 组合根：把 infrastructure 实现装配成 application 的 AppState。
//! lib.rs 只保留插件注册、启动副作用与命令注册。

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use tauri::AppHandle;

use crate::application::port::PassthroughTransformer;
use crate::application::service::{AppState, AppStateDeps};
use crate::domain::repository::{ClipboardRepository, SettingsRepository};
use crate::domain::service::keys;
use crate::infrastructure::clipboard::SystemClipboard;
use crate::infrastructure::file_dialog::SystemFileDialog;
use crate::infrastructure::file_storage::SystemFileStorage;
use crate::infrastructure::fonts::SystemFonts;
use crate::infrastructure::image_codec::SystemImageCodec;
use crate::infrastructure::metrics::{DEFAULT_INTERVAL_SECONDS, SystemMetrics};
use crate::infrastructure::persistence::SqliteClipboardRepository;
use crate::infrastructure::platform::SystemPlatform;
use crate::infrastructure::shell::SystemShellIntegration;
use crate::infrastructure::shortcut_registry::TauriShortcutRegistry;
use crate::infrastructure::webdav::WebDavStorage;
use crate::infrastructure::window_effects::TauriWindowEffects;
use crate::infrastructure::window_focus::SystemWindowControl;
use crate::infrastructure::window_visibility::TauriWindowVisibility;

/// 组装后的启动状态：AppState 与本次启动读取到的持久化设置
pub struct ComposedState {
    pub state: AppState,
    pub persisted_settings: HashMap<String, String>,
}

/**
 * 按依赖顺序装配所有端口实现，并应用启动时需要的持久化设置。
 * @param app - Tauri 应用句柄，供需要窗口/插件的适配器使用
 * @param data_dir - 应用数据目录，供指标采集统计占用与所在磁盘
 * @param db_path - 已确定的历史数据库路径
 * @returns 组装好的 AppState 与持久化设置；初始化失败返回错误信息
 */
pub fn compose(app: &AppHandle, data_dir: &Path, db_path: &Path) -> Result<ComposedState, String> {
    let repository = Arc::new(SqliteClipboardRepository::open(db_path)?);
    let settings: Arc<dyn SettingsRepository> = repository.clone();
    let repo: Arc<dyn ClipboardRepository> = repository;
    let persisted_settings = settings.get_all().unwrap_or_else(|e| {
        log::warn!("读取设置失败，本次启动使用默认值: {e}");
        Default::default()
    });
    let max_items = persisted_settings
        .get(keys::MAX_ITEMS)
        .and_then(|v| v.parse::<i64>().ok())
        .filter(|v| *v > 0)
        .unwrap_or(10_000);
    let shell = Arc::new(SystemShellIntegration::new(app.clone()));
    // 指标采集器：一份注入 AppState 供查询，一份供后台线程定时采样
    let metrics = Arc::new(SystemMetrics::new(data_dir.to_path_buf(), db_path.to_path_buf()));
    spawn_metrics_sampler(metrics.clone(), DEFAULT_INTERVAL_SECONDS);
    let state = AppState::new(AppStateDeps {
        repository: repo,
        settings: settings.clone(),
        clipboard: Arc::new(SystemClipboard::new()?),
        // 复制内容后处理扩展点：默认透传，需要改写时替换成自定义实现
        transformer: Arc::new(PassthroughTransformer),
        image_codec: Arc::new(SystemImageCodec),
        file_storage: Arc::new(SystemFileStorage),
        window_control: Arc::new(SystemWindowControl),
        window_effects: Arc::new(TauriWindowEffects::new(app.clone())),
        platform: Arc::new(SystemPlatform),
        file_dialog: Arc::new(SystemFileDialog::new(app.clone())),
        shortcut_registry: Arc::new(TauriShortcutRegistry::new(
            app.clone(),
            crate::presentation::window::on_toggle_shortcut,
        )),
        window_visibility: Arc::new(TauriWindowVisibility::new(app.clone())),
        fonts: Arc::new(SystemFonts),
        auto_start: shell.clone(),
        tray: shell,
        metrics,
        webdav: Arc::new(WebDavStorage),
        system: Arc::new(crate::infrastructure::windows_system::TauriSystemIntegration),
    });
    state.set_max_items(max_items);
    state.set_show_at_cursor(
        persisted_settings
            .get(keys::SHOW_AT_CURSOR)
            .map(|v| v.parse::<bool>().unwrap_or(false))
            .unwrap_or(false),
    );
    state.set_auto_start_enabled(
        persisted_settings
            .get(keys::AUTO_START)
            .map(|v| v.parse::<bool>().unwrap_or(false))
            .unwrap_or(false),
    );
    Ok(ComposedState {
        state,
        persisted_settings,
    })
}

/**
 * 启动后台采样线程：按固定间隔把系统资源快照写入环形缓冲。
 * 线程随进程退出而结束，不持有 AppHandle，不阻塞 UI。
 * @param metrics - 采集器共享句柄，与注入 AppState 的是同一个实例
 * @param interval_seconds - 采样间隔（秒），为 0 时不启动
 * @returns 无返回值
 */
fn spawn_metrics_sampler(metrics: Arc<SystemMetrics>, interval_seconds: u64) {
    if interval_seconds == 0 {
        return;
    }
    if let Err(e) = std::thread::Builder::new()
        .name("raindrops-metrics".to_owned())
        .spawn(move || {
            loop {
                std::thread::sleep(std::time::Duration::from_secs(interval_seconds));
                metrics.sample_and_record();
            }
        })
    {
        log::warn!("指标采样线程启动失败: {e}");
    }
}
