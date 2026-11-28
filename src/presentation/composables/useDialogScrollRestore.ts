// 弹窗关闭后恢复原滚动位置：焦点回到触发按钮默认会把滚动拉到底部，
// 这里阻止默认回焦、手动聚焦按钮并还原滚动位置。
import { ref, type Ref } from 'vue';

/** 可聚焦的触发元素，组件实例暴露 focus 即可 */
type FocusTrigger = { focus: (options?: FocusOptions) => void };

/**
 * 创建弹窗滚动位置恢复逻辑。
 * @param scrollArea - AppScrollArea 的 ref，需暴露 viewport
 * @param trigger - 触发弹窗的按钮 ref，需暴露 focus
 * @returns 打开前的记录函数与 close-auto-focus 处理器
 */
export function useDialogScrollRestore(
  scrollArea: Ref<{ viewport: HTMLElement } | null>,
  trigger: Ref<FocusTrigger | null>
) {
  const savedScrollTop = ref(0);

  /**
   * 打开弹窗前记录当前滚动位置。
   * @returns 无返回值
   */
  function rememberScroll() {
    savedScrollTop.value = scrollArea.value?.viewport?.scrollTop ?? 0;
  }

  /**
   * 弹窗关闭时阻止默认回焦，改为无滚动地聚焦触发按钮并恢复位置。
   * @param event - 自动聚焦事件
   * @returns 无返回值
   */
  function onCloseAutoFocus(event: Event) {
    event.preventDefault();
    trigger.value?.focus({ preventScroll: true });
    const viewport = scrollArea.value?.viewport;
    if (viewport) viewport.scrollTop = savedScrollTop.value;
  }

  return { rememberScroll, onCloseAutoFocus };
}
