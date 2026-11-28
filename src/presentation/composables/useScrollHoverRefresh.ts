import { useEventListener, useTimeoutFn } from '@vueuse/core';
import { onUnmounted } from 'vue';

/**
 * Chromium/WebView2 在滚动时会把 hover 计算让位给滚动线程；
 * 虚拟列表滚动后，指针下的行往往已被替换，浏览器不会主动补一次命中测试。
 *
 * 这里在滚动落定后按最后一次指针坐标重新触发一次命中：
 * 短暂关掉根节点 pointer-events 再恢复，并补发 pointermove，
 * 让浏览器重新计算当前指针下的元素及其 :hover 链。
 * @returns 包含 cancel 方法的对象，供路由切换时取消排队中的合成事件
 */
export function useScrollHoverRefresh() {
  let lastX: number | null = null;
  let lastY: number | null = null;

  /**
   * 记录最后一次指针坐标，供滚动落定后按原位置补发命中测试。
   * @param event - 捕获到的指针移动事件，取其 clientX/clientY
   * @returns 无返回值
   */
  function onPointerMove(event: PointerEvent) {
    lastX = event.clientX;
    lastY = event.clientY;
  }

  /**
   * 按最后指针坐标补发合成 pointermove，让浏览器重算当前指针下的 :hover 链。
   * @returns 无返回值（指针坐标缺失或目标不存在时直接返回）
   */
  function refresh() {
    if (lastX === null || lastY === null) return;
    const target = document.elementFromPoint(lastX, lastY);
    const root = document.getElementById('app');
    if (!target || !root) return;

    root.style.pointerEvents = 'none';
    requestAnimationFrame(() => {
      root.style.pointerEvents = '';
      target.dispatchEvent(
        new PointerEvent('pointermove', {
          bubbles: true,
          clientX: lastX!,
          clientY: lastY!,
          pointerId: 1,
          pointerType: 'mouse',
        })
      );
    });
  }

  const { start: scheduleRefresh, stop: cancelRefresh } = useTimeoutFn(refresh, 100, { immediate: false });

  /**
   * 滚动落定后再刷新；防抖避免在连续滚动中反复派发合成事件。
   * @returns 无返回值
   */
  function onScroll() {
    scheduleRefresh();
  }

  useEventListener(window, 'pointermove', onPointerMove, { passive: true, capture: true });
  // scroll 不冒泡，必须用捕获阶段监听所有内部滚动容器
  useEventListener(document, 'scroll', onScroll, { passive: true, capture: true });

  /**
   * 路由切换时取消排队中的合成 pointermove，避免旧坐标命中新页面。
   * @returns 无返回值
   */
  function cancel() {
    cancelRefresh();
    lastX = null;
    lastY = null;
  }

  onUnmounted(cancel);

  return { cancel };
}
