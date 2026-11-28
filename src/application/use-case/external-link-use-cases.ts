// 应用层用例：打开外部链接，只依赖 domain 端口。
import type { ExternalLinkRepository } from '@/domain/repository/external-link-repository';

/** 外链打开用例集合 */
export interface ExternalLinkUseCases {
  /**
   * 用系统浏览器打开指定链接。
   * @param url - 待打开的完整 http/https 链接
   * @returns 无返回
   */
  open(url: string): Promise<void>;
}

/**
 * 组装外链用例：打开请求交给仓储，保持 UI 不感知具体打开方式。
 * @param repo - 外链打开仓储端口
 * @returns 可注入 UI 的外链用例集合
 */
export function createExternalLinkUseCases(repo: ExternalLinkRepository): ExternalLinkUseCases {
  return { open: url => repo.open(url) };
}
