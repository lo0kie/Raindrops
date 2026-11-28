// 历史页键盘交互：搜索框的 ↓/Esc 与列表的业务快捷键（Ctrl+数字/Delete/Esc）。
// 方向键/Home/End/PageUp·PageDown/打字跳转与 Enter 粘贴仍由 reka-ui Listbox 接管。
import { closeHoverPreview } from '@/presentation/composables/useHoverPreview';
import type { ClipboardItem } from '@/domain/entity/clipboard-item';
import type { Ref } from 'vue';

/** 键盘处理器依赖的状态与动作 */
type HistoryKeyboardOptions = {
  /** 当前列表条目 */
  items: () => readonly ClipboardItem[];
  /** 是否有搜索关键词 */
  hasKeyword: () => boolean;
  /** 搜索框是否有内容 */
  hasSearchInput: () => boolean;
  /** 当前高亮条目 id */
  activeId: Ref<number>;
  /** 是否已开始键盘导航 */
  keyboardNavigating: Ref<boolean>;
  /** ↓ 时把焦点交给 ListboxContent */
  focusList: () => void;
  /** 清空搜索 */
  clearSearch: () => void;
  /** 粘贴指定条目 */
  paste: (id: number) => void;
  /** 删除指定条目 */
  remove: (id: number) => void;
};

/**
 * 创建历史页的键盘事件处理器。
 * @param options - 依赖的状态与动作
 * @returns 搜索框与列表的 keydown 处理器
 */
export function useHistoryKeyboard(options: HistoryKeyboardOptions) {
  /**
   * 搜索框按键：↓ 进入列表，Esc 清空关键词。
   * @param event - keydown 事件
   * @returns 无返回值
   */
  function onSearchKeydown(event: KeyboardEvent) {
    if (event.key === 'ArrowDown') {
      event.preventDefault();
      options.focusList();
    } else if (event.key === 'Escape') {
      if (!options.hasSearchInput()) return;
      event.preventDefault();
      options.clearSearch();
    }
  }

  /**
   * 列表按键（capture 阶段，先于 reka-ui 的 Content 处理器）：
   * - 业务键自己处理并吞掉事件；
   * - 其余导航键只标记键盘导航并关闭悬浮预览，交给 reka 更新高亮。
   * @param event - 列表框根节点上的 keydown 事件
   * @returns 无返回值
   */
  function onListKeydown(event: KeyboardEvent) {
    if (options.items().length === 0) return;
    // 输入框与按钮内的按键交给控件自身，避免误触粘贴/删除
    const target = event.target as HTMLElement | null;
    if (target && target !== event.currentTarget && target.closest('input, button, [role="button"]')) return;

    if ((event.ctrlKey || event.metaKey) && /^[1-9]$/.test(event.key)) {
      const item = options.items()[Number(event.key) - 1];
      if (item) {
        event.preventDefault();
        event.stopPropagation();
        options.keyboardNavigating.value = true;
        options.paste(item.id);
      }
      return;
    }

    if (event.key === 'Delete' && options.activeId.value >= 0) {
      event.preventDefault();
      event.stopPropagation();
      options.remove(options.activeId.value);
      return;
    }

    if (event.key === 'Escape' && options.hasKeyword()) {
      event.preventDefault();
      event.stopPropagation();
      options.clearSearch();
      return;
    }

    if (['ArrowDown', 'ArrowUp', 'Home', 'End', 'PageDown', 'PageUp'].includes(event.key)) {
      options.keyboardNavigating.value = true;
      closeHoverPreview();
    }
  }

  return { onSearchKeydown, onListKeydown };
}
