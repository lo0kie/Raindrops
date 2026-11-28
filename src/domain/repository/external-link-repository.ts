// 领域端口：用系统浏览器打开外部链接。
/** 外部链接打开端口，隔离浏览器调用细节 */
export interface ExternalLinkRepository {
  /**
   * 用系统浏览器打开指定链接。
   * @param url - 待打开的完整 http/https 链接
   * @returns 无返回
   */
  open(url: string): Promise<void>;
}
