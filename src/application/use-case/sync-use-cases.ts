import type { DownloadResult, RemoteBackup, UploadResult, WebDavConfig } from '@/domain/entity/sync';
import type { SyncRepository } from '@/domain/repository/sync-repository';

/** WebDAV 同步用例集合 */
export interface SyncUseCases {
  /**
   * 测试连接是否可用。
   * @param config - 连接配置
   * @returns 连接成功返回空 Promise，失败抛出错误
   */
  testConnection(config: WebDavConfig): Promise<void>;
  /**
   * 导出当前历史并上传。
   * @param config - 连接配置
   * @param remotePath - 远端文件路径
   * @returns 上传结果
   */
  upload(config: WebDavConfig, remotePath: string): Promise<UploadResult>;
  /**
   * 下载远端备份并导入。
   * @param config - 连接配置
   * @param remotePath - 远端文件路径
   * @returns 导入结果
   */
  download(config: WebDavConfig, remotePath: string): Promise<DownloadResult>;
  /**
   * 列出远端备份文件。
   * @param config - 连接配置
   * @param remotePath - 远端目录路径
   * @returns 备份文件条目列表
   */
  list(config: WebDavConfig, remotePath: string): Promise<RemoteBackup[]>;
}

/**
 * 组装同步用例：所有操作委托给仓储，用例层不碰网络与序列化。
 * @param repo - 同步仓储端口
 * @returns 可注入 UI 的同步用例集合
 */
export function createSyncUseCases(repo: SyncRepository): SyncUseCases {
  return {
    testConnection: config => repo.testConnection(config),
    upload: (config, remotePath) => repo.upload(config, remotePath),
    download: (config, remotePath) => repo.download(config, remotePath),
    list: (config, remotePath) => repo.list(config, remotePath),
  };
}
