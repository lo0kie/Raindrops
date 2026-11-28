import { isNewerVersion, type UpdateCheckResult } from '@/domain/entity/release';
import type { UpdateRepository } from '@/domain/repository/update-repository';

/** 版本检查用例集合 */
export interface UpdateUseCases {
  /**
   * 读取当前应用版本。
   * @returns 当前版本 tag，如 v0.2.0
   */
  getCurrentVersion(): Promise<string>;
  /**
   * 检查更新：按版本号判定是否有新发布；尚未发布过 Release 时返回 unpublished。
   * @returns available / current / unpublished 三种检查结果之一
   */
  check(): Promise<UpdateCheckResult>;
}

/**
 * 组装更新检查用例：并发取当前版本与最新发布，再做版本比较得出结论。
 * @param repo - 更新检查数据源端口
 * @returns 可注入 UI 的版本检查用例集合
 */
export function createUpdateUseCases(repo: UpdateRepository): UpdateUseCases {
  return {
    getCurrentVersion: () => repo.getCurrentVersion(),
    async check() {
      const [currentVersion, latest] = await Promise.all([repo.getCurrentVersion(), repo.getLatestRelease()]);
      if (!latest) return { status: 'unpublished', currentVersion };
      return isNewerVersion(latest.version, currentVersion)
        ? { status: 'available', currentVersion, latest }
        : { status: 'current', currentVersion, latest };
    },
  };
}
