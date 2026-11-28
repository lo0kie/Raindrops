/**
 * 列表拖拽排序：封装 sortablejs 实例生命周期。
 * 参考 FretLogic 的 useSortableList，精简为「建实例 + onEnd 按 DOM 顺序回调 + 卸载销毁」。
 *
 * 关键：列表数据是异步加载的，容器（v-else 分支）在 onMounted 时可能还不存在，
 * 故用 watch 监听 target，元素就绪后再建实例；元素被换掉则销毁重建。
 *
 * 用法：const listRef = useTemplateRef<HTMLElement>("listRef");
 *       useSortableList({ target: listRef, onReorder: (ids) => store.reorder(ids) });
 */
import Sortable from 'sortablejs';
import { onUnmounted, toValue, watch } from 'vue';

import type { MaybeRefOrGetter } from 'vue';

/** 拖拽排序的配置项 */
interface Options {
  /** 列表容器元素，可为 ref 或 getter；就绪后才创建实例 */
  target: MaybeRefOrGetter<HTMLElement | null>;
  /** 拖拽结束后的回调，参数为新顺序下的条目主键数组 */
  onReorder: (orderedIds: number[]) => void;
}

/**
 * 建立拖拽排序实例；target 就绪时才创建，容器被换掉则销毁重建。
 * @param options - 列表容器与重排回调配置
 * @returns 无返回值（卸载时自动销毁实例）
 */
export function useSortableList(options: Options): void {
  let sortable: Sortable | null = null;

  /**
   * 销毁当前 sortable 实例并清空引用，避免容器复用时残留监听。
   * @returns 无返回值
   */
  function destroy(): void {
    sortable?.destroy();
    sortable = null;
  }

  watch(
    () => toValue(options.target),
    el => {
      destroy();
      if (!el) return;
      sortable = Sortable.create(el, {
        animation: 150,
        ghostClass: 'sortable-ghost',
        chosenClass: 'sortable-chosen',
        // 只在拖拽手柄上起拖，避免和整卡点击复制冲突
        handle: '.drag-handle',
        onEnd: () => {
          const ids = Array.from(el.children)
            .map(child => Number(child.getAttribute('data-id')))
            .filter(id => Number.isFinite(id));
          if (ids.length > 0) options.onReorder(ids);
        },
      });
    },
    { immediate: true }
  );

  onUnmounted(destroy);
}
