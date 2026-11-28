import { relaunch } from '@tauri-apps/plugin-process';
import { check, type Update } from '@tauri-apps/plugin-updater';

import type { UpdateProgress } from '@/domain/entity/updater';
import type { UpdaterRepository } from '@/domain/repository/updater-repository';

/** Tauri updater 仓储：缓存检查到的更新，下载安装后重启应用 */
export class TauriUpdaterRepository implements UpdaterRepository {
  /** 缓存 check 结果，避免安装阶段重复请求 */
  private pending: Update | null = null;

  /**
   * 下载并安装；把 Started/Progress 事件归一成进度回调，完成后重启。
   * @param onProgress - 可选的下载进度回调，每收到一次下载事件即上报
   * @returns 无返回
   */
  async install(onProgress?: (progress: UpdateProgress) => void): Promise<void> {
    const update = this.pending ?? (await check());
    this.pending = update;
    if (!update) throw new Error('没有可用更新');

    let total: number | undefined;
    let downloaded = 0;
    /**
     * 上报当前进度；Started 之前拿不到总大小，先只上报已下载字节数。
     * @returns 无返回
     */
    const report = () => {
      onProgress?.(total === undefined ? { downloaded } : { downloaded, total });
    };
    await update.downloadAndInstall(event => {
      if (event.event === 'Started') {
        total = event.data.contentLength;
        report();
      } else if (event.event === 'Progress') {
        downloaded += event.data.chunkLength;
        report();
      }
    });
    this.pending = null;
    await relaunch();
  }
}
