//! Tauri 命令：前端 IPC 入口，只做参数转换与用例调用。
//!
//! 线程模型：同步命令由 Tauri 在 UI 主线程执行，SQLite 查询、文件读写、剪贴板访问、
//! 字体扫描都会直接卡住界面。这类命令统一声明为 `async` 并用 [`run_blocking`] 搬到
//! 运行时的阻塞线程池；只有窗口/托盘/全局快捷键等必须留在主线程的操作才保持同步。

use std::collections::HashMap;

use base64::Engine;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

use crate::application::service::AppState;
use crate::application::use_case;
use crate::domain::entity::ClipboardItem;

/// 在阻塞线程池执行用例，避免占用 UI 主线程。
///
/// 用例本身是同步的（diesel、arboard、std::fs 均为阻塞 API），直接放进 async 任务
/// 仍会堵住 async 工作线程，所以必须走 `spawn_blocking`。
///
/// # 参数
/// - `task`: 在阻塞线程池中执行的同步闭包，返回用例结果。
///
/// # 返回
/// `Ok(T)` 为用例返回值；`Err` 为后台任务被取消/崩溃或用例自身失败信息。
async fn run_blocking<T, F>(task: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(task)
        .await
        .map_err(|e| format!("后台任务执行失败: {e}"))?
}

/// 分页查询历史：按关键词/类型/链接筛选，返回当前页条目。
/// 前端调用 `invoke('list_history_page', {...})`；SQLite 查询搬到阻塞线程执行。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态，提供仓储与用例依赖。
/// - `keyword`: 关键词片段，空字符串表示不过滤（实际由用例决定是否忽略）。
/// - `kind`: 内容类型字符串，空字符串表示全部类型。
/// - `offset`: 分页偏移量，即跳过的条目数。
/// - `limit`: 本页最多返回条数。
///
/// # 返回
/// `Ok(Vec<ClipboardItem>)` 为当前页条目；`Err` 为查询失败信息。
#[tauri::command]
pub async fn list_history_page(
    state: State<'_, AppState>,
    keyword: String,
    kind: String,
    offset: i64,
    limit: i64,
    tag: Option<String>,
) -> Result<Vec<ClipboardItem>, String> {
    let state = state.inner().clone();
    run_blocking(move || use_case::list_history_page(&state, &keyword, &kind, offset, limit, tag.as_deref())).await
}

/// 总条数单独一次调用：翻页时不再重复全表统计。
/// 前端调用 `invoke('count_history', { keyword, kind })`。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态。
/// - `keyword`: 与 `list_history_page` 一致的关键词筛选条件。
/// - `kind`: 与 `list_history_page` 一致的类型筛选条件。
///
/// # 返回
/// `Ok(count)` 为满足当前筛选的总条数，供前端算总页数；`Err` 为统计失败信息。
#[tauri::command]
pub async fn count_history(
    state: State<'_, AppState>,
    keyword: String,
    kind: String,
    tag: Option<String>,
) -> Result<i64, String> {
    let state = state.inner().clone();
    run_blocking(move || use_case::count_history(&state, &keyword, &kind, tag.as_deref())).await
}

/// 把指定历史条目的内容写入系统剪贴板。
/// 前端调用 `invoke('copy_to_clipboard', { id })`，只复制不隐藏窗口。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态。
/// - `id`: 要复制的历史条目主键。
///
/// # 返回
/// `Ok(())` 表示写入成功；`Err` 为条目不存在或剪贴板写入失败信息。
#[tauri::command]
pub async fn copy_to_clipboard(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    let state = state.inner().clone();
    run_blocking(move || use_case::copy_to_clipboard(&state, id)).await
}

/// 粘贴条目：写剪贴板、隐藏窗口、恢复前台与按键注入都是阻塞操作，
/// 放到阻塞线程后，界面不会因为其中的焦点等待（约 60ms）掉帧。
/// 前端调用 `invoke('paste_item', { id })`；不支持按键注入的平台只写剪贴板。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态。
/// - `id`: 要粘贴的历史条目主键。
///
/// # 返回
/// `Ok(())` 表示流程执行完成；`Err` 为条目不存在或写剪贴板失败信息。
#[tauri::command]
pub async fn paste_item(app: AppHandle, state: State<'_, AppState>, id: i64) -> Result<(), String> {
    let state = state.inner().clone();
    let moved = run_blocking(move || use_case::paste_item(&state, id)).await?;
    // 条目顺序变化后通知前端刷新；未开启该设置时不发多余事件
    if moved && let Err(e) = app.emit(crate::presentation::EVENT_HISTORY_CHANGED, ()) {
        log::warn!("通知前端刷新历史失败: {e}");
    }
    Ok(())
}

