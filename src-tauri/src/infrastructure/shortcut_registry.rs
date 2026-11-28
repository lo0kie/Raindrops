//! 全局快捷键注册：解析、替换与失败回滚都封装在基础设施层。

use tauri::AppHandle;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutEvent};

use crate::application::port::ShortcutRegistryPort;

/// 全局快捷键回调签名：接收应用句柄、触发的组合键与事件类型。
/// 使用函数指针而非闭包，便于作为 Tauri 事件处理器注册。
type ShortcutHandler = fn(&AppHandle, &Shortcut, ShortcutEvent);

/// 全局快捷键注册器：封装解析、替换与失败回滚，避免设置页与实际热键不一致。
pub struct TauriShortcutRegistry {
    /// Tauri 应用句柄，用于访问全局快捷键管理器。
    app: AppHandle,
    /// 热键触发时调用的回调，由上层注入。
    handler: ShortcutHandler,
}

impl TauriShortcutRegistry {
    /// 注入 AppHandle 与按键回调；回调必须注册到主线程才能收到热键事件。
    ///
    /// # 参数
    /// - `app`: Tauri 应用句柄。
    /// - `handler`: 快捷键触发时的回调函数。
    ///
    /// # 返回
    /// 可替换热键的注册器实例。
    pub fn new(app: AppHandle, handler: ShortcutHandler) -> Self {
        Self { app, handler }
    }

    /// 解析并注册单个快捷键组合，不清除已有注册。
    ///
    /// # 参数
    /// - `shortcut`: 形如 `Ctrl+Shift+V` 的快捷键字符串。
    ///
    /// # 返回
    /// `Ok(())` 表示注册成功；`Err` 为格式非法、组合被占用或注册失败信息。
    fn register(&self, shortcut: &str) -> Result<(), String> {
        let parsed: Shortcut = shortcut.parse().map_err(|e| format!("快捷键无效或已被占用: {e}"))?;
        self.app
            .global_shortcut()
            .on_shortcut(parsed, self.handler)
            .map_err(|e| format!("注册快捷键失败: {e}"))
    }
}

impl ShortcutRegistryPort for TauriShortcutRegistry {
    /// 注销所有旧热键并注册新组合；新组合注册失败时自动回退到备用组合。
    ///
    /// # 参数
    /// - `shortcut`: 新快捷键字符串。
    /// - `fallback`: 注册失败时恢复的旧/默认组合。
    ///
    /// # 返回
    /// `Ok(())` 表示新组合已生效；`Err` 为注册失败信息（此时已尝试回退）。
    fn replace(&self, shortcut: &str, fallback: &str) -> Result<(), String> {
        let parsed: Shortcut = shortcut.parse().map_err(|e| format!("快捷键无效或已被占用: {e}"))?;
        let manager = self.app.global_shortcut();
        manager.unregister_all().map_err(|e| format!("注销旧快捷键失败: {e}"))?;

        if let Err(e) = manager.on_shortcut(parsed, self.handler) {
            // 新组合注册失败时恢复旧组合，避免设置页和真实行为不一致
            if let Err(rollback_err) = self.register(fallback) {
                log::error!("快捷键恢复旧组合失败: {rollback_err}");
            }
            return Err(format!("注册快捷键失败: {e}"));
        }
        Ok(())
    }
}
