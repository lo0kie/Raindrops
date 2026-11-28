//! 应用层端口：把剪贴板、文件写入等外部能力抽象成 trait。
//! application 只依赖这些契约，具体实现在 infrastructure。

use std::io::Write;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::domain::entity::ClipboardItem;

/// 阶段一：只取系统剪贴板的 RGBA 像素，用于指纹判重（不做任何编码）
#[derive(Debug, Clone)]
pub struct RawClipboardImage {
    /// 图片宽度（像素）
    pub width: u32,
    /// 图片高度（像素）
    pub height: u32,
    /// RGBA 像素字节，用于计算图片指纹
    pub pixels: Vec<u8>,
}

/// 阶段二：确认是新图片后再生成的编码结果
#[derive(Debug, Clone)]
pub struct ClipboardImage {
    /// 图片宽度（像素）
    pub width: u32,
    /// 图片高度（像素）
    pub height: u32,
    /// 编码后的原图 PNG 字节
    pub png: Vec<u8>,
    /// 缩略图 PNG 字节
    pub thumb_png: Vec<u8>,
    /// 缩略图 data URL，供前端直接展示
    pub thumbnail: String,
}

/// 系统剪贴板端口
pub trait ClipboardPort: Send + Sync {
    /// 读取当前剪贴板文本。
    ///
    /// # 返回
    /// 存在文本内容时返回字符串，否则返回 `None`。
    fn read_text(&self) -> Option<String>;
    /// 读取当前剪贴板图片的 RGBA 像素（不做编码）。
    ///
    /// # 返回
    /// 存在图片时返回原始像素数据，否则返回 `None`。
    fn read_image_pixels(&self) -> Option<RawClipboardImage>;
    /// 读取附加元数据：HTML 富文本与复制来源（应用名、窗口标题）。
    /// 平台不支持或采集失败时对应字段为 None，不影响主内容捕获。
    ///
    /// # 返回
    /// 采集到的元数据集合。
    fn read_meta(&self) -> ClipboardMeta {
        ClipboardMeta::default()
    }
    /// 把文本写入系统剪贴板。
    ///
    /// # 参数
    /// - `text`: 待写入的文本
    ///
    /// # 返回
    /// 写入成功返回 `Ok(())`，失败返回错误信息。
    fn write_text(&self, text: &str) -> Result<(), String>;
    /// 把 PNG 图片写入系统剪贴板。
    ///
    /// # 参数
    /// - `png`: 待写入的原图 PNG 字节
    ///
    /// # 返回
    /// 写入成功返回 `Ok(())`，失败返回错误信息。
    fn write_image(&self, png: &[u8]) -> Result<(), String>;

    /// 剪贴板变更序号：内容没变时序号不变，监听循环据此跳过读取。
    /// 平台不提供时返回 None，调用方回退为每次轮询都读取内容。
    ///
    /// # 返回
    /// 支持变更检测的平台返回当前序号，否则返回 `None`。
    fn change_token(&self) -> Option<u64> {
        None
    }
}

/// 剪贴板附加元数据：富文本与复制来源，随一次捕获采集。
#[derive(Debug, Clone, Default)]
pub struct ClipboardMeta {
    /// 原始 HTML 富文本（仅文本复制可能有）
    pub html: Option<String>,
    /// 复制时所在应用名
    pub source_app: Option<String>,
    /// 复制时所在窗口标题
    pub source_title: Option<String>,
}

/// 备份导入时的图片准备结果
#[derive(Debug, Clone)]
pub struct PreparedImage {
    /// 基于解码像素计算的内容指纹
    pub fingerprint: String,
    /// 图片元数据（宽高与缩略图 data URL）
    pub meta: crate::domain::value_object::ImageMeta,
    /// 缩略图 PNG 字节
    pub thumb_png: Vec<u8>,
}

/// 图片编解码端口：剪贴板捕获与备份导入共用同一套指纹/缩略图口径
pub trait ImageCodecPort: Send + Sync {
    /// 原始 RGBA 像素 → PNG + 缩略图
    ///
    /// # 参数
    /// - `raw`: 从剪贴板读取的原始 RGBA 像素
    ///
    /// # 返回
    /// 编码后的 PNG、缩略图与元数据；编码失败返回错误信息。
    fn encode_pixels(&self, raw: RawClipboardImage) -> Result<ClipboardImage, String>;
    /// 已有 PNG → 解码像素指纹、缩略图与元数据
    ///
    /// # 参数
    /// - `png`: 备份中导入的原图 PNG 字节
    ///
    /// # 返回
    /// 图片准备结果（指纹、元数据、缩略图）；解码失败返回错误信息。
    fn prepare_png(&self, png: &[u8]) -> Result<PreparedImage, String>;
}

