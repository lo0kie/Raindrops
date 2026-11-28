// 应用层用例：编排标签仓储接口，不含 UI 状态，不感知 Tauri。
// 依赖通过参数注入（依赖倒置），便于测试与替换实现。
import type { Tag } from '@/domain/entity/tag';
import type { TagRepository } from '@/domain/repository/tag-repository';

/** 自定义标签用例集合 */
export interface TagUseCases {
  /** @returns 全部标签（含条目数），按名称升序 */
  list(): Promise<Tag[]>;
  /** @param name - 标签名 @param color - 可选颜色 @returns 创建或既有的标签 */
  create(name: string, color?: string | null): Promise<Tag>;
  /** @param id - 标签主键 @param name - 新名称 @returns 无返回 */
  rename(id: number, name: string): Promise<void>;
  /** @param id - 标签主键 @returns 无返回 */
  remove(id: number): Promise<void>;
  /** @param itemId - 条目主键 @param tagId - 标签主键 @returns 新建关联为 true */
  addToItem(itemId: number, tagId: number): Promise<boolean>;
  /** @param itemId - 条目主键 @param tagId - 标签主键 @returns 无返回 */
  removeFromItem(itemId: number, tagId: number): Promise<void>;
}

/**
 * 组装标签用例：全部委托给注入的仓储。
 * @param repo - 标签仓储端口
 * @returns 可注入 UI 的标签用例集合
 */
export function createTagUseCases(repo: TagRepository): TagUseCases {
  return {
    list: () => repo.list(),
    create: (name, color) => repo.create(name, color),
    rename: (id, name) => repo.rename(id, name),
    remove: id => repo.remove(id),
    addToItem: (itemId, tagId) => repo.addToItem(itemId, tagId),
    removeFromItem: (itemId, tagId) => repo.removeFromItem(itemId, tagId),
  };
}
