// 领域端口：系统字体枚举
/** 系统字体查询端口 */
export interface FontRepository {
  /**
   * 返回系统已安装的字体家族名，已去重排序。
   * @returns 字体家族名数组
   */
  listSystemFonts(): Promise<string[]>;
}
