// Infrastructure：用系统默认应用打开外部链接。
import { openUrl } from '@tauri-apps/plugin-opener';

import type { ExternalLinkRepository } from '@/domain/repository/external-link-repository';

/**
 * 只允许 http(s)：兜底的 window.open 也不能绕过插件的作用域限制。
 * @param url - 待校验的链接字符串
 * @returns 可解析且协议为 http/https 时返回 true，否则 false
 */
function isHttpUrl(url: string): boolean {
  try {
    const protocol = new URL(url).protocol;
    return protocol === 'http:' || protocol === 'https:';
  } catch {
    return false;
  }
}

/**
 * 用系统浏览器打开外部链接；非 Tauri 环境下退回浏览器新标签页。
 * @param url - 待打开的 http/https 链接，其他协议会被拒绝
 * @returns 无返回
 */
export async function openExternalUrl(url: string): Promise<void> {
  if (!isHttpUrl(url)) throw new Error('只允许打开 http(s) 链接');

  try {
    await openUrl(url);
  } catch (error) {
    // 插件不可用（例如纯浏览器预览）时退回新标签页；scheme 已在上面校验
    console.warn('[raindrops] opener 插件不可用，改用浏览器标签页', error);
    window.open(url, '_blank', 'noopener');
  }
}

/** Tauri 外部链接仓储：实现 domain ExternalLinkRepository */
export class TauriExternalLinkRepository implements ExternalLinkRepository {
  /**
   * 委托 openExternalUrl 打开链接。
   * @param url - 待打开的 http/https 链接
   * @returns 无返回
   */
  open(url: string): Promise<void> {
    return openExternalUrl(url);
  }
}