/// 文件写入端口（导出临时文件等）
pub trait FileStoragePort: Send + Sync {
    /// 确保目录存在（递归创建），用于缓存/导出前的准备。
    ///
    /// # 参数
    /// - `path`: 需要确保存在的目录路径
    ///
    /// # 返回
    /// 创建成功返回 `Ok(())`，失败返回错误信息。
    fn ensure_dir(&self, path: &Path) -> Result<(), String>;
    /// 把字节内容写入指定路径。
    ///
    /// # 参数
    /// - `path`: 目标文件路径
    /// - `contents`: 待写入的字节内容
    ///
    /// # 返回
    /// 写入成功返回 `Ok(())`，失败返回错误信息。
    fn write(&self, path: &Path, contents: &[u8]) -> Result<(), String>;
    /// 读取指定文件的全部字节。
    ///
    /// # 参数
    /// - `path`: 待读取的文件路径
    ///
    /// # 返回
    /// 成功返回文件字节内容，失败返回错误信息。
    fn read(&self, path: &Path) -> Result<Vec<u8>, String>;
    /// 打开文件用于流式写入，避免把大备份整体缓存在内存
    ///
    /// # 参数
    /// - `path`: 待创建的文件路径
    ///
    /// # 返回
    /// 成功返回可写的输出流（Send），失败返回错误信息。
    fn create(&self, path: &Path) -> Result<Box<dyn Write + Send>, String>;
    /// 文件字节数，供导入前做大小限制
    ///
    /// # 参数
    /// - `path`: 待查询的文件路径
    ///
    /// # 返回
    /// 成功返回文件字节数，失败返回错误信息。
    fn len(&self, path: &Path) -> Result<u64, String>;
    /// 删除文件（流式导出失败时清理半成品）
    ///
    /// # 参数
    /// - `path`: 待删除的文件路径
    ///
    /// # 返回
    /// 删除成功返回 `Ok(())`，失败返回错误信息。
    fn remove(&self, path: &Path) -> Result<(), String>;
}

/// 文件对话框端口：只返回用户选择的路径，读写仍由 FileStoragePort 完成
pub trait FileDialogPort: Send + Sync {
    /// 弹出保存对话框，让用户选择 JSON 导出路径。
    ///
    /// # 参数
    /// - `default_name`: 对话框预填的默认文件名
    ///
    /// # 返回
    /// 用户确认时返回目标路径；取消返回 `None`；对话框错误返回错误信息。
    fn save_json(&self, default_name: &str) -> Result<Option<PathBuf>, String>;
    /// 弹出打开对话框，让用户选择 JSON 备份文件。
    ///
    /// # 返回
    /// 用户确认时返回所选路径；取消返回 `None`；对话框错误返回错误信息。
    fn open_json(&self) -> Result<Option<PathBuf>, String>;
}

/// 复制条目写回剪贴板时可覆盖的内容
#[derive(Debug, Clone)]
pub enum ClipboardPayload {
    /// 以文本覆盖原条目内容
    Text(String),
    /// 以 PNG 字节覆盖原条目内容
    Image(Vec<u8>),
}

/// 复制内容后处理扩展点：在写入剪贴板前拦截条目。
/// 默认不改变内容；返回 `Some` 时完全覆盖写回内容，返回 `None` 保持原样。
/// 该接口没有 UI 入口，复制与粘贴都会经过这里。
pub trait ClipboardEntryTransformer: Send + Sync {
    /// 对即将写回剪贴板的条目做最后处理。
    ///
    /// # 参数
    /// - `item`: 即将复制/粘贴的历史条目
    ///
    /// # 返回
    /// `Some(payload)` 覆盖写回内容；`None` 保持原条目内容；失败返回错误信息。
    fn transform(&self, _item: &ClipboardItem) -> Result<Option<ClipboardPayload>, String> {
        Ok(None)
    }
}

/// 默认实现：原样写回，不改变任何内容
pub struct PassthroughTransformer;

impl ClipboardEntryTransformer for PassthroughTransformer {}