/// 把前端传入的临时文本直接写入剪贴板，不进入历史库。
/// 前端调用 `invoke('write_clipboard_text', { text })`，用于「复制后手动编辑」等场景。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态。
/// - `text`: 要写入剪贴板的文本内容。
///
/// # 返回
/// `Ok(())` 表示写入成功；`Err` 为剪贴板写入失败信息。
#[tauri::command]
pub async fn write_clipboard_text(state: State<'_, AppState>, text: String) -> Result<(), String> {
    let state = state.inner().clone();
    run_blocking(move || use_case::copy_text(&state, &text)).await
}

/// 读取图片条目的完整 PNG 并转成 data URL，供前端放大预览。
/// 前端调用 `invoke('get_image_data_url', { id })`。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态。
/// - `id`: 图片条目主键。
///
/// # 返回
/// `Ok(Some(data_url))` 为可直接用于 `img.src` 的 data URL；
/// `Ok(None)` 表示条目不存在或不是图片；`Err` 为读库/编码失败信息。
#[tauri::command]
pub async fn get_image_data_url(state: State<'_, AppState>, id: i64) -> Result<Option<String>, String> {
    let state = state.inner().clone();
    // 整图 PNG + base64 可能有几 MB，不能放在 UI 线程
    run_blocking(move || {
        let png = use_case::get_image_png(&state, id)?;
        Ok(png.map(|png| {
            format!(
                "data:image/png;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(png)
            )
        }))
    })
    .await
}

/// 导出全部历史；文件对话框与文件读写由 application 用例编排。
/// 前端调用 `invoke('export_history')`，由用户选择保存路径。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态。
///
/// # 返回
/// `Ok(true)` 表示导出完成；`Ok(false)` 表示用户取消或未选择路径；`Err` 为导出失败信息。
#[tauri::command]
pub async fn export_history(state: State<'_, AppState>) -> Result<bool, String> {
    let state = state.inner().clone();
    run_blocking(move || use_case::export_history(&state)).await
}

/// 从用户选择的 JSON 备份导入。
/// 前端调用 `invoke('import_history')`，用例负责校验格式、判重与批量入库。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态。
///
/// # 返回
/// `Ok(Some(count))` 为成功导入条数；`Ok(None)` 表示取消或没有可导入条目；`Err` 为导入失败信息。
#[tauri::command]
pub async fn import_history(state: State<'_, AppState>) -> Result<Option<usize>, String> {
    let state = state.inner().clone();
    run_blocking(move || use_case::import_history(&state)).await
}

/// 切换条目的置顶状态。
/// 前端调用 `invoke('toggle_pin', { id })`，置顶条目在列表中优先展示。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态。
/// - `id`: 要切换置顶的条目主键。
///
/// # 返回
/// `Ok(())` 表示状态已更新；`Err` 为条目不存在或写库失败信息。
#[tauri::command]
pub async fn toggle_pin(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    let state = state.inner().clone();
    run_blocking(move || use_case::toggle_pin(&state, id)).await
}

/// 删除指定历史条目及其关联图片。
/// 前端调用 `invoke('delete_item', { id })`，删除与图片清理在同一事务中完成。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态。
/// - `id`: 待删除条目主键。
///
/// # 返回
/// `Ok(())` 表示删除成功；`Err` 为写库失败信息。
#[tauri::command]
pub async fn delete_item(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    let state = state.inner().clone();
    run_blocking(move || use_case::delete_item(&state, id)).await
}

