// 分词弹窗的片段选择：按住拖动可连续选中/取消，键盘点击仍可逐个切换。
// 指针捕获释放、窗口级 pointerup 监听与 click 屏蔽都在此管理。
import { useEventListener, useTimeoutFn } from '@vueuse/core';
import { ref } from 'vue';

/** 拖动目标状态 */
type DragMode = 'select' | 'deselect' | null;

/**
 * 创建分词选择状态与交互处理器。
 * @returns 选中集合及绑定到片段按钮的事件处理器
 */
export function useSegmentSelection() {
  /** 被选中的片段下标集合；为空表示复制全部 */
  const selectedSegments = ref(new Set<number>());
  /** 按住拖动时的目标状态 */
  const dragMode = ref<DragMode>(null);
  /** 指针操作后屏蔽紧随其后的 click，避免同一次操作被切换两次 */
  let suppressClick = false;

  /**
   * 清空选中态，打开新条目时调用。
   * @returns 无返回值
   */
  function reset() {
    selectedSegments.value = new Set<number>();
    dragMode.value = null;
  }

  /**
   * 设置某个分词的选中状态。
   * @param index - 分词结果中的下标
   * @param selected - true 选中，false 取消选中
   * @returns 无返回值
   */
  function set(index: number, selected: boolean) {
    if (selected) selectedSegments.value.add(index);
    else selectedSegments.value.delete(index);
  }

  /**
   * 按住时根据起点状态决定整段拖动是「选中」还是「取消」。
   * @param index - 起始分词的下标
   * @param event - 指针按下事件，用于释放触摸设备的隐式捕获
   * @returns 无返回值（非主键按下时直接返回）
   */
  function onPointerDown(index: number, event: PointerEvent) {
    if (event.button !== 0) return;
    suppressClick = true;
    // 触摸设备默认会捕获指针，释放后兄弟节点才能收到 pointerenter
    const target = event.currentTarget as HTMLElement;
    if (target.hasPointerCapture?.(event.pointerId)) target.releasePointerCapture(event.pointerId);
    dragMode.value = selectedSegments.value.has(index) ? 'deselect' : 'select';
    set(index, dragMode.value === 'select');
  }

  /**
   * 按住滑过的片段套用同一个目标状态。
   * @param index - 指针进入的分词下标
   * @returns 无返回值（未处于拖动状态时忽略）
   */
  function onPointerEnter(index: number) {
    if (dragMode.value) set(index, dragMode.value === 'select');
  }

  /**
   * 点击分词切换其选中态；拖动产生的 click 会被屏蔽，键盘触发的仍生效。
   * @param index - 被点击的分词下标
   * @returns 无返回值
   */
  function onClick(index: number) {
    if (suppressClick) return;
    // 键盘触发的 click 没有前置 pointerdown，仍需保留点击切换
    set(index, !selectedSegments.value.has(index));
  }

  const { start: releaseClickSuppression } = useTimeoutFn(
    () => {
      suppressClick = false;
    },
    0,
    { immediate: false }
  );

  /**
   * 结束分词拖动，并延后解除 click 屏蔽以免同一次操作被切换两次。
   * @returns 无返回值
   */
  function endDrag() {
    dragMode.value = null;
    // click 在 pointerup 之后分发，延后一轮再解除屏蔽
    releaseClickSuppression();
  }

  useEventListener(window, 'pointerup', endDrag);
  useEventListener(window, 'pointercancel', endDrag);

  return { selectedSegments, reset, onPointerDown, onPointerEnter, onClick };
}
