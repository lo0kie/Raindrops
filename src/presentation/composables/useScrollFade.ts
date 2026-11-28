// 滚动边缘羽化：按滚动位置驱动 viewport 的 --fade-start / --fade-end。
// 贴住内容的一侧端点为 0（不羽化），被裁切的一侧为 1（渐隐）；内容未溢出时不挂遮罩。
// 与 FretLogic 的 v-edge-fade 同源语义，这里精简为纵向单轴，接入公共 AppScrollArea。
import { useEventListener, useMutationObserver, useRafFn, useResizeObserver } from '@vueuse/core';
import { onScopeDispose, shallowRef, type Ref, watch } from 'vue';

const FLUSH_EPS = 1;

/**
 * 把端点量写回元素；签名相同则跳过重复写入，避免无谓的样式失效。
 * @param el - 要写入 CSS 变量的目标滚动元素
 * @param start - 顶端的羽化系数，0 为不羽化、1 为渐隐
 * @param end - 底端的羽化系数，0 为不羽化、1 为渐隐
 * @returns 无返回值
 */
function writeEndpoints(el: HTMLElement, start: number, end: number): void {
  if (el.style.getPropertyValue('--fade-start') !== String(start)) el.style.setProperty('--fade-start', String(start));
  if (el.style.getPropertyValue('--fade-end') !== String(end)) el.style.setProperty('--fade-end', String(end));
}

/**
 * 给滚动容器挂边缘羽化。监听自身滚动与尺寸变化（ResizeObserver），
 * 帧末合帧重测，卸载时完整还原内联样式。
 * @param target - 滚动容器元素的 ref，变化时自动重新绑定
 * @returns 无返回值（副作用在作用域内自动清理）
 */
export function useScrollFade(target: Ref<HTMLElement | null>) {
  const bound = shallowRef<HTMLElement | null>(null);

  const { pause: pauseFrame, resume: resumeFrame } = useRafFn(
    () => {
      pauseFrame();
      measure();
    },
    { immediate: false }
  );

  /**
   * 重算羽化端点：未溢出就摘掉遮罩，溢出则按是否贴住两端写入 0/1。
   * @returns 无返回值
   */
  function measure(): void {
    const el = bound.value;
    if (!el) return;
    const overflow = el.scrollHeight - el.clientHeight;
    if (overflow <= FLUSH_EPS) {
      // 内容未溢出：两端归零，渐变整体不透明（等价无遮罩），并摘掉 class 免得白做合成
      if (el.classList.contains('edge-fade')) {
        el.classList.remove('edge-fade');
        writeEndpoints(el, 0, 0);
      }
      return;
    }
    if (!el.classList.contains('edge-fade')) el.classList.add('edge-fade');
    const atStart = el.scrollTop <= FLUSH_EPS;
    const atEnd = el.scrollTop + el.clientHeight >= el.scrollHeight - FLUSH_EPS;
    writeEndpoints(el, atStart ? 0 : 1, atEnd ? 0 : 1);
  }

  /**
   * 合帧重测：滚动事件里只排队，实际读写样式放到下一帧。
   * @returns 无返回值
   */
  function schedule(): void {
    resumeFrame();
  }

  // 滚动、容器与直接子元素尺寸、子树变化都触发重测
  useEventListener(bound, 'scroll', schedule, { passive: true });
  useResizeObserver(
    () => (bound.value ? ([bound.value, ...Array.from(bound.value.children)] as HTMLElement[]) : []),
    schedule
  );
  useMutationObserver(bound, schedule, { childList: true, subtree: true, characterData: true });

  /**
   * 绑定滚动容器并开始观察；元素变化时由 watch 重新绑定。
   * @param el - 要挂载监听的滚动容器元素
   * @returns 无返回值
   */
  function bind(el: HTMLElement): void {
    bound.value = el;
    schedule();
  }

  /**
   * 解绑并还原全部内联样式，避免容器复用时残留羽化状态。
   * @returns 无返回值
   */
  function unbind(): void {
    pauseFrame();
    const el = bound.value;
    if (!el) return;
    el.classList.remove('edge-fade');
    el.style.removeProperty('--fade-start');
    el.style.removeProperty('--fade-end');
    bound.value = null;
  }

  watch(
    target,
    el => {
      unbind();
      if (el) bind(el);
    },
    { immediate: true }
  );
  onScopeDispose(unbind);
}
