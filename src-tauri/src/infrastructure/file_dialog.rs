//! Tauri 文件对话框适配：只返回路径，不负责读写内容。

use std::path::{Path, PathBuf};

use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

use crate::application::port::FileDialogPort;

/// Tauri 文件对话框适配：只把用户选择转换为路径，不负责内容读写。
pub struct SystemFileDialog {
    /// Tauri 应用句柄，用于唤起阻塞式文件对话框。
    app: AppHandle,
}

impl SystemFileDialog {
    /// 持有 AppHandle 以调用 Tauri 的阻塞式文件对话框。
    ///
    /// # 参数
    /// - `app`: Tauri 应用句柄，需在主线程上下文可用。
    ///
    /// # 返回
    /// 可复用的文件对话框适配器。
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }

    /// 把 Tauri 对话框返回的 `FilePath` 转为本地 `PathBuf`。
    ///
    /// # 参数
    /// - `path`: 对话框返回的文件路径（远端/虚拟路径无法转换）。
    ///
    /// # 返回
    /// `Ok(PathBuf)` 为本地路径；`Err` 为路径非法信息。
    fn to_path(path: tauri_plugin_dialog::FilePath) -> Result<PathBuf, String> {
        path.as_path()
            .map(Path::to_path_buf)
            .ok_or_else(|| "文件路径非法".to_owned())
    }
}

impl FileDialogPort for SystemFileDialog {
    /// 弹出「保存 JSON」对话框，限定 `.json` 扩展名并预填默认文件名。
    ///
    /// # 参数
    /// - `default_name`: 预填的默认文件名。
    ///
    /// # 返回
    /// `Ok(Some(path))` 为用户选择的目标路径；`Ok(None)` 为取消；`Err` 为路径转换失败。
    fn save_json(&self, default_name: &str) -> Result<Option<PathBuf>, String> {
        let file = self
            .app
            .dialog()
            .file()
            .add_filter("JSON", &["json"])
            .set_file_name(default_name)
            .blocking_save_file();
        file.map(Self::to_path).transpose()
    }

    /// 弹出「打开 JSON」对话框，限定 `.json` 扩展名。
    ///
    /// # 返回
    /// `Ok(Some(path))` 为用户选择的文件路径；`Ok(None)` 为取消；`Err` 为路径转换失败。
    fn open_json(&self) -> Result<Option<PathBuf>, String> {
        let file = self
            .app
            .dialog()
            .file()
            .add_filter("JSON", &["json"])
            .blocking_pick_file();
        file.map(Self::to_path).transpose()
    }
}