/// 用系统默认程序打开条目：链接直接打开，文件先落到缓存目录再打开。
/// 前端调用 `invoke('open_item', { id })`；缓存目录由用例经 FileStoragePort 准备。
///
/// # 参数
/// - `app`: Tauri 应用句柄，用于取缓存目录并调用 opener 插件。
/// - `state`: Tauri 注入的应用状态。
/// - `id`: 待打开条目主键。
///
/// # 返回
/// `Ok(())` 表示已交给系统打开；`Err` 为缓存目录解析、用例执行或打开失败信息。
#[tauri::command]
pub async fn open_item(app: AppHandle, state: State<'_, AppState>, id: i64) -> Result<(), String> {
    let state = state.inner().clone();
    run_blocking(move || {
        let cache_dir = app
            .path()
            .app_cache_dir()
            .map_err(|e| format!("获取缓存目录失败: {e}"))?;
        match use_case::open_item(&state, &cache_dir, id)? {
            use_case::OpenTarget::Path(path) => app
                .opener()
                .open_path(path.to_string_lossy().into_owned(), None::<&str>)
                .map_err(|e| format!("打开失败: {e}")),
            use_case::OpenTarget::Url(url) => app
                .opener()
                .open_url(url, None::<&str>)
                .map_err(|e| format!("打开链接失败: {e}")),
        }
    })
    .await
}

/// 按前端拖拽后的 id 顺序持久化历史排序。
/// 前端调用 `invoke('reorder_history', { orderedIds })`。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态。
/// - `ordered_ids`: 按期望展示顺序排列的条目主键列表，索引即新排序值。
///
/// # 返回
/// `Ok(())` 表示排序已写入；`Err` 为写库失败信息。
#[tauri::command]
pub async fn reorder_history(state: State<'_, AppState>, ordered_ids: Vec<i64>) -> Result<(), String> {
    let state = state.inner().clone();
    run_blocking(move || use_case::reorder_history(&state, &ordered_ids)).await
}

/// 前端日志写入同一份日志文件（release 版没有控制台）。
/// 只接受短文本，避免前端把大对象或剪贴板内容带进日志。
/// 前端调用 `invoke('log_frontend_error', { level, message })`，同步执行无需阻塞线程池。
///
/// # 参数
/// - `level`: 日志级别字符串，识别 `debug`/`info`/`warn`，其余按 `error` 处理。
/// - `message`: 日志内容，最多截取前 2000 个字符。
///
/// # 返回
/// 无返回值；日志写入失败由 log 框架内部处理。
#[tauri::command]
pub fn log_frontend_error(level: String, message: String) {
    let message: String = message.chars().take(2000).collect();
    match level.as_str() {
        "debug" => log::debug!("[frontend] {message}"),
        "info" => log::info!("[frontend] {message}"),
        "warn" => log::warn!("[frontend] {message}"),
        _ => log::error!("[frontend] {message}"),
    }
}

/// 清空全部历史条目与图片。
/// 前端调用 `invoke('clear_history')`，操作不可撤销，图片与条目在同一事务中删除。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态。
///
/// # 返回
/// `Ok(())` 表示清空成功；`Err` 为写库失败信息。
#[tauri::command]
pub async fn clear_history(state: State<'_, AppState>) -> Result<(), String> {
    let state = state.inner().clone();
    run_blocking(move || use_case::clear_history(&state)).await
}

/// 当前平台能力：纯内存读取，保持同步即可。
/// 前端调用 `invoke('get_platform_capabilities')` 决定降级行为与默认快捷键文案。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态，内含平台端口。
///
/// # 返回
/// `PlatformCapabilities` 快照，包含系统名、粘贴/光标/材质支持情况与默认快捷键。
#[tauri::command]
pub fn get_platform_capabilities(state: State<'_, AppState>) -> crate::application::port::PlatformCapabilities {
    state.platform.capabilities()
}

/// 读取系统已安装字体家族名；首次扫描字体目录可能耗时数百毫秒，不能放在主线程。
/// 前端调用 `invoke('list_system_fonts')` 填充设置页字体下拉框。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态。
///
/// # 返回
/// `Ok(Vec<String>)` 为排序去重的字体家族名列表；`Err` 为扫描失败信息。
#[tauri::command]
pub async fn list_system_fonts(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let state = state.inner().clone();
    run_blocking(move || use_case::list_system_fonts(&state)).await
}

/// 读取全部持久化设置为键值对。
/// 前端调用 `invoke('get_settings')` 初始化设置页表单。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态。
///
/// # 返回
/// `Ok(HashMap)` 为「设置键 → 字符串值」映射；`Err` 为读库失败信息。
#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<HashMap<String, String>, String> {
    let state = state.inner().clone();
    run_blocking(move || use_case::get_settings(&state)).await
}

