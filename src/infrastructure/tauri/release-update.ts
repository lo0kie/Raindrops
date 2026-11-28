// 更新检查：GitHub 与 Gitee 发布版并行请求。
// 谁先返回可用的 Release 就采用并中止另一个；某个源先返回“没有 Release”或失败时继续等另一个。
import { getVersion } from '@tauri-apps/api/app';

import { GITEE_REPOSITORY_URL, REPOSITORY_URL } from '@/domain/entity/project';
import { isNewerVersion, type ReleaseInfo } from '@/domain/entity/release';
import type { UpdateRepository } from '@/domain/repository/update-repository';

/** GitHub latest Release 响应中实际用到的字段 */
interface GithubRelease {
  /** 版本 tag，如 v0.2.0 */
  tag_name?: string;
  /** Release 页面地址 */
  html_url?: string;
  /** Release 说明正文 */
  body?: string | null;
  /** 发布时间 */
  published_at?: string | null;
}

/** Gitee Release 列表响应中实际用到的字段 */
interface GiteeRelease {
  /** 版本 tag，如 v0.2.0 */
  tag_name?: string;
  /** Release 说明正文 */
  body?: string | null;
  /** 创建时间，用作发布时间 */
  created_at?: string | null;
  /** 是否为预发布版本，预发布不参与挑选 */
  prerelease?: boolean;
}

/** 远端发布源请求超时时间（ms），超时后取消所有未完成请求 */
const REQUEST_TIMEOUT_MS = 8000;

/**
 * 从仓库 URL 提取 owner/repo，供两个平台的 API 路径复用。
 * @param url - 仓库首页 URL
 * @returns pathname 去掉首尾斜杠后的 owner/repo 片段
 */
function repoPath(url: string): string {
  return new URL(url).pathname.replace(/^\/+|\/+$/g, '');
}

/** GitHub 最新 Release 的 API 地址 */
const GITHUB_LATEST_API = `https://api.github.com/repos/${repoPath(REPOSITORY_URL)}/releases/latest`;
/** Gitee 最近 5 条 Release 的 API 地址 */
const GITEE_RELEASES_API = `https://gitee.com/api/v5/repos/${repoPath(GITEE_REPOSITORY_URL)}/releases?per_page=5`;

/**
 * 取 GitHub 最新 Release；404 代表尚未发布，交另一个源继续判断。
 * @param signal - 用于超时 / 竞速取消的中断信号
 * @returns 解析后的发布信息；尚未发布时为 null
 */
async function fetchGithubRelease(signal: AbortSignal): Promise<ReleaseInfo | null> {
  const response = await fetch(GITHUB_LATEST_API, {
    headers: { Accept: 'application/vnd.github+json' },
    signal,
  });
  // 仓库尚未发布任何 Release：不是错误，交给另一个源继续判断
  if (response.status === 404) return null;
  if (!response.ok) throw new Error(`GitHub Releases 请求失败: ${response.status}`);

  const data = (await response.json()) as GithubRelease;
  if (!data.tag_name || !data.html_url) throw new Error('GitHub Releases 返回缺少版本或地址');
  if (new URL(data.html_url).protocol !== 'https:') throw new Error('GitHub Releases 返回的地址不是 https');

  return {
    version: data.tag_name,
    url: data.html_url,
    notes: data.body ?? '',
    publishedAt: data.published_at ?? '',
    source: 'github',
  };
}

/**
 * 取 Gitee 最近的非预发布版本；不依赖接口返回顺序，按语义版本挑选。
 * @param signal - 用于超时 / 竞速取消的中断信号
 * @returns 解析后的发布信息；没有可用版本时为 null
 */
async function fetchGiteeRelease(signal: AbortSignal): Promise<ReleaseInfo | null> {
  const response = await fetch(GITEE_RELEASES_API, {
    headers: { Accept: 'application/json' },
    signal,
  });
  // 仓库不存在或还没有 Release
  if (response.status === 404) return null;
  if (!response.ok) throw new Error(`Gitee Releases 请求失败: ${response.status}`);

  const data: unknown = await response.json();
  if (!Array.isArray(data)) return null;

  // 不依赖接口返回顺序：在最近几条里选出语义版本最大的非预发布版本
  let latest: GiteeRelease | null = null;
  for (const item of data) {
    if (!item || typeof item !== 'object') continue;
    const release = item as GiteeRelease;
    if (typeof release.tag_name !== 'string' || !release.tag_name || release.prerelease === true) continue;
    if (!latest?.tag_name || isNewerVersion(release.tag_name, latest.tag_name)) latest = release;
  }
  if (!latest?.tag_name) return null;

  return {
    version: latest.tag_name,
    url: `${GITEE_REPOSITORY_URL}/releases/tag/${encodeURIComponent(latest.tag_name)}`,
    notes: latest.body ?? '',
    publishedAt: latest.created_at ?? '',
    source: 'gitee',
  };
}

/** 单个发布源的拉取函数签名，接受中断信号并返回可选的发布信息 */
type ReleaseFetcher = (signal: AbortSignal) => Promise<ReleaseInfo | null>;

/**
 * 并行请求多个发布源：
 * - 任一源返回可用 Release：立即采用，外层 finally 会 abort 另一个请求；
 * - 某源返回 null / 报错：继续等另一个；
 * - 只有一个源明确返回 null 时结果为 null；两个源都失败才抛错。
 * @param sources - 参与竞速的发布源拉取函数列表
 * @param signal - 透传给各发布源的中断信号
 * @returns 最先返回的发布信息；都无结果时为 null，全部失败时抛出最后一个错误
 */
function firstRelease(sources: ReleaseFetcher[], signal: AbortSignal): Promise<ReleaseInfo | null> {
  return new Promise((resolve, reject) => {
    let settled = false;
    let answered = 0;
    let failed = 0;
    let lastError: unknown = null;

    /**
     * 只让首个结果生效，避免重复 resolve/reject。
     * @param action - 实际结束 Promise 的动作
     * @returns 无返回
     */
    const finish = (action: () => void) => {
      if (settled) return;
      settled = true;
      action();
    };

    for (const source of sources)
      source(signal)
        .then(release => {
          if (release) {
            finish(() => resolve(release));
            return;
          }
          answered += 1;
          if (answered + failed === sources.length) finish(() => resolve(null));
        })
        .catch(error => {
          failed += 1;
          lastError = error;
          if (answered + failed === sources.length)
            if (answered > 0) finish(() => resolve(null));
            else finish(() => reject(lastError));
        });
  });
}

/** 远端更新仓储：并行竞速两个发布源，超时后取消所有未完成的请求 */
export class RemoteUpdateRepository implements UpdateRepository {
  /**
   * 读取当前应用版本。
   * @returns 当前版本 tag，由 Tauri app 插件提供
   */
  getCurrentVersion(): Promise<string> {
    return getVersion();
  }

  /**
   * 胜出的源决定结果；finally 里 abort 掉另一个仍在进行的请求。
   * @returns 最新的发布信息；没有可用 Release 时为 null
   */
  async getLatestRelease(): Promise<ReleaseInfo | null> {
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), REQUEST_TIMEOUT_MS);
    try {
      return await firstRelease([fetchGithubRelease, fetchGiteeRelease], controller.signal);
    } finally {
      clearTimeout(timer);
      // 先返回的源胜出后，取消另一个仍在进行的请求
      controller.abort();
    }
  }
}
