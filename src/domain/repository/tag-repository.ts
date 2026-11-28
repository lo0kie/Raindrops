// 领域仓储接口（port）：只定义契约，实现在 infrastructure 层。
import type { Tag } from '../entity/tag';

/** 自定义标签仓储契约：标签管理与条目打标 */
export interface TagRepository {
  /**
   * 列出全部标签，按名称升序，带各自条目数。
   * @returns 标签数组
   */
  list(): Promise<Tag[]>;
  /**
   * 新建标签；同名返回既有标签。
   * @param name - 标签名
   * @param color - 可选颜色（`#rrggbb`）
   * @returns 创建或既有的标签
   */
  create(name: string, color?: string | null): Promise<Tag>;
  /**
   * 重命名标签。
   * @param id - 标签主键
   * @param name - 新名称
   * @returns 无返回
   */
  rename(id: number, name: string): Promise<void>;
  /**
   * 删除标签及其全部关联。
   * @param id - 标签主键
   * @returns 无返回
   */
  remove(id: number): Promise<void>;
  /**
   * 给条目挂标签。
   * @param itemId - 条目主键
   * @param tagId - 标签主键
   * @returns 新建关联返回 true，已存在返回 false
   */
  addToItem(itemId: number, tagId: number): Promise<boolean>;
  /**
   * 移除条目的标签。
   * @param itemId - 条目主键
   * @param tagId - 标签主键
   * @returns 无返回
   */
  removeFromItem(itemId: number, tagId: number): Promise<void>;
}
