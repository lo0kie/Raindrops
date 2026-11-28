import type { ReleaseInfo } from '@/domain/entity/release';

/** 更新检查数据源：当前版本 + 最新 Release */
export interface UpdateRepository {
  /**
   * 读取当前应用版本号。
   * @returns 当前版本 tag，如 v0.2.0
   */
  getCurrentVersion(): Promise<string>;
  /**
   * 还没有发布过 Release 时返回 null。
   * @returns 最新发布版信息；尚无 Release 时为 null
   */
  getLatestRelease(): Promise<ReleaseInfo | null>;
}
