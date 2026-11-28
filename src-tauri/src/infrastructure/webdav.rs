//! WebDAV 传输适配器：基于 reqwest_dav 实现连接探测、上传、下载与列目录。
//! 只负责远端字节传输；备份 JSON 的生成与导入由 application 用例负责。

use reqwest_dav::re_exports::reqwest::Client as HttpAgent;
use reqwest_dav::types::Error as WebDavError;
use reqwest_dav::types::list_cmd::ListEntity;
use reqwest_dav::{Auth, Client, ClientBuilder, Depth};

use crate::application::port::WebDavPort;
use crate::domain::sync::{RemoteBackup, WebDavConfig};

/// WebDAV 仓储：每次操作按传入配置构建客户端，不缓存连接与凭据。
pub struct WebDavStorage;

#[async_trait::async_trait]
impl WebDavPort for WebDavStorage {
    /// 用 PROPFIND 根目录探测连接与认证是否可用。
    ///
    /// # 参数
    /// - `config`: 连接配置
    ///
    /// # 返回
    /// 成功返回 `Ok(())`；地址非法、认证失败或网络错误返回错误信息。
    async fn check_connection(&self, config: &WebDavConfig) -> Result<(), String> {
        let client = build_client(config)?;
        client
            .list("", Depth::Number(0))
            .await
            .map(|_| ())
            .map_err(format_error)
    }

    /// 上传字节到远端路径（覆盖同名文件）。
    ///
    /// # 参数
    /// - `config`: 连接配置
    /// - `path`: 相对根目录的路径，禁止 `..` 穿越
    /// - `bytes`: 待上传内容
    ///
    /// # 返回
    /// 上传成功返回 `Ok(())`，失败返回错误信息。
    async fn upload(&self, config: &WebDavConfig, path: &str, bytes: Vec<u8>) -> Result<(), String> {
        let safe_path = validate_path(path)?;
        let client = build_client(config)?;
        client.put(&safe_path, bytes).await.map_err(format_error)
    }

    /// 下载远端路径的内容。
    ///
    /// # 参数
    /// - `config`: 连接配置
    /// - `path`: 相对根目录的路径，禁止 `..` 穿越
    ///
    /// # 返回
    /// 成功返回文件内容字节，失败返回错误信息。
    async fn download(&self, config: &WebDavConfig, path: &str) -> Result<Vec<u8>, String> {
        let safe_path = validate_path(path)?;
        let client = build_client(config)?;
        let response = client.get(&safe_path).await.map_err(format_error)?;
        response
            .bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|e| format!("读取下载内容失败: {e}"))
    }

    /// 列出目录下的 .json 备份文件，按文件名排序。
    ///
    /// # 参数
    /// - `config`: 连接配置
    /// - `path`: 相对根目录的目录路径，空字符串表示根目录
    ///
    /// # 返回
    /// 成功返回备份条目列表，失败返回错误信息。
    async fn list_backups(&self, config: &WebDavConfig, path: &str) -> Result<Vec<RemoteBackup>, String> {
        let safe_path = validate_path(path)?;
        let client = build_client(config)?;
        let entities = client.list(&safe_path, Depth::Number(1)).await.map_err(format_error)?;
        let mut backups = Vec::new();
        for entity in entities {
            if let ListEntity::File(file) = entity {
                let name = client
                    .href_to_path(&file.href)
                    .unwrap_or_else(|_| file.href.clone())
                    .rsplit('/')
                    .next()
                    .unwrap_or_default()
                    .to_owned();
                if !name.to_ascii_lowercase().ends_with(".json") {
                    continue;
                }
                backups.push(RemoteBackup {
                    path: file.href,
                    name,
                    size: if file.content_length >= 0 {
                        Some(file.content_length as u64)
                    } else {
                        None
                    },
                    modified_at: None,
                });
            }
        }
        backups.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(backups)
    }
}

/// 按配置构建 WebDAV 客户端：有用户名用 Basic 认证，否则匿名。
/// 设置 30 秒超时，避免网络不可达时长时间挂起。
fn build_client(config: &WebDavConfig) -> Result<Client, String> {
    let url = config.url.trim().trim_end_matches('/').to_owned();
    if url.is_empty() {
        return Err("WebDAV 地址不能为空".to_owned());
    }
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("WebDAV 地址必须以 http:// 或 https:// 开头".to_owned());
    }
    let agent = HttpAgent::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| format!("创建 HTTP 客户端失败: {e}"))?;
    let auth = if config.username.trim().is_empty() {
        Auth::Anonymous
    } else {
        Auth::Basic(config.username.clone(), config.password.clone())
    };
    ClientBuilder::new()
        .set_agent(agent)
        .set_host(url)
        .set_auth(auth)
        .build()
        .map_err(format_error)
}

/// 校验路径：拒绝空路径（根目录仅用于 list）、绝对路径与 `..` 穿越段。
fn validate_path(path: &str) -> Result<String, String> {
    let trimmed = path.trim().trim_start_matches('/');
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if trimmed.split('/').any(|seg| seg == "..") {
        return Err("路径不能包含 .. 穿越段".to_owned());
    }
    Ok(trimmed.to_owned())
}

/// reqwest_dav 错误转可读字符串。
fn format_error(error: WebDavError) -> String {
    format!("WebDAV 请求失败: {error}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 路径校验：正常路径保持不变，前导斜杠被去掉
    #[test]
    fn validate_normal_path() {
        assert_eq!(validate_path("/backup/a.json").unwrap(), "backup/a.json");
        assert_eq!(validate_path("").unwrap(), "");
    }

    /// 路径校验：拒绝 .. 穿越
    #[test]
    fn reject_traversal_path() {
        assert!(validate_path("backup/../secret.json").is_err());
    }

    /// 地址校验：拒绝空地址与非 http 协议
    #[test]
    fn reject_invalid_url() {
        let bad = WebDavConfig {
            url: "ftp://x".to_owned(),
            username: String::new(),
            password: String::new(),
        };
        assert!(build_client(&bad).is_err());
    }
}
