// 全局快捷键捕获：只负责键盘事件与展示，提交动作由调用方注入。
import { useEventListener } from '@vueuse/core';
import { computed, onUnmounted, ref } from 'vue';

import { notify } from '@/presentation/toast';

/**
 * 从键盘事件提取修饰键标记；global-hotkey 把 Windows / Command 键识别为 Super 而不是 Meta。
 * @param event - 当前键盘事件，读取 ctrl/shift/alt/meta 状态
 * @returns 修饰键名称数组，如 ['Ctrl', 'Shift']
 */
function modifierTokens(event: KeyboardEvent): string[] {
  const parts: string[] = [];
  if (event.ctrlKey) parts.push('Ctrl');
  if (event.shiftKey) parts.push('Shift');
  if (event.altKey) parts.push('Alt');
  if (event.metaKey) parts.push('Super');
  return parts;
}

/**
 * 判断按键 code 是否为左右修饰键本身（不应作为快捷键主键）。
 * @param code - KeyboardEvent.code，如 ControlLeft
 * @returns 是修饰键返回 true，否则 false
 */
const isModifierCode = (code: string) => /^(Control|Shift|Alt|Meta)(Left|Right)$/.test(code);

/**
 * 把 KeyboardEvent.code 规范化为可读的主键标记。
 * @param code - KeyboardEvent.code，如 KeyA、Digit1
 * @returns 主键标记（如 A、1）；空值或修饰键本身返回 null
 */
function keyToken(code: string): string | null {
  if (!code || isModifierCode(code)) return null;
  return code.startsWith('Key') ? code.slice(3) : code.startsWith('Digit') ? code.slice(5) : code;
}

/**
 * 快捷键捕获：修饰键逐键反馈，组合完成后交给 onCommit 校验并持久化。
 * @param onCommit - 提交回调，接收组合字符串并返回是否设置成功
 * @returns 捕获状态、展示文本与开始/停止捕获方法
 */
export function useShortcutCapture(onCommit: (shortcut: string) => Promise<boolean>) {
  const capturingShortcut = ref(false);
  const capturedModifiers = ref<string[]>([]);
  const capturedKey = ref('');
  /** 监听器常驻，但只有捕获期间才处理按键 */
  const acceptingShortcutInput = ref(false);
  /**
   * 当前已捕获按键的可读组合，用于界面展示。
   * @returns 修饰键与主键用 + 拼接的文本
   */
  const capturedDisplay = computed(() =>
    [...capturedModifiers.value, ...(capturedKey.value ? [capturedKey.value] : [])].join('+')
  );

  /**
   * 停止捕获：关闭监听并清空已记录的修饰键与主键。
   * @returns 无返回值
   */
  function stopShortcutCapture() {
    acceptingShortcutInput.value = false;
    capturingShortcut.value = false;
    capturedModifiers.value = [];
    capturedKey.value = '';
  }

  /**
   * 修饰键抬起时刷新展示，做到逐键可见。
   * @param event - 捕获到的 keyup 事件，读取当前修饰键状态
   * @returns 无返回值
   */
  function onShortcutKeyUp(event: KeyboardEvent) {
    if (!acceptingShortcutInput.value || !isModifierCode(event.code)) return;
    event.preventDefault();
    capturedModifiers.value = modifierTokens(event);
  }

  /**
   * 处理捕获期间的 keydown：Escape 取消，修饰键仅更新展示，主键完成后提交。
   * @param event - 捕获到的 keydown 事件
   * @returns 无返回值
   */
  function onShortcutKeyDown(event: KeyboardEvent) {
    if (!acceptingShortcutInput.value) return;
    if (event.key === 'Escape') {
      event.preventDefault();
      stopShortcutCapture();
      return;
    }
    event.preventDefault();
    event.stopPropagation();

    if (isModifierCode(event.code)) {
      capturedModifiers.value = modifierTokens(event);
      return;
    }

    const key = keyToken(event.code);
    const modifiers = modifierTokens(event);
    if (!key || modifiers.length === 0) return;

    capturedModifiers.value = modifiers;
    capturedKey.value = key;
    acceptingShortcutInput.value = false;
    const shortcut = [...modifiers, key].join('+');
    void onCommit(shortcut)
      .then(ok => {
        if (ok) notify('settings.shortcutSet');
      })
      .finally(stopShortcutCapture);
  }

  useEventListener(window, 'keydown', onShortcutKeyDown, { capture: true });
  useEventListener(window, 'keyup', onShortcutKeyUp, { capture: true });
  /**
   * 窗口失焦立即停止捕获：捕获状态依赖用户正在与窗口交互，切走后继续监听会在
   * 回到窗口时把误触按键当成快捷键提交。失焦时主动清空，回到窗口需重新点击开始。
   */
  useEventListener(window, 'blur', stopShortcutCapture);

  /**
   * 开始捕获：清空旧状态并启用全局捕获阶段的键盘处理。
   * @returns 无返回值
   */
  function startShortcutCapture() {
    capturedModifiers.value = [];
    capturedKey.value = '';
    capturingShortcut.value = true;
    acceptingShortcutInput.value = true;
  }

  onUnmounted(stopShortcutCapture);

  return { capturingShortcut, capturedDisplay, startShortcutCapture, stopShortcutCapture };
}
