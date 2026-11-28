import { ref } from 'vue';

/**
 * 全局仅允许一个历史项悬浮预览打开。
 * 放在模块级而不是 Pinia：预览只服务于 HistoryItem 自身，生命周期跟列表一致。
 */
const activePreviewId = ref<number | null>(null);
/**
 * 滚动时递增，用于作废已经排队但尚未触发的延时打开。
 */
const previewEpoch = ref(0);

/**
 * 列表滚动时调用：立即关闭当前预览，并取消所有待显示计时。
 * @returns 无返回值
 */
export function closeHoverPreview() {
  activePreviewId.value = null;
  previewEpoch.value++;
}

/**
 * 暴露悬浮预览的共享状态；模块级单例保证全局同时只有一个预览。
 * @returns 当前激活的预览条目 id ref 与滚动作废计数 ref
 */
export function useHoverPreview() {
  return { activePreviewId, previewEpoch };
}
