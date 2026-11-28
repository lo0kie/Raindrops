//! 主窗口显示/隐藏适配：application 通过端口发起，不直接持有 AppHandle。

use tauri::{AppHandle, Manager};

use crate::application::port::WindowVisibilityPort;

/// 主窗口隐藏适配：application 通过端口发起，不直接持有 AppHandle。
pub struct TauriWindowVisibility {
    /// Tauri 应用句柄，用于按 id 查找主窗口。
    app: AppHandle,
}

impl TauriWindowVisibility {
    /// 持有 AppHandle 以按 id 找到并隐藏主窗口。
    ///
    /// # 参数
    /// - `app`: Tauri 应用句柄。
    ///
    /// # 返回
    /// 主窗口可见性适配器实例。
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl WindowVisibilityPort for TauriWindowVisibility {
    /// 隐藏 id 为 `main` 的 WebView 窗口；窗口不存在时静默跳过，隐藏失败只记日志。
    ///
    /// # 返回
    /// 无返回值；向应用层提供不可失败的隐藏操作。
    fn hide_main(&self) {
        if let Some(window) = self.app.get_webview_window("main")
            && let Err(e) = window.hide()
        {
            log::warn!("隐藏主窗口失败: {e}");
        }
    }
}