/// 设置写入可能触发系统级副作用（自启注册表、托盘可见性、历史裁剪），都在阻塞线程执行。
/// 前端调用 `invoke('set_setting', { key, value })`。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态。
/// - `key`: 设置项名称。
/// - `value`: 待保存的字符串值。
///
/// # 返回
/// `Ok(())` 表示设置已持久化且副作用完成；`Err` 为写库或系统设置失败信息。
#[tauri::command]
pub async fn set_setting(state: State<'_, AppState>, key: String, value: String) -> Result<(), String> {
    let state = state.inner().clone();
    run_blocking(move || use_case::set_setting(&state, key, value)).await
}

/// 查询主窗口当前是否置顶。
/// 前端调用 `invoke('is_window_pinned')` 同步初始化置顶开关。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态，内部缓存置顶标志。
///
/// # 返回
/// `true` 表示主窗口当前始终置顶，否则 `false`。
#[tauri::command]
pub fn is_window_pinned(state: State<'_, AppState>) -> bool {
    state.is_window_pinned()
}

/// 设置主窗口置顶状态，并同步前端可见的状态位。
/// 前端调用 `invoke('set_window_pinned', { pinned })`；窗口不存在时仍更新状态位。
///
/// # 参数
/// - `app`: Tauri 应用句柄，用于按 id 定位主窗口。
/// - `state`: Tauri 注入的应用状态，用于同步置顶标志。
/// - `pinned`: `true` 置顶，`false` 取消置顶。
///
/// # 返回
/// `Ok(())` 表示设置成功；`Err` 为窗口置顶操作失败信息。
#[tauri::command]
pub fn set_window_pinned(app: AppHandle, state: State<'_, AppState>, pinned: bool) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("main") {
        window
            .set_always_on_top(pinned)
            .map_err(|e| format!("设置窗口置顶失败: {e}"))?;
    }
    state.set_window_pinned(pinned);
    log::debug!("窗口置顶状态: {pinned}");
    Ok(())
}

/// 切换主窗口原生材质（Windows 上的 Acrylic/Mica）。
/// 前端调用 `invoke('set_window_blur', { enabled })`；非 Windows 平台为空实现降级。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态，内含窗口材质端口。
/// - `enabled`: `true` 开启材质，`false` 移除材质。
///
/// # 返回
/// `Ok(())` 表示设置成功或平台不支持；`Err` 为材质应用失败信息。
#[tauri::command]
pub fn set_window_blur(state: State<'_, AppState>, enabled: bool) -> Result<(), String> {
    log::debug!("窗口原生材质: {enabled}");
    state.window_effects.set_blur(enabled)
}

/// 修改显示/隐藏快捷键：注册、回滚与持久化都在 application 用例中。
/// 必须留在主线程——全局快捷键要注册到主线程的消息循环上，换线程注册后热键
/// 即使按下也不会有回调。前端调用 `invoke('set_toggle_shortcut', { shortcut })`。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态。
/// - `shortcut`: 新快捷键字符串，如 `Ctrl+Shift+V`；非法时由用例回退到旧组合。
///
/// # 返回
/// `Ok(())` 表示新快捷键已生效并持久化；`Err` 为解析、注册或保存失败信息。
#[tauri::command]
pub fn set_toggle_shortcut(state: State<'_, AppState>, shortcut: String) -> Result<(), String> {
    use_case::set_toggle_shortcut(&state, shortcut)
}

/// 立即采集一次系统资源快照。
/// 前端调用 `invoke('get_system_metrics')` 获取进程/系统内存、磁盘与数据占用。
/// 采集涉及目录遍历，放到阻塞线程池执行以免占用 UI 主线程。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态，提供指标端口。
///
/// # 返回
/// 当前时刻的资源快照，平台不支持的字段为 null。
#[tauri::command]
pub async fn get_system_metrics(state: State<'_, AppState>) -> Result<crate::domain::metrics::MetricsSnapshot, String> {
    let state = state.inner().clone();
    run_blocking(move || Ok(use_case::get_system_metrics(&state))).await
}

/// 查询后台定时采样保留的历史曲线。
/// 前端调用 `invoke('get_metric_history', { limit })` 获取折线数据。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态，提供指标端口。
/// - `limit`: 最多返回的采样点数，0 表示返回全部。
///
/// # 返回
/// 含采样间隔与快照序列的历史响应。
#[tauri::command]
pub fn get_metric_history(state: State<'_, AppState>, limit: usize) -> crate::domain::metrics::MetricsHistory {
    use_case::get_metric_history(&state, limit)
}