/// 全局快捷键注册端口：替换失败时必须由实现负责恢复旧组合
pub trait ShortcutRegistryPort: Send + Sync {
    /// 替换快捷键；失败时由实现负责恢复 fallback
    ///
    /// # 参数
    /// - `shortcut`: 待注册的新快捷键组合
    /// - `fallback`: 注册失败时要恢复的旧快捷键组合
    ///
    /// # 返回
    /// 注册成功返回 `Ok(())`，失败返回错误信息。
    fn replace(&self, shortcut: &str, fallback: &str) -> Result<(), String>;
}

/// 主窗口可见性端口：粘贴流程需要隐藏窗口，但 application 不直接持有 Tauri AppHandle
pub trait WindowVisibilityPort: Send + Sync {
    /// 隐藏主窗口。
    ///
    /// # 返回
    /// 无返回值。
    fn hide_main(&self);
}

/// 原生窗口效果端口：背景模糊 / 材质等；平台不支持时实现为空操作
pub trait WindowEffectsPort: Send + Sync {
    /// 开启或关闭背景模糊。
    ///
    /// # 参数
    /// - `enabled`: `true` 开启模糊，`false` 关闭
    ///
    /// # 返回
    /// 设置成功返回 `Ok(())`，平台不支持或失败返回错误信息。
    fn set_blur(&self, enabled: bool) -> Result<(), String>;
}

/// 系统字体枚举端口
pub trait FontPort: Send + Sync {
    /// 枚举系统已安装字体。
    ///
    /// # 返回
    /// 成功返回字体名称列表，失败返回错误信息。
    fn list_system_fonts(&self) -> Result<Vec<String>, String>;
}

/// 开机自启端口
pub trait AutoStartPort: Send + Sync {
    /// 开启开机自启。
    ///
    /// # 返回
    /// 设置成功返回 `Ok(())`，失败返回错误信息。
    fn enable(&self) -> Result<(), String>;
    /// 关闭开机自启。
    ///
    /// # 返回
    /// 设置成功返回 `Ok(())`，失败返回错误信息。
    fn disable(&self) -> Result<(), String>;
    /// 查询当前是否开机自启。
    ///
    /// # 返回
    /// 成功返回自启开关状态，失败返回错误信息。
    fn is_enabled(&self) -> Result<bool, String>;
}

/// Windows 系统集成端口：Win+V 让位、管理员提权、提权自启；非 Windows 平台空实现。
pub trait SystemPort: Send + Sync {
    /// 当前进程是否已提权为管理员
    fn is_elevated(&self) -> bool;
    /// 以管理员身份重启应用（触发 UAC）
    fn restart_as_admin(&self) -> Result<(), String>;
    /// Win+V 是否已让位
    fn is_win_v_optimized(&self) -> Result<bool, String>;
    /// 让位/恢复 Win+V，返回注册表是否实际改动
    fn set_win_v_optimized(&self, enable: bool) -> Result<bool, String>;
    /// 重启资源管理器让热键改动生效
    fn restart_explorer(&self) -> Result<(), String>;
    /// 提权自启任务是否已安装
    fn is_elevated_autostart_enabled(&self) -> bool;
    /// 开关提权自启（需要管理员令牌或经提权 helper）
    fn set_elevated_autostart(&self, enable: bool) -> Result<(), String>;
}

/// 托盘图标端口
pub trait TrayPort: Send + Sync {
    /// 显示或隐藏托盘图标。
    ///
    /// # 参数
    /// - `visible`: `true` 显示，`false` 隐藏
    ///
    /// # 返回
    /// 设置成功返回 `Ok(())`，失败返回错误信息。
    fn set_visible(&self, visible: bool) -> Result<(), String>;
}

/// 系统资源采样端口：采集一次快照并查询保留的历史曲线。
/// 实现在 infrastructure，application 只依赖此契约；采集不到的指标用 None 表示。
pub trait MetricsPort: Send + Sync {
    /// 立即采集一次系统资源快照。
    ///
    /// # 返回
    /// 当前时刻的快照；各平台不支持的字段为 None。
    fn sample(&self) -> crate::domain::metrics::MetricsSnapshot;

    /// 查询已保留的历史快照。
    ///
    /// # 参数
    /// - `limit`: 最多返回的采样点数，0 表示返回全部
    ///
    /// # 返回
    /// 含采样间隔与快照序列的历史响应。
    fn history(&self, limit: usize) -> crate::domain::metrics::MetricsHistory;
}

