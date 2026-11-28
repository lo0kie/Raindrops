// 更新安装进度：total 未知时由 UI 显示不确定进度
/** 更新包下载进度，total 缺省时 UI 显示不确定进度 */
export interface UpdateProgress {
  /** 已下载字节数 */
  downloaded: number;
  /** 下载总字节数；未知时省略 */
  total?: number;
}