/// 测试 WebDAV 连接：用 PROPFIND 探测地址与凭据是否可用。
/// 前端调用 `invoke('webdav_test_connection', { config })`。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态，提供 WebDAV 端口。
/// - `config`: 连接配置（地址、用户名、密码）。
///
/// # 返回
/// `Ok(())` 表示连接成功；认证失败或网络错误返回错误信息。
#[tauri::command]
pub async fn webdav_test_connection(
    state: State<'_, AppState>,
    config: crate::domain::sync::WebDavConfig,
) -> Result<(), String> {
    let state = state.inner().clone();
    use_case::test_connection(&state, &config).await
}

/// 导出当前历史并上传到 WebDAV。
/// 前端调用 `invoke('webdav_upload', { config, remotePath })`。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态。
/// - `config`: 连接配置。
/// - `remote_path`: 远端文件路径。
///
/// # 返回
/// 成功返回导出条目数与路径，失败返回错误信息。
#[tauri::command]
pub async fn webdav_upload(
    state: State<'_, AppState>,
    config: crate::domain::sync::WebDavConfig,
    remote_path: String,
) -> Result<crate::domain::sync::UploadResult, String> {
    let state = state.inner().clone();
    use_case::upload_backup(&state, &config, &remote_path).await
}

/// 从 WebDAV 下载备份并导入历史。
/// 前端调用 `invoke('webdav_download', { config, remotePath })`。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态。
/// - `config`: 连接配置。
/// - `remote_path`: 远端文件路径。
///
/// # 返回
/// 成功返回新增条目数与路径，失败返回错误信息。
#[tauri::command]
pub async fn webdav_download(
    state: State<'_, AppState>,
    config: crate::domain::sync::WebDavConfig,
    remote_path: String,
) -> Result<crate::domain::sync::DownloadResult, String> {
    let state = state.inner().clone();
    use_case::download_backup(&state, &config, &remote_path).await
}

/// 列出 WebDAV 目录下的备份文件。
/// 前端调用 `invoke('webdav_list', { config, remotePath })`。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态。
/// - `config`: 连接配置。
/// - `remote_path`: 远端目录路径，空字符串表示根目录。
///
/// # 返回
/// 成功返回备份文件条目列表，失败返回错误信息。
#[tauri::command]
pub async fn webdav_list(
    state: State<'_, AppState>,
    config: crate::domain::sync::WebDavConfig,
    remote_path: String,
) -> Result<Vec<crate::domain::sync::RemoteBackup>, String> {
    let state = state.inner().clone();
    use_case::list_backups(&state, &config, &remote_path).await
}

/// 列出全部自定义标签，带各自挂了多少条目。
/// 前端调用 `invoke('list_tags')`。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态。
///
/// # 返回
/// 按名称升序的标签列表；查询失败返回错误信息。
#[tauri::command]
pub async fn list_tags(state: State<'_, AppState>) -> Result<Vec<crate::domain::entity::Tag>, String> {
    let state = state.inner().clone();
    run_blocking(move || use_case::list_tags(&state)).await
}

/// 新建标签；同名直接返回既有标签。
/// 前端调用 `invoke('create_tag', { name, color })`。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态。
/// - `name`: 标签名，首尾空白会被去掉，最多 32 字符。
/// - `color`: 可选颜色，须为 `#rrggbb`。
///
/// # 返回
/// 创建或既有的标签实体；校验或写库失败返回错误信息。
#[tauri::command]
pub async fn create_tag(
    state: State<'_, AppState>,
    name: String,
    color: Option<String>,
) -> Result<crate::domain::entity::Tag, String> {
    let state = state.inner().clone();
    run_blocking(move || use_case::create_tag(&state, &name, color.as_deref())).await
}

/// 重命名标签。
/// 前端调用 `invoke('rename_tag', { id, name })`。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态。
/// - `id`: 标签主键。
/// - `name`: 新名称。
///
/// # 返回
/// 成功返回 `Ok(())`；校验失败、重名或写库失败返回错误信息。
#[tauri::command]
pub async fn rename_tag(state: State<'_, AppState>, id: i64, name: String) -> Result<(), String> {
    let state = state.inner().clone();
    run_blocking(move || use_case::rename_tag(&state, id, &name)).await
}

