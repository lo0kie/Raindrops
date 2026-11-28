//! 同步用例：编排 WebDAV 传输与既有备份序列化/导入逻辑。
//! 备份格式与去重规则仍在 application/backup.rs，本模块只负责把字节流接到远端。

use crate::application::backup::{BackupFile, import_backup, write_backup};
use crate::application::service::AppState;
use crate::domain::sync::{DownloadResult, RemoteBackup, UploadResult, WebDavConfig};

/// 测试 WebDAV 连接是否可用。
///
/// # 参数
/// - `state`: 应用共享状态，提供 WebDAV 端口
/// - `config`: 连接配置
///
/// # 返回
/// 成功返回 `Ok(())`，认证失败或网络错误返回错误信息。
pub async fn test_connection(state: &AppState, config: &WebDavConfig) -> Result<(), String> {
    state.webdav.check_connection(config).await
}

/// 导出当前历史为备份 JSON 并上传到远端。
/// 备份先写入内存再上传——reqwest 的 body 是异步的，无法直接套用同步 Write 接口。
///
/// # 参数
/// - `state`: 应用共享状态，提供 WebDAV 端口与历史仓储
/// - `config`: 连接配置
/// - `remote_path`: 远端文件路径
///
/// # 返回
/// 成功返回导出条目数与远端路径，失败返回错误信息。
pub async fn upload_backup(state: &AppState, config: &WebDavConfig, remote_path: &str) -> Result<UploadResult, String> {
    let mut buffer = Vec::new();
    let exported = write_backup(state, &mut buffer)?;
    state.webdav.upload(config, remote_path, buffer).await?;
    Ok(UploadResult {
        exported,
        remote_path: remote_path.to_owned(),
    })
}

/// 从远端下载备份 JSON 并导入历史。
/// 下载内容先做大小与格式校验，再交给既有导入用例去重并批量写入。
///
/// # 参数
/// - `state`: 应用共享状态，提供 WebDAV 端口与历史仓储
/// - `config`: 连接配置
/// - `remote_path`: 远端文件路径
///
/// # 返回
/// 成功返回新增条目数与远端路径，失败返回错误信息。
pub async fn download_backup(
    state: &AppState,
    config: &WebDavConfig,
    remote_path: &str,
) -> Result<DownloadResult, String> {
    let bytes = state.webdav.download(config, remote_path).await?;
    if bytes.len() as u64 > crate::application::backup::MAX_BACKUP_BYTES {
        return Err("远端备份文件过大".to_owned());
    }
    let backup: BackupFile = serde_json::from_slice(&bytes).map_err(|e| format!("备份格式错误: {e}"))?;
    let imported = import_backup(state, backup)?;
    Ok(DownloadResult {
        imported,
        remote_path: remote_path.to_owned(),
    })
}

/// 列出远端目录下的备份文件。
///
/// # 参数
/// - `state`: 应用共享状态，提供 WebDAV 端口
/// - `config`: 连接配置
/// - `remote_path`: 远端目录路径，空字符串表示根目录
///
/// # 返回
/// 成功返回备份条目列表，失败返回错误信息。
pub async fn list_backups(
    state: &AppState,
    config: &WebDavConfig,
    remote_path: &str,
) -> Result<Vec<RemoteBackup>, String> {
    state.webdav.list_backups(config, remote_path).await
}
