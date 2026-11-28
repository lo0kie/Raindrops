import { invoke } from '@tauri-apps/api/core';

import type { DownloadResult, RemoteBackup, UploadResult, WebDavConfig } from '@/domain/entity/sync';
import type { SyncRepository } from '@/domain/repository/sync-repository';

/** Tauri WebDAV 同步仓储：远端传输与备份序列化由 Rust 侧完成 */
export class TauriSyncRepository implements SyncRepository {
  /**
   * 调用 Rust 命令测试连接。
   * @param config - 连接配置
   * @returns 连接成功返回空 Promise，失败抛出错误
   */
  testConnection(config: WebDavConfig): Promise<void> {
    return invoke<void>('webdav_test_connection', { config });
  }

  /**
   * 调用 Rust 命令导出并上传备份。
   * @param config - 连接配置
   * @param remotePath - 远端文件路径
   * @returns 上传结果
   */
  upload(config: WebDavConfig, remotePath: string): Promise<UploadResult> {
    return invoke<UploadResult>('webdav_upload', { config, remotePath });
  }

  /**
   * 调用 Rust 命令下载并导入备份。
   * @param config - 连接配置
   * @param remotePath - 远端文件路径
   * @returns 导入结果
   */
  download(config: WebDavConfig, remotePath: string): Promise<DownloadResult> {
    return invoke<DownloadResult>('webdav_download', { config, remotePath });
  }

  /**
   * 调用 Rust 命令列出远端备份。
   * @param config - 连接配置
   * @param remotePath - 远端目录路径
   * @returns 备份文件条目列表
   */
  list(config: WebDavConfig, remotePath: string): Promise<RemoteBackup[]> {
    return invoke<RemoteBackup[]>('webdav_list', { config, remotePath });
  }
}
