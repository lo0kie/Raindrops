//! 系统集成适配：开机自启与托盘图标可见性。
//! 实现 application 层定义的端口，Tauri 细节不向上泄漏。

use tauri::AppHandle;
use tauri_plugin_autostart::ManagerExt;

use crate::application::port::{AutoStartPort, TrayPort};

/// 系统集成适配：开机自启与托盘图标可见性，经应用层端口对外暴露。
pub struct SystemShellIntegration {
    /// Tauri 应用句柄，用于调用自启与托盘插件。
    app: AppHandle,
}

impl SystemShellIntegration {
    /// 持有 AppHandle 以调用 Tauri 自启与托盘插件。
    ///
    /// # 参数
    /// - `app`: Tauri 应用句柄。
    ///
    /// # 返回
    /// 可复用的系统集成适配器。
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl AutoStartPort for SystemShellIntegration {
    /// 启用开机自启动。
    ///
    /// # 返回
    /// `Ok(())` 表示启用成功；`Err` 为系统设置失败信息。
    fn enable(&self) -> Result<(), String> {
        self.app.autolaunch().enable().map_err(|e| e.to_string())
    }

    /// 关闭开机自启动。
    ///
    /// # 返回
    /// `Ok(())` 表示关闭成功；`Err` 为系统设置失败信息。
    fn disable(&self) -> Result<(), String> {
        self.app.autolaunch().disable().map_err(|e| e.to_string())
    }

    /// 查询当前是否已启用开机自启动。
    ///
    /// # 返回
    /// `Ok(true/false)` 为当前状态；`Err` 为查询失败信息。
    fn is_enabled(&self) -> Result<bool, String> {
        self.app.autolaunch().is_enabled().map_err(|e| e.to_string())
    }
}

impl TrayPort for SystemShellIntegration {
    /// 显示或隐藏 id 为 `main-tray` 的托盘图标。
    ///
    /// # 参数
    /// - `visible`: `true` 显示，`false` 隐藏。
    ///
    /// # 返回
    /// `Ok(())` 表示设置成功；`Err` 为托盘未创建或操作失败信息。
    fn set_visible(&self, visible: bool) -> Result<(), String> {
        let tray = self
            .app
            .tray_by_id("main-tray")
            .ok_or_else(|| "托盘图标尚未创建".to_owned())?;
        tray.set_visible(visible).map_err(|e| e.to_string())
    }
}
