import { invoke } from '@tauri-apps/api/core';

import type { FontRepository } from '@/domain/repository/font-repository';

/** Tauri 字体仓储：Rust 侧扫描一次系统字体并缓存 */
export class TauriFontRepository implements FontRepository {
  /**
   * 调用 Rust 侧扫描并缓存的系统字体列表。
   * @returns 去重排序后的字体家族名数组
   */
  listSystemFonts(): Promise<string[]> {
    return invoke<string[]>('list_system_fonts');
  }
}
