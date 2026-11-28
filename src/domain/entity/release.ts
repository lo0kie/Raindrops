// 领域实体：发布版信息与版本比较。纯 TS，不依赖 Tauri / Vue。

/** 发布版来源：GitHub / Gitee 两个镜像仓库 */
export type ReleaseSource = 'github' | 'gitee';

/** 一个发布版本的元信息 */
export interface ReleaseInfo {
  /** 原始 tag，例如 v0.2.0 */
  version: string;
  /** Release 页面地址 */
  url: string;
  /** Release 说明 */
  notes: string;
  /** 发布时间，ISO 8601 字符串 */
  publishedAt: string;
  /** 该信息来自哪个仓库 */
  source: ReleaseSource;
}

/**
 * 更新检查结果：
 * - available：存在比当前版本更新的 Release，携带最新版本信息。
 * - current：已是最新版本，latest 为用于比对的最新 Release。
 * - unpublished：仓库尚无 Release，只有当前版本信息。
 */
export type UpdateCheckResult =
  | { status: 'available'; currentVersion: string; latest: ReleaseInfo }
  | { status: 'current'; currentVersion: string; latest: ReleaseInfo }
  | { status: 'unpublished'; currentVersion: string };

/**
 * 把版本 tag 拆为纯数字数组；v 前缀与 -beta 等后缀不参与主版本排序。
 * @param version - 待解析的版本 tag，如 v0.2.0
 * @returns 由各段数字组成的数组，非数字段按 0 处理
 */
function versionParts(version: string): number[] {
  const core = version.trim().replace(/^v/i, '').split('-')[0] ?? '';
  return core.split('.').map(part => {
    const value = Number.parseInt(part, 10);
    return Number.isFinite(value) ? value : 0;
  });
}

/**
 * 比较版本 tag 大小，逐段比较数字，段的个数不同时缺失段按 0 处理。
 * @param latest - 待判定的新版本 tag
 * @param current - 当前版本 tag
 * @returns latest 高于 current 时返回 true，相同或更低时返回 false
 */
export function isNewerVersion(latest: string, current: string): boolean {
  const next = versionParts(latest);
  const prev = versionParts(current);
  const length = Math.max(next.length, prev.length);
  for (let i = 0; i < length; i += 1) {
    const a = next[i] ?? 0;
    const b = prev[i] ?? 0;
    if (a !== b) return a > b;
  }
  return false;
}
