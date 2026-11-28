//! 同步实体：WebDAV 连接配置、远端备份条目与同步结果。
//! 纯数据结构，序列化字段与前端保持一致（camelCase）。

use serde::{Deserialize, Serialize};

/// WebDAV 连接配置：由调用方每次传入，不在领域层持久化。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebDavConfig {
    /// WebDAV 服务根地址，如 https://dav.example.com/remote.php/dav/files/user
    pub url: String,
    /// 用户名；为空表示匿名访问
    pub username: String,
    /// 密码或应用专用密码
    pub password: String,
}

/// 远端备份文件条目，供列表展示与选择下载。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteBackup {
    /// 相对配置根目录的路径，可直接用于下载
    pub path: String,
    /// 文件名（路径最后一段）
    pub name: String,
    /// 文件大小（字节），服务器未提供时为 None
    pub size: Option<u64>,
    /// 服务器返回的最后修改时间（Unix 秒），未提供时为 None
    pub modified_at: Option<i64>,
}

/// 上传结果：上传的条目数与远端路径。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadResult {
    /// 本次上传的备份条目数
    pub exported: usize,
    /// 远端文件路径
    pub remote_path: String,
}

/// 下载并导入结果：新增条目数与远端路径。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadResult {
    /// 本次实际新增的条目数（去重后）
    pub imported: usize,
    /// 远端文件路径
    pub remote_path: String,
}
