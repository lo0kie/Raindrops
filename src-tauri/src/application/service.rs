//! 应用服务：持有依赖状态与跨用例共享逻辑。
//! 编排 domain 仓储与 infrastructure IO，不实现领域规则。

use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use crate::application::capture::ClipboardCapture;
use crate::application::port::{
    AutoStartPort, ClipboardEntryTransformer, ClipboardPort, FileDialogPort, FileStoragePort, FontPort, ImageCodecPort,
    MetricsPort, PlatformPort, ShortcutRegistryPort, SystemPort, TrayPort, WebDavPort, WindowControlPort,
    WindowEffectsPort, WindowVisibilityPort,
};
use crate::domain::repository::ClipboardRepository;
use crate::domain::repository::SettingsRepository;

/// AppState 的依赖集合：新增端口时只加字段，避免构造函数参数继续膨胀。
pub struct AppStateDeps {
    /// 历史记录仓储
    pub repository: Arc<dyn ClipboardRepository>,
    /// 设置持久化仓储
    pub settings: Arc<dyn SettingsRepository>,
    /// 系统剪贴板读写端口
    pub clipboard: Arc<dyn ClipboardPort>,
    /// 复制内容写回前的覆盖接口
    pub transformer: Arc<dyn ClipboardEntryTransformer>,
    /// 图片编解码端口
    pub image_codec: Arc<dyn ImageCodecPort>,
    /// 文件读写端口
    pub file_storage: Arc<dyn FileStoragePort>,
    /// 窗口焦点与输入模拟端口
    pub window_control: Arc<dyn WindowControlPort>,
    /// 原生窗口效果端口
    pub window_effects: Arc<dyn WindowEffectsPort>,
    /// 平台能力端口
    pub platform: Arc<dyn PlatformPort>,
    /// 文件对话框端口
    pub file_dialog: Arc<dyn FileDialogPort>,
    /// 全局快捷键注册端口
    pub shortcut_registry: Arc<dyn ShortcutRegistryPort>,
    /// 主窗口可见性端口
    pub window_visibility: Arc<dyn WindowVisibilityPort>,
    /// 系统字体枚举端口
    pub fonts: Arc<dyn FontPort>,
    /// 开机自启端口
    pub auto_start: Arc<dyn AutoStartPort>,
    /// 托盘图标端口
    pub tray: Arc<dyn TrayPort>,
    /// 系统资源采样端口
    pub metrics: Arc<dyn MetricsPort>,
    /// WebDAV 远端传输端口
    pub webdav: Arc<dyn WebDavPort>,
    /// Windows 系统集成端口
    pub system: Arc<dyn SystemPort>,
}

/// 应用运行时状态：仓储 + 剪贴板/文件端口 + 自身写入抑制标记
#[derive(Clone)]
pub struct AppState {
    /// 历史记录仓储
    pub repository: Arc<dyn ClipboardRepository>,
    /// 设置持久化仓储
    pub settings: Arc<dyn SettingsRepository>,
    /// 系统剪贴板读写端口
    pub clipboard: Arc<dyn ClipboardPort>,
    /// 图片编解码端口
    pub image_codec: Arc<dyn ImageCodecPort>,
    /// 文件读写端口
    pub file_storage: Arc<dyn FileStoragePort>,
    /// 窗口焦点与输入模拟端口
    pub window_control: Arc<dyn WindowControlPort>,
    /// 原生窗口效果（模糊/材质）
    pub window_effects: Arc<dyn WindowEffectsPort>,
    /// 平台能力与适配入口
    pub platform: Arc<dyn PlatformPort>,
    /// 文件对话框端口
    pub file_dialog: Arc<dyn FileDialogPort>,
    /// 全局快捷键注册端口
    pub shortcut_registry: Arc<dyn ShortcutRegistryPort>,
    /// 主窗口可见性端口
    pub window_visibility: Arc<dyn WindowVisibilityPort>,
    /// 系统字体枚举端口
    pub fonts: Arc<dyn FontPort>,
    /// 开机自启与托盘控制端口
    pub auto_start: Arc<dyn AutoStartPort>,
    /// 托盘图标端口
    pub tray: Arc<dyn TrayPort>,
    /// 系统资源采样端口
    pub metrics: Arc<dyn MetricsPort>,
    /// WebDAV 远端传输端口
    pub webdav: Arc<dyn WebDavPort>,
    /// Windows 系统集成端口
    pub system: Arc<dyn SystemPort>,
    /// 剪贴板捕获与自身写入抑制
    pub capture: ClipboardCapture,
    /// 历史条目上限（运行时可被设置修改）
    max_items: Arc<AtomicI64>,
    /// 窗口是否已固定：固定时置顶且失焦不隐藏
    pub window_pinned: Arc<AtomicBool>,
    /// 当前显示/隐藏快捷键；运行时可改，故用 Mutex
    toggle_shortcut: Arc<Mutex<String>>,
    /// 高频开关缓存，避免托盘热路径每次读设置表：是否按鼠标位置显示窗口
    pub show_at_cursor_flag: Arc<AtomicBool>,
    /// 开机自启状态的热路径缓存
    pub auto_start_flag: Arc<AtomicBool>,
}

