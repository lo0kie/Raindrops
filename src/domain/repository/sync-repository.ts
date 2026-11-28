import type { DownloadResult, RemoteBackup, UploadResult, WebDavConfig } from '@/domain/entity/sync';

// 领域端口：WebDAV 远端备份的连接测试与上传下载
/** WebDAV 同步仓储端口 */
export interface SyncRepository {
  /**
   * 测试连接是否可用。
   * @param config - 连接配置
   * @returns 连接成功返回空 Promise，失败抛出错误
   */
  testConnection(config: WebDavConfig): Promise<void>;
  /**
   * 导出当前历史并上传到远端。
   * @param config - 连接配置
   * @param remotePath - 远端文件路径
   * @returns 上传结果（导出条目数与路径）
   */
  upload(config: WebDavConfig, remotePath: string): Promise<UploadResult>;
  /**
   * 从远端下载备份并导入历史。
   * @param config - 连接配置
   * @param remotePath - 远端文件路径
   * @returns 导入结果（新增条目数与路径）
   */
  download(config: WebDavConfig, remotePath: string): Promise<DownloadResult>;
  /**
   * 列出远端目录下的备份文件。
   * @param config - 连接配置
   * @param remotePath - 远端目录路径，空字符串表示根目录
   * @returns 备份文件条目列表
   */
  list(config: WebDavConfig, remotePath: string): Promise<RemoteBackup[]>;
}
