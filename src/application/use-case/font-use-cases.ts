import type { FontRepository } from '@/domain/repository/font-repository';

/** 系统字体用例集合 */
export interface FontUseCases {
  /**
   * 列出系统已安装的字体家族名（已去重排序）。
   * @returns 字体家族名数组
   */
  listSystemFonts(): Promise<string[]>;
}

/**
 * 组装字体用例：把系统字体枚举委托给仓储，UI 只消费结果。
 * @param repo - 系统字体仓储端口
 * @returns 可注入 UI 的字体用例集合
 */
export function createFontUseCases(repo: FontRepository): FontUseCases {
  return {
    listSystemFonts: () => repo.listSystemFonts(),
  };
}