impl AppState {
    /// 组装运行时状态：以平台默认快捷键初始化，并让捕获器共享历史条数上限
    ///
    /// # 参数
    /// - `deps`: 由 infrastructure 注入的全部外部能力端口集合
    ///
    /// # 返回
    /// 初始化完成的共享应用状态；历史上限默认 10000，窗口未固定，开关缓存均为 false。
    pub fn new(deps: AppStateDeps) -> Self {
        let default_shortcut = deps.platform.capabilities().default_shortcut;
        let max_items = Arc::new(AtomicI64::new(10_000));
        let capture = ClipboardCapture::new(
            deps.repository.clone(),
            deps.clipboard.clone(),
            deps.transformer.clone(),
            deps.image_codec.clone(),
            max_items.clone(),
        );
        Self {
            repository: deps.repository,
            settings: deps.settings,
            clipboard: deps.clipboard,
            image_codec: deps.image_codec,
            file_storage: deps.file_storage,
            window_control: deps.window_control,
            window_effects: deps.window_effects,
            platform: deps.platform,
            file_dialog: deps.file_dialog,
            shortcut_registry: deps.shortcut_registry,
            window_visibility: deps.window_visibility,
            fonts: deps.fonts,
            auto_start: deps.auto_start,
            tray: deps.tray,
            metrics: deps.metrics,
            webdav: deps.webdav,
            system: deps.system,
            capture,
            max_items,
            window_pinned: Arc::new(AtomicBool::new(false)),
            toggle_shortcut: Arc::new(Mutex::new(default_shortcut)),
            show_at_cursor_flag: Arc::new(AtomicBool::new(false)),
            auto_start_flag: Arc::new(AtomicBool::new(false)),
        }
    }

    /// 当前历史保留上限；返回运行时生效的条目数上限。
    pub fn max_items(&self) -> i64 {
        self.max_items.load(Ordering::Relaxed)
    }

    /// 更新历史保留上限；`value` 为新的条目数上限，无返回值。
    pub fn set_max_items(&self, value: i64) {
        self.max_items.store(value, Ordering::Relaxed);
    }

    /// 窗口是否固定（固定时置顶且失焦不隐藏）；返回当前固定状态。
    pub fn is_window_pinned(&self) -> bool {
        self.window_pinned.load(Ordering::SeqCst)
    }

    /// 设置窗口固定状态；`pinned` 为 `true` 表示固定，无返回值。
    pub fn set_window_pinned(&self, pinned: bool) {
        self.window_pinned.store(pinned, Ordering::SeqCst);
    }

    /// 当前显示/隐藏快捷键；返回快捷键字符串。
    pub fn toggle_shortcut(&self) -> String {
        self.toggle_shortcut
            .lock()
            .unwrap_or_else(|poisoned| {
                log::warn!("快捷键锁已中毒，继续使用内部数据");
                poisoned.into_inner()
            })
            .clone()
    }

    /// 更新显示/隐藏快捷键缓存；`shortcut` 为新的快捷键组合，无返回值。
    pub fn set_toggle_shortcut(&self, shortcut: &str) {
        let mut value = self.toggle_shortcut.lock().unwrap_or_else(|poisoned| {
            log::warn!("快捷键锁已中毒，继续使用内部数据");
            poisoned.into_inner()
        });
        *value = shortcut.to_owned();
    }

    /// 是否按鼠标位置显示窗口（读内存缓存，设置变更时同步更新）；返回当前开关。
    pub fn show_at_cursor(&self) -> bool {
        self.show_at_cursor_flag.load(Ordering::SeqCst)
    }

    /// 设置是否按鼠标位置显示窗口（同步更新热路径缓存）；`enabled` 为开关，无返回值。
    pub fn set_show_at_cursor(&self, enabled: bool) {
        self.show_at_cursor_flag.store(enabled, Ordering::SeqCst);
    }

    /// 开机自启状态缓存；返回当前自启开关。
    pub fn auto_start_enabled(&self) -> bool {
        self.auto_start_flag.load(Ordering::SeqCst)
    }

    /// 设置开机自启状态缓存；`enabled` 为开关，无返回值。
    pub fn set_auto_start_enabled(&self, enabled: bool) {
        self.auto_start_flag.store(enabled, Ordering::SeqCst);
    }
}