/// 删除标签及其与条目的全部关联。
/// 前端调用 `invoke('delete_tag', { id })`。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态。
/// - `id`: 标签主键。
///
/// # 返回
/// 成功返回 `Ok(())`；写库失败返回错误信息。
#[tauri::command]
pub async fn delete_tag(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    let state = state.inner().clone();
    run_blocking(move || use_case::delete_tag(&state, id)).await
}

/// 给条目挂标签。
/// 前端调用 `invoke('add_item_tag', { itemId, tagId })`。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态。
/// - `item_id`: 条目主键。
/// - `tag_id`: 标签主键。
///
/// # 返回
/// `Ok(true)` 为新建立关联，`Ok(false)` 为已存在；写库失败返回错误信息。
#[tauri::command]
pub async fn add_item_tag(state: State<'_, AppState>, item_id: i64, tag_id: i64) -> Result<bool, String> {
    let state = state.inner().clone();
    run_blocking(move || use_case::add_item_tag(&state, item_id, tag_id)).await
}

/// 移除条目的标签。
/// 前端调用 `invoke('remove_item_tag', { itemId, tagId })`。
///
/// # 参数
/// - `state`: Tauri 注入的应用状态。
/// - `item_id`: 条目主键。
/// - `tag_id`: 标签主键。
///
/// # 返回
/// 成功返回 `Ok(())`；写库失败返回错误信息。
#[tauri::command]
pub async fn remove_item_tag(state: State<'_, AppState>, item_id: i64, tag_id: i64) -> Result<(), String> {
    let state = state.inner().clone();
    run_blocking(move || use_case::remove_item_tag(&state, item_id, tag_id)).await
}

/// 让位 Win+V：关闭系统剪贴板历史并从 DisabledHotkeys 中加/删 V。
/// 前端调用 `invoke('set_win_v_optimized', { enable })`。
/// 注册表改动需重启资源管理器才生效，重启操作由 `restart_explorer` 命令单独触发。
///
/// # 参数
/// - `enable`: true 表示让位给本应用，false 表示恢复系统默认。
///
/// # 返回
/// 返回注册表是否实际发生改动。
#[tauri::command]
pub fn set_win_v_optimized(state: State<'_, AppState>, enable: bool) -> Result<bool, String> {
    use_case::set_win_v_optimized(&state, enable)
}

/// 查询 Win+V 是否已让位（V 被禁用且系统剪贴板历史关闭）。
#[tauri::command]
pub fn is_win_v_optimized(state: State<'_, AppState>) -> Result<bool, String> {
    use_case::is_win_v_optimized(&state)
}

/// 重启资源管理器，让 Win+V 热键改动立即生效。
#[tauri::command]
pub fn restart_explorer(state: State<'_, AppState>) -> Result<(), String> {
    use_case::restart_explorer(&state)
}

/// 当前进程是否已是管理员（UAC 提权后的完整令牌）。
#[tauri::command]
pub fn is_elevated(state: State<'_, AppState>) -> bool {
    use_case::is_elevated(&state)
}

/// 以管理员身份重启应用：触发 UAC，用户确认后新进程以管理员运行、当前进程退出。
/// 前端调用 `invoke('restart_as_admin')`；UAC 被取消时返回错误且当前进程保持运行。
#[tauri::command]
pub fn restart_as_admin(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    use_case::restart_as_admin(&state)?;
    // ShellExecute 成功后才退出当前进程，避免用户取消 UAC 后应用消失
    app.exit(0);
    Ok(())
}

/// 查询提权自启（计划任务）是否已安装。
#[tauri::command]
pub fn is_elevated_autostart_enabled(state: State<'_, AppState>) -> bool {
    use_case::is_elevated_autostart_enabled(&state)
}

/// 开关提权自启：通过一次性提权 helper 安装/卸载最高权限登录任务。
/// 用户是管理员但当前为限制令牌时走 helper（一次 UAC）；已是完整管理员令牌则直接操作。
///
/// # 参数
/// - `enable`: true 安装任务，false 卸载任务。
///
/// # 返回
/// 成功返回 `Ok(())`；UAC 取消或系统操作失败返回错误。
#[tauri::command]
pub fn set_elevated_autostart(state: State<'_, AppState>, enable: bool) -> Result<(), String> {
    use_case::set_elevated_autostart(&state, enable)
}
