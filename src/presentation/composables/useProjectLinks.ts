// 项目仓库链接：统一经 opener 端口在系统浏览器打开，不在 WebView 内导航。
import { externalLinkUseCases } from '@/composition/bootstrap';
import { GITEE_REPOSITORY_URL, REPOSITORY_URL } from '@/domain/entity/project';
import { logDebug } from '@/presentation/logger';

/**
 * 项目仓库链接入口；打开动作交给 opener，组件不感知平台细节。
 * @returns 打开 GitHub 与 Gitee 仓库的函数集合
 */
export function useProjectLinks() {
  /**
   * 在系统浏览器打开 GitHub 仓库首页。
   * @returns 无返回值（打开动作异步派发）
   */
  function openGitHub() {
    logDebug('link:github');
    void externalLinkUseCases.open(REPOSITORY_URL);
  }

  /**
   * 在系统浏览器打开 Gitee 仓库首页。
   * @returns 无返回值（打开动作异步派发）
   */
  function openGitee() {
    logDebug('link:gitee');
    void externalLinkUseCases.open(GITEE_REPOSITORY_URL);
  }

  return { openGitHub, openGitee };
}
