// Infrastructure 层：标签仓储的 Tauri IPC 实现。
// 把 Rust 返回的 snake_case 字段适配为领域模型的 camelCase。
import { invoke } from '@tauri-apps/api/core';

import type { Tag } from '@/domain/entity/tag';
import type { TagRepository } from '@/domain/repository/tag-repository';

/** Rust 侧返回的原始标签（snake_case） */
interface RawTag {
  id: number;
  name: string;
  color: string | null;
  item_count: number;
}

/**
 * snake_case → camelCase 适配，隔离后端字段名。
 * @param row - Rust 侧标签行
 * @returns 领域标签实体
 */
function toDomain(row: RawTag): Tag {
  return {
    id: row.id,
    name: row.name,
    color: row.color,
    itemCount: row.item_count,
  };
}

/** Tauri 标签仓储：实现 domain TagRepository */
export class TauriTagRepository implements TagRepository {
  /** @returns 全部标签，按名称升序 */
  async list(): Promise<Tag[]> {
    const rows = await invoke<RawTag[]>('list_tags');
    return rows.map(toDomain);
  }

  /**
   * 新建标签；同名返回既有标签。
   * @param name - 标签名
   * @param color - 可选颜色
   * @returns 创建或既有的标签
   */
  async create(name: string, color?: string | null): Promise<Tag> {
    const row = await invoke<RawTag>('create_tag', { name, color: color ?? null });
    return toDomain(row);
  }

  /**
   * 重命名标签。
   * @param id - 标签主键
   * @param name - 新名称
   * @returns 无返回
   */
  rename(id: number, name: string): Promise<void> {
    return invoke('rename_tag', { id, name });
  }

  /**
   * 删除标签及其关联。
   * @param id - 标签主键
   * @returns 无返回
   */
  remove(id: number): Promise<void> {
    return invoke('delete_tag', { id });
  }

  /**
   * 给条目挂标签。
   * @param itemId - 条目主键
   * @param tagId - 标签主键
   * @returns 新建关联返回 true，已存在返回 false
   */
  addToItem(itemId: number, tagId: number): Promise<boolean> {
    return invoke<boolean>('add_item_tag', { itemId, tagId });
  }

  /**
   * 移除条目的标签。
   * @param itemId - 条目主键
   * @param tagId - 标签主键
   * @returns 无返回
   */
  removeFromItem(itemId: number, tagId: number): Promise<void> {
    return invoke('remove_item_tag', { itemId, tagId });
  }
}
