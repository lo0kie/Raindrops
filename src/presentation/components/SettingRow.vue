<script setup lang="ts">
// 设置行容器：提供统一的 label 行布局，并把 label 注入给子控件作无障碍名称，
// 避免调用点在 SettingRow 与控件里各写一遍 label。
import { provide } from 'vue';

const props = defineProps<{
  /** 设置项标题文案（视觉 + 子控件无障碍名称） */
  label: string;
  /** 禁用态：标题压暗，提示该项当前不可调整 */
  disabled?: boolean;
  /** 紧凑态：用于弹窗等横向空间有限的位置 */
  dense?: boolean;
}>();

provide('setting-row-label', props.label);
</script>

<template>
  <div
    data-tauri-drag-region="false"
    class="flex items-center justify-between rounded-lg"
    :class="dense ? 'bg-transparent px-0 py-1.5' : 'bg-surface px-3 py-2'"
  >
    <span class="shrink-0 whitespace-nowrap text-sm" :class="disabled ? 'text-content-muted/60' : 'text-content'">
      {{ label }}
    </span>
    <slot />
  </div>
</template>
