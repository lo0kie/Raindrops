// WebDAV 同步实体：字段与 Rust 侧 domain/sync.rs 一一对应（camelCase）。
/** WebDAV 连接配置；含密码，调用方负责保管，不在领域层持久化 */
export interface WebDavConfig {
  /** WebDAV 服务根地址，如 https://dav.example.com/remote.php/dav/files/user */
  url: string;
  /** 用户名；为空表示匿名访问 */
  username: string;
  /** 密码或应用专用密码 */
  password: string;
}

/** 远端备份文件条目，供列表展示与选择下载 */
export interface RemoteBackup {
  /** 相对配置根目录的路径，可直接用于下载 */
  path: string;
  /** 文件名（路径最后一段） */
  name: string;
  /** 文件大小（字节），服务器未提供时为 null */
  size: number | null;
  /** 服务器返回的最后修改时间（Unix 秒），未提供时为 null */
  modifiedAt: number | null;
}

/** 上传结果 */
export interface UploadResult {
  /** 本次上传的备份条目数 */
  exported: number;
  /** 远端文件路径 */
  remotePath: string;
}

/** 下载并导入结果 */
export interface DownloadResult {
  /** 本次实际新增的条目数（去重后） */
  imported: number;
  /** 远端文件路径 */
  remotePath: string;
}
