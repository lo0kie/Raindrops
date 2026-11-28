import type { UpdateProgress } from '@/domain/entity/updater';
import type { UpdaterRepository } from '@/domain/repository/updater-repository';

/** 更新安装用例集合 */
export interface UpdaterUseCases {
  /**
   * 下载并安装更新；进度通过回调推送给调用方。
   * @param onProgress - 可选的下载进度回调
   * @returns 无返回
   */
  install(onProgress?: (progress: UpdateProgress) => void): Promise<void>;
}

/**
 * 组装更新安装用例：把安装与进度回调透传给官方 updater 仓储。
 * @param repo - 官方更新安装仓储端口
 * @returns 可注入 UI 的更新安装用例集合
 */
export function createUpdaterUseCases(repo: UpdaterRepository): UpdaterUseCases {
  return {
    install: progress => repo.install(progress),
  };
}
