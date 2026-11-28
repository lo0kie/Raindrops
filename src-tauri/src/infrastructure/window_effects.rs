//! 原生窗口效果：Windows 应用 Acrylic/Mica，其他平台保留空实现。
//! 新增平台（macOS vibrancy / Linux compositor）时只需替换此实现。

use tauri::{AppHandle, Manager};

use crate::application::port::WindowEffectsPort;

/// 原生窗口材质实现：Windows 应用 Acrylic/Mica，其他平台空实现以保证统一编译。
pub struct TauriWindowEffects {
    /// Tauri 应用句柄，用于按 id 定位主窗口。
    app: AppHandle,
}

impl TauriWindowEffects {
    /// 持有 AppHandle 以定位主窗口并应用材质。
    ///
    /// # 参数
    /// - `app`: Tauri 应用句柄。
    ///
    /// # 返回
    /// 窗口材质适配器实例。
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl WindowEffectsPort for TauriWindowEffects {
    /// 启用/关闭主窗口原生材质。Windows 应用 Acrylic + Mica；
    /// 其他平台为空实现降级，保证统一编译；主窗口不存在时直接成功返回。
    ///
    /// # 参数
    /// - `enabled`: `true` 开启材质，`false` 移除材质。
    ///
    /// # 返回
    /// `Ok(())` 表示设置成功或平台不支持；`Err` 为 Windows 下材质应用失败信息。
    fn set_blur(&self, enabled: bool) -> Result<(), String> {
        let Some(window) = self.app.get_webview_window("main") else {
            return Ok(());
        };
        #[cfg(target_os = "windows")]
        {
            let result = if enabled {
                window.set_effects(tauri::utils::config::WindowEffectsConfig {
                    effects: vec![tauri::utils::WindowEffect::Acrylic, tauri::utils::WindowEffect::Mica],
                    ..Default::default()
                })
            } else {
                window.set_effects(None::<tauri::utils::config::WindowEffectsConfig>)
            };
            result.map_err(|e| format!("窗口材质应用失败: {e}"))
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = (window, enabled);
            Ok(())
        }
    }
}
