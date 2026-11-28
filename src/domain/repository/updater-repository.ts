import type { UpdateProgress } from '@/domain/entity/updater';

/** 官方 updater 安装端口：检查、下载、安装与重启 */
export interface UpdaterRepository {
  /**
   * 检查、下载并安装官方更新；进度通过回调推送。
   * @param onProgress - 可选进度回调，每次下载进度变化时收到快照
   * @returns 无返回
   */
  install(onProgress?: (progress: UpdateProgress) => void): Promise<void>;
}
