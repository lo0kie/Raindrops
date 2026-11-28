// 全局 toast：用 reka-ui 的 ToastManager，任意 store/组件都能触发。
import { createToastManager } from '@/presentation/ui';
import { ref } from 'vue';

import { i18n } from '@/presentation/i18n';

/** 全局 toast 管理器；store 与组件共用同一队列 */
export const toastManager = createToastManager();

/** 提示语义，决定提示条的颜色 */
export type ToastKind = 'success' | 'error' | 'info';

/** toast 默认停留时长（毫秒），与 App.vue 的 ToastProvider duration 一致 */
const TOAST_DURATION = 1600;

/**
 * 已到期需要强制隐藏的 toast id（响应式）。
 *
 * Windows WebView 失焦时会冻结 setTimeout 与 CSS 退场动画，reka-ui 内置的关闭流程
 * 因此卡住，toast 会一直留在界面上。这里用绝对时间戳判定，聚焦时把到期条目标记为
 * 「强制隐藏」，由 AppToasts 直接跳过渲染——不依赖 reka-ui 的关闭动画。
 */
export const expiredToastIds = ref<Set<string>>(new Set());

/** 活跃 toast 的到期时间戳：id → 绝对到期的 Date.now() 毫秒值 */
const deadlines = new Map<string, number>();

/**
 * 按 i18n key 弹一条短提示。
 * @param key - 提示文案的 i18n key
 * @param kind - 提示语义，缺省 success
 * @param params - 文案插值参数（如版本号），缺省为空对象
 * @returns toast id，供需要提前关闭的场景使用
 */
export function notify(key: string, kind: ToastKind = 'success', params?: Record<string, unknown>): string {
  const id = toastManager.add({
    title: i18n.global.t(key, params ?? {}),
    status: kind,
    duration: TOAST_DURATION,
  });
  deadlines.set(id, Date.now() + TOAST_DURATION);
  // 正常关闭时同步清理记录；失焦被冻结时由 flushExpiredToasts 兜底
  setTimeout(() => dropDeadline(id), TOAST_DURATION + 50);
  return id;
}

/**
 * 清理单条 toast 的到期记录与强制隐藏标记。
 * @param id - toast id
 * @returns 无返回值
 */
function dropDeadline(id: string) {
  deadlines.delete(id);
  if (expiredToastIds.value.has(id)) {
    const next = new Set(expiredToastIds.value);
    next.delete(id);
    expiredToastIds.value = next;
  }
}

/**
 * 窗口重新聚焦时，把失焦期间已到期的 toast 标记为强制隐藏。
 *
 * 不调用 toastManager.close：它依赖的 CSS 退场动画在失焦时同样被冻结，会留下永久残留。
 * 改由视图层按 expiredToastIds 直接跳过渲染，绕过动画即时移除。
 *
 * @returns 无返回值
 */
export function flushExpiredToasts() {
  const now = Date.now();
  let changed = false;
  const next = new Set(expiredToastIds.value);
  for (const [id, deadline] of deadlines)
    if (now >= deadline && !next.has(id)) {
      next.add(id);
      changed = true;
    }
  if (changed) expiredToastIds.value = next;
}
