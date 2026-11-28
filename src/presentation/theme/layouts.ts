// 排版预设注册表：数据与校验在 shared/layouts.json（domain/settings-contract），
// 这里只做基于 id 的查询，供 store 应用预设与后续切换 UI 使用。
import { DEFAULT_LAYOUT_CONTRACT, LAYOUT_CONTRACTS, type LayoutContract } from '@/domain/entity/settings-contract';

/** 一套排版预设（与契约一致） */
export type LayoutDefinition = LayoutContract;

/** 内置排版预设列表 */
export const LAYOUTS: readonly LayoutDefinition[] = LAYOUT_CONTRACTS;

/** 默认排版预设 */
export const DEFAULT_LAYOUT = DEFAULT_LAYOUT_CONTRACT;

/**
 * 按 id 查排版预设，未知 id 回退默认。
 * @param id - 设置里保存的排版 id
 * @returns 对应的排版预设
 */
export function getLayout(id: string): LayoutDefinition {
  return LAYOUTS.find(layout => layout.id === id) ?? DEFAULT_LAYOUT;
}
