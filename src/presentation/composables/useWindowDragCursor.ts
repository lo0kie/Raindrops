// 窗口拖动光标：只有真正按住可拖拽区域时才切换，悬浮不改变光标。
import { useEventListener, useTimeoutFn } from '@vueuse/core';
import { onUnmounted } from 'vue';

const DRAGGING_CLASS = 'window-dragging';
const SAFETY_TIMEOUT = 30_000;

/** 与 Tauri 拖拽判定保持一致的可交互元素 */
const INTERACTIVE_SELECTOR = [
  'button',
  'a',
  'input',
  'select',
  'textarea',
  'label',
  'summary',
  '[contenteditable="true"]',
  '[role="button"]',
  '[role="link"]',
  '[role="menuitem"]',
  '[role="tab"]',
  '[tabindex]:not([tabindex="-1"])',
].join(',');

/**
 * 判断指针落点是否属于窗口拖拽区域。
 * 与 Tauri 的 data-tauri-drag-region 规则一致：显式 false 阻断，deep 允许，可交互元素阻断。
 * @param target - pointerdown 的原始目标
 * @returns 是否会触发窗口拖动
 */
function isDragRegion(target: EventTarget | null): boolean {
  let element = target instanceof Element ? target : null;
  while (element) {
    const attr = element.getAttribute('data-tauri-drag-region');
    if (attr === 'false') return false;
    if (attr === 'deep') return true;
    if (attr === null && element.matches(INTERACTIVE_SELECTOR)) return false;
    element = element.parentElement;
  }
  return false;
}

/** 在应用根部挂载拖动光标监听；无需返回值 */
export function useWindowDragCursor() {
  const { start: startSafetyTimer, stop: cancelSafetyTimer } = useTimeoutFn(stop, SAFETY_TIMEOUT, {
    immediate: false,
  });

  function stop() {
    document.documentElement.classList.remove(DRAGGING_CLASS);
    cancelSafetyTimer();
  }

  function start(event: PointerEvent) {
    if (event.button !== 0 || !isDragRegion(event.target)) return;
    document.documentElement.classList.add(DRAGGING_CLASS);
    startSafetyTimer();
  }

  // 原生拖动可能吞掉 pointerup，松开后第一次移动作为兜底
  function onMove(event: MouseEvent) {
    if (event.buttons === 0) stop();
  }

  useEventListener(window, 'pointerdown', start, { capture: true });
  useEventListener(window, 'pointerup', stop, { capture: true });
  useEventListener(window, 'pointercancel', stop, { capture: true });
  useEventListener(window, 'mouseup', stop, { capture: true });
  useEventListener(window, 'blur', stop);
  useEventListener(document, 'mousemove', onMove);

  // 监听器由 useEventListener 自动清理；这里只清拖动状态和兜底计时器
  onUnmounted(stop);
}
