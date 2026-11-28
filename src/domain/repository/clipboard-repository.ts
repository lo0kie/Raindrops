// 领域仓储接口（port）：只定义契约，实现在 infrastructure 层。
// application 层用例只依赖此接口，不感知 Tauri / SQLite。
import type { ClipboardItem, ContentKindFilter } from '../entity/clipboard-item';

/** 剪贴板历史仓储契约：查询、编辑、重排与变更订阅 */
export interface ClipboardRepository {
  /**
   * 取一页历史；总数单独用 count 查，翻页不重复统计。
   * @param keyword - 搜索关键词，空串表示不过滤
   * @param kind - 内容类型筛选口径
   * @param offset - 分页起始偏移（跳过的条目数）
   * @param limit - 本页最多返回的条目数
   * @param tag - 可选标签名筛选，省略表示不限标签
   * @returns 按排序规则排列的本页历史条目
   */
  page(keyword: string, kind: ContentKindFilter, offset: number, limit: number, tag?: string): Promise<ClipboardItem[]>;
  /**
   * 同一筛选条件下的总条数。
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
  copyToClipboard(id: number): Promise<void>;
  /**
   * 把任意文本写入系统剪贴板。
   * @param text - 待写入的纯文本内容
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
   * @returns 图片的 data URL，文本条目或取图失败时为 null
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
  delete(id: number): Promise<void>;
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
  clear(): Promise<void>;
  /**
   * 订阅历史变更，返回取消订阅函数。
   * @param handler - 历史发生增删改时调用的回调
   * @returns 用于取消订阅的函数
   */
  onChanged(handler: () => void): Promise<() => void>;
}
