//! 备份导入导出用例：流式写出与批量导入的编排。

use crate::application::service::AppState;

/// 导出全部历史到用户选择的 JSON 文件；返回 false 表示取消
///
/// # 参数
/// - `state`: 应用共享状态，提供对话框、文件写入与历史仓储
///
/// # 返回
/// `Ok(true)` 表示导出完成，`Ok(false)` 表示用户取消；IO 或写出失败返回错误信息。
pub fn export_history(state: &AppState) -> Result<bool, String> {
    let default_name = format!("raindrops-history-{}.json", crate::domain::entity::now_millis());
    let Some(path) = state.file_dialog.save_json(&default_name)? else {
        log::debug!("用户取消导出备份");
        return Ok(false);
    };
    // 流式写入，避免把所有文本与图片 base64 同时放进内存
    let mut writer = state.file_storage.create(&path)?;
    let result = crate::application::backup::write_backup(state, &mut writer);
    drop(writer);
    match result {
        Ok(exported) => {
            log::info!("已导出 {exported} 条历史到 {}", path.display());
            Ok(true)
        }
        Err(e) => {
            // 清理写了一半的备份，避免留下损坏的 JSON
            if let Err(remove_err) = state.file_storage.remove(&path) {
                log::warn!("清理未完成的备份文件失败: {remove_err}");
            }
            Err(e)
        }
    }
}

/// 从用户选择的 JSON 备份导入；返回 None 表示取消
///
/// # 参数
/// - `state`: 应用共享状态，提供对话框、文件读取与导入逻辑
///
/// # 返回
/// `Ok(None)` 表示用户取消；`Ok(Some(n))` 表示成功导入 n 条；文件过大、格式错误或写入失败返回错误信息。
pub fn import_history(state: &AppState) -> Result<Option<usize>, String> {
    let Some(path) = state.file_dialog.open_json()? else {
        log::debug!("用户取消导入备份");
        return Ok(None);
    };
    let size = state.file_storage.len(&path)?;
    log::debug!("导入备份 {}，{} 字节", path.display(), size);
    if size > crate::application::backup::MAX_BACKUP_BYTES {
        return Err(format!(
            "备份文件过大（上限 {} MB）",
            crate::application::backup::MAX_BACKUP_BYTES / 1024 / 1024
        ));
    }
    let bytes = state.file_storage.read(&path)?;
    let backup: crate::application::backup::BackupFile =
        serde_json::from_slice(&bytes).map_err(|e| format!("备份文件格式错误: {e}"))?;
    let imported = crate::application::backup::import_backup(state, backup)?;
    log::info!("已从 {} 导入 {imported} 条历史", path.display());
    Ok(Some(imported))
}