/// WebDAV 传输端口：只做远端字节的读写与列目录，备份格式由用例层负责。
#[async_trait::async_trait]
pub trait WebDavPort: Send + Sync {
    /// 用 PROPFIND 探测配置是否可用。
    ///
    /// # 参数
    /// - `config`: 连接配置（地址、用户名、密码）
    ///
    /// # 返回
    /// 连接成功返回 `Ok(())`，认证失败或地址不可达返回错误信息。
    async fn check_connection(&self, config: &crate::domain::sync::WebDavConfig) -> Result<(), String>;

    /// 上传字节到远端路径（覆盖同名文件）。
    ///
    /// # 参数
    /// - `config`: 连接配置
    /// - `path`: 相对根目录的远端路径
    /// - `bytes`: 待上传的内容
    ///
    /// # 返回
    /// 上传成功返回 `Ok(())`，失败返回错误信息。
    async fn upload(
        &self,
        config: &crate::domain::sync::WebDavConfig,
        path: &str,
        bytes: Vec<u8>,
    ) -> Result<(), String>;

    /// 下载远端路径的内容。
    ///
    /// # 参数
    /// - `config`: 连接配置
    /// - `path`: 相对根目录的远端路径
    ///
    /// # 返回
    /// 成功返回文件内容字节，失败返回错误信息。
    async fn download(&self, config: &crate::domain::sync::WebDavConfig, path: &str) -> Result<Vec<u8>, String>;

    /// 列出远端目录下的备份文件（只返回 .json 文件）。
    ///
    /// # 参数
    /// - `config`: 连接配置
    /// - `path`: 相对根目录的目录路径
    ///
    /// # 返回
    /// 成功返回备份文件条目列表（按名称排序），失败返回错误信息。
    async fn list_backups(
        &self,
        config: &crate::domain::sync::WebDavConfig,
        path: &str,
    ) -> Result<Vec<crate::domain::sync::RemoteBackup>, String>;
}

/// 当前平台能力描述：前端据此禁用不可用设置，而不是静默失败。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformCapabilities {
    /// 平台标识（如 windows / macos / linux）
    pub os: String,
    /// 是否能恢复焦点并注入粘贴按键
    pub paste_supported: bool,
    /// 是否能读取鼠标物理坐标
    pub cursor_position_supported: bool,
    /// 是否支持原生窗口材质（Acrylic / Mica）
    pub window_effects_supported: bool,
    /// 该平台建议的默认显示/隐藏快捷键
    pub default_shortcut: String,
    /// 快捷键展示用的修饰键名
    pub shortcut_modifier: String,
}

/// 平台能力端口：新增平台时只需实现此 trait 与 WindowControlPort。
pub trait PlatformPort: Send + Sync {
    /// 读取当前平台的能力描述。
    ///
    /// # 返回
    /// 供前端禁用不可用设置的能力集合。
    fn capabilities(&self) -> PlatformCapabilities;
}

/// 窗口与键盘输入的外部能力端口：焦点记录、光标位置、粘贴按键注入。
/// 实现在 infrastructure，application / presentation 只依赖此契约。
pub trait WindowControlPort: Send + Sync {
    /// 显示本应用窗口前记下前台窗口
    ///
    /// # 返回
    /// 无返回值。
    fn remember_foreground(&self);
    /// 窗口失焦时更新前台窗口；粘贴流程中会抑制，避免污染记录
    ///
    /// # 返回
    /// 无返回值。
    fn remember_foreground_on_blur(&self);
    /// 标记粘贴流程起止，供失焦回调辨别是否为用户主动切换应用
    ///
    /// # 参数
    /// - `value`: `true` 表示粘贴开始，`false` 表示结束
    ///
    /// # 返回
    /// 无返回值。
    fn set_paste_in_progress(&self, value: bool);
    /// 当前鼠标物理屏幕坐标
    ///
    /// # 返回
    /// 取到坐标时返回 `(x, y)`，平台不支持时返回 `None`。
    fn cursor_position(&self) -> Option<(i32, i32)>;
    /// 恢复此前窗口并发送 Ctrl+V
    ///
    /// # 返回
    /// 无返回值。
    fn restore_foreground_and_paste(&self);
    /// 当前平台是否支持按键注入
    ///
    /// # 返回
    /// 支持返回 `true`，否则返回 `false`。
    fn paste_supported(&self) -> bool;
}
