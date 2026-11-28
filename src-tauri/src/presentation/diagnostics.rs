//! 启动诊断头：把运行环境与配置一次性写进日志，方便用户反馈问题时定位。
//! 只记录环境与设置值，不涉及剪贴板内容。

use std::collections::HashMap;
use std::path::Path;

use tauri::{AppHandle, Manager};

/// 一次启动一条横幅，结尾用分隔线收口，方便在日志里快速定位
const DIVIDER: &str = "========================================================";

/// 启动时一次性写入环境、版本与路径横幅，便于用户反馈问题时定位运行环境。
/// 只记录环境与设置值，不涉及剪贴板内容。
///
/// # 参数
/// - `app`: Tauri 应用句柄，用于读取应用标识与日志目录。
/// - `data_dir`: 应用数据目录路径。
/// - `db_path`: SQLite 数据库文件路径。
///
/// # 返回
/// 无返回值；诊断信息通过 `log::info` 写入日志。
pub fn log_startup_banner(app: &AppHandle, data_dir: &Path, db_path: &Path) {
    let os = os_info::get();
    let architecture = os.architecture().unwrap_or(std::env::consts::ARCH);
    let cores = std::thread::available_parallelism().map_or(0, |value| value.get());
    let webview = tauri::webview_version().unwrap_or_else(|e| format!("未知（{e}）"));
    // Windows 的 edition 能识别到 Windows 11；其他系统回退到类型 + 版本号
    let os_label = match os.edition() {
        Some(edition) => format!("{edition}（{} {}）", os.os_type(), os.version()),
        None => format!("{} {}", os.os_type(), os.version()),
    };

    let mut lines = vec![
        format!(
            "==================== raindrops {} ====================",
            env!("CARGO_PKG_VERSION")
        ),
        format!("启动时间: {}", local_time()),
        format!("运行模式: {}", if cfg!(debug_assertions) { "开发" } else { "生产" }),
        format!("操作系统: {os_label}（{architecture}，{cores} 逻辑核心）"),
    ];
    if let Ok(cpu) = std::env::var("PROCESSOR_IDENTIFIER") {
        lines.push(format!("处理器: {cpu}"));
    }
    lines.push(format!("WebView: {webview}"));
    lines.push(format!("应用标识: {}", app.config().identifier));
    lines.push(format!("数据目录: {}", data_dir.display()));
    lines.push(format!("数据库: {}", db_path.display()));
    if let Ok(log_dir) = app.path().app_log_dir() {
        lines.push(format!("日志文件: {}", log_dir.join("raindrops.log").display()));
    }
    lines.push(DIVIDER.to_owned());
    log::info!("\n{}", lines.join("\n"));
}

/// 持久化设置汇总；键按字母序输出，方便多次启动间对比。
///
/// # 参数
/// - `settings`: 持久化设置的「键 → 值」映射，为空时只记录「使用默认值」。
///
/// # 返回
/// 无返回值；汇总信息通过 `log::info` 写入日志。
pub fn log_settings(settings: &HashMap<String, String>) {
    if settings.is_empty() {
        log::info!("配置: 使用默认值（尚无持久化设置）");
        return;
    }
    let mut entries: Vec<_> = settings.iter().collect();
    entries.sort_by(|left, right| left.0.cmp(right.0));
    let summary = entries
        .into_iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join(", ");
    log::info!("配置: {summary}");
}

/// 首次显示前的窗口几何信息：尺寸、位置、缩放与所在显示器。
/// 任一属性获取失败时记录「未知」而不中断启动。
///
/// # 参数
/// - `window`: 待诊断的主窗口句柄。
///
/// # 返回
/// 无返回值；几何信息通过 `log::info` 写入日志。
pub fn log_window_state(window: &tauri::WebviewWindow) {
    let scale = window.scale_factor().unwrap_or(1.0);
    let size = window.inner_size().map_or_else(
        |e| format!("未知（{e}）"),
        |size| {
            format!(
                "{}x{} 物理 / {:.0}x{:.0} 逻辑",
                size.width,
                size.height,
                f64::from(size.width) / scale,
                f64::from(size.height) / scale
            )
        },
    );
    let position = window.outer_position().map_or_else(
        |e| format!("未知（{e}）"),
        |position| format!("({}, {})", position.x, position.y),
    );
    let monitor = window.current_monitor().ok().flatten().map_or_else(
        || "未知".to_owned(),
        |monitor| {
            format!(
                "{}x{} @ ({}, {})",
                monitor.size().width,
                monitor.size().height,
                monitor.position().x,
                monitor.position().y
            )
        },
    );
    log::info!("窗口: {size}，位置 {position}，缩放 {scale:.2}，显示器 {monitor}");
}

/// 本地时间；时区信息在多线程环境下不可用时回退到 UTC。
///
/// # 返回
/// 形如 `YYYY-MM-DD HH:MM:SS UTC±HH:MM` 的启动时间字符串，供诊断横幅使用。
fn local_time() -> String {
    use time::OffsetDateTime;

    match OffsetDateTime::now_local() {
        Ok(now) => {
            let minutes = now.offset().whole_minutes();
            let sign = if minutes < 0 { '-' } else { '+' };
            format!(
                "{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC{sign}{:02}:{:02}",
                now.year(),
                u8::from(now.month()),
                now.day(),
                now.hour(),
                now.minute(),
                now.second(),
                minutes.abs() / 60,
                minutes.abs() % 60
            )
        }
        Err(_) => {
            let now = OffsetDateTime::now_utc();
            format!(
                "{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC",
                now.year(),
                u8::from(now.month()),
                now.day(),
                now.hour(),
                now.minute(),
                now.second()
            )
        }
    }
}
