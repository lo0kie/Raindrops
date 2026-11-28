// 应用层用例：编排领域仓储接口，不含 UI 状态，不感知 Tauri。
// 依赖通过参数注入（依赖倒置），便于测试与替换实现。
import type { ClipboardItem, ContentKindFilter } from '@/domain/entity/clipboard-item';
import type { ClipboardRepository } from '@/domain/repository/clipboard-repository';

/** 剪贴板历史用例集合 */
export interface ClipboardUseCases {
  /**
   * 分页查询历史；总数由 count 单独给出，翻页不重复统计。
   * @param keyword - 搜索关键词，空串表示不过滤
   * @param kind - 内容类型筛选口径
   * @param offset - 分页起始偏移（跳过的条目数）
   * @param limit - 本页最多返回的条目数
   * @param tag - 可选标签名筛选，省略表示不限标签
   * @returns 本页历史条目数组
   */
  listPage(
    keyword: string,
    kind: ContentKindFilter,
    offset: number,
    limit: number,
    tag?: string
  ): Promise<ClipboardItem[]>;
  /**
   * 按相同筛选条件返回历史总条数。
   * @param keyword - 搜索关键词，空串表示不过滤
   * @param kind - 内容类型筛选口径
   * @param tag - 可选标签名筛选，省略表示不限标签
   * @returns 命中的历史条目总数
   */
  count(keyword: string, kind: ContentKindFilter, tag?: string): Promise<number>;
  /**
   * 把指定条目的内容写入系统剪贴板。
   * @param id - 历史条目主键
   * @returns 无返回
   */
  copyItem(id: number): Promise<void>;
  /**
   * 把任意文本写入系统剪贴板。
   * @param text - 待写入的纯文本
   * @returns 无返回
   */
  copyText(text: string): Promise<void>;
  /**
   * 写入剪贴板后向目标应用发送粘贴。
   * @param id - 待粘贴的历史条目主键
   * @returns 无返回
   */
  pasteItem(id: number): Promise<void>;
  /**
   * 用系统默认应用打开条目内容。
   * @param id - 待打开的历史条目主键
   * @returns 无返回
   */
  openItem(id: number): Promise<void>;
  /**
   * 取图片条目的 PNG data URL；文本条目返回 null。
   * @param id - 历史条目主键
   * @returns 图片的 data URL；文本条目为 null
   */
  getImageDataUrl(id: number): Promise<string | null>;
  /**
   * 切换条目置顶状态。
   * @param id - 待切换的历史条目主键
   * @returns 无返回
   */
  togglePin(id: number): Promise<void>;
  /**
   * 删除指定条目。
   * @param id - 待删除的历史条目主键
   * @returns 无返回
   */
  deleteItem(id: number): Promise<void>;
  /**
   * 按给定 id 顺序重排历史并持久化。
   * @param orderedIds - 按目标顺序排列的历史条目主键数组
   * @returns 无返回
   */
  reorder(orderedIds: number[]): Promise<void>;
  /**
   * 清空全部历史记录。
   * @returns 无返回
   */
  clearHistory(): Promise<void>;
  /**
   * 订阅历史变更，返回取消订阅函数。
   * @param handler - 历史发生增删改时调用的回调
   * @returns 用于取消订阅的函数
   */
  subscribe(handler: () => void): Promise<() => void>;
}

/**
 * 组装剪贴板用例：给底层操作套上 UI 侧命名，全部委托给注入的仓储。
 * @param repo - 剪贴板历史仓储端口
 * @returns 可注入 UI 的剪贴板用例集合
 */
export function createClipboardUseCases(repo: ClipboardRepository): ClipboardUseCases {
  return {
    listPage: (keyword, kind, offset, limit, tag) => repo.page(keyword, kind, offset, limit, tag),
    count: (keyword, kind, tag) => repo.count(keyword, kind, tag),
    copyItem: id => repo.copyToClipboard(id),
    copyText: text => repo.copyText(text),
    pasteItem: id => repo.pasteItem(id),
    openItem: id => repo.openItem(id),
    getImageDataUrl: id => repo.getImageDataUrl(id),
    togglePin: id => repo.togglePin(id),
    deleteItem: id => repo.delete(id),
    reorder: orderedIds => repo.reorder(orderedIds),
    clearHistory: () => repo.clear(),
    subscribe: handler => repo.onChanged(handler),
  };
}
