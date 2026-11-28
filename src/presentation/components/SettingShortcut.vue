<script setup lang="ts">
// 设置页快捷键捕获按钮：图标 + 当前/捕获中文案，捕获逻辑仍在 composable 中。
import AppButton from '@/presentation/components/AppButton.vue';
import { useSettingLabel } from '@/presentation/composables/useSettingLabel';
import KeyboardIcon from '~icons/lucide/keyboard';

const props = defineProps<{
  /** 展示的快捷键文案，捕获中显示实时组合键 */
  displayText: string;
  /** 无障碍名称；缺省时取所在 SettingRow 的 label */
  label?: string;
}>();

const emit = defineEmits<{
  /** 请求开始捕获 */
  click: [];
}>();

const ariaLabel = useSettingLabel(props);
</script>

<template>
  <AppButton appearance="soft" class="min-w-[7rem] border border-border" :aria-label @click="emit('click')">
    <KeyboardIcon aria-hidden="true" />
    <span>{{ displayText }}</span>
  </AppButton>
</template>
