<script setup lang="ts">
import {
  SelectContent,
  SelectItem,
  SelectItemIndicator,
  SelectItemText,
  SelectPortal,
  SelectRoot,
  SelectTrigger,
  SelectValue,
  SelectViewport,
} from '@/presentation/ui';

import { useSettingLabel } from '@/presentation/composables/useSettingLabel';
import CheckIcon from '~icons/lucide/check';
import ChevronDownIcon from '~icons/lucide/chevron-down';

export interface SettingSelectOption {
  /** 选项的实际取值 */
  value: string;
  /** 选项的展示文案 */
  label: string;
}

const props = defineProps<{
  /** 当前选中的值，配合 update:modelValue 实现双向绑定 */
  modelValue: string;
  /** 可选项列表 */
  options: readonly SettingSelectOption[];
  /** 触发器最小宽度 */
  minWidth?: string;
  /** 无障碍名称；缺省时取所在 SettingRow 的 label */
  label?: string;
}>();

const emit = defineEmits<{
  /** 选中值变化，载荷为新的选项值 */
  'update:modelValue': [value: string];
}>();

const ariaLabel = useSettingLabel(props);

/**
 * 把新选中值透传给父组件。
 * @param value - 用户选择的新选项值
 * @returns 无返回值
 */
function onModelChange(value: string) {
  emit('update:modelValue', value);
}
</script>

<template>
  <SelectRoot :model-value @update:model-value="onModelChange">
    <SelectTrigger
      v-wave
      class="flex h-7 max-w-[9.5rem] cursor-pointer items-center justify-between gap-1.5 rounded-lg border border-border bg-control px-2 text-sm text-content outline-hidden"
      :aria-label
      :style="{ minWidth: minWidth ?? '6rem' }"
    >
      <SelectValue class="min-w-0 truncate" />
      <ChevronDownIcon class="h-3.5 w-3.5 text-content-muted" />
    </SelectTrigger>
    <SelectPortal>
      <SelectContent
        position="popper"
        :side-offset="4"
        class="select-content z-50 min-w-[var(--reka-select-trigger-width)] origin-top overflow-hidden rounded-lg border border-border bg-surface p-1 shadow-xl"
      >
        <SelectViewport class="max-h-56 space-y-1 overflow-y-auto">
          <SelectItem
            v-for="option in options"
            :key="option.value"
            v-wave
            :value="option.value"
            class="flex cursor-pointer items-center justify-between gap-2 rounded-lg px-2 py-1.5 text-sm text-content outline-hidden data-[highlighted]:bg-surface-hover data-[state=checked]:bg-accent/10 data-[state=checked]:text-accent"
          >
            <SelectItemText>{{ option.label }}</SelectItemText>
            <SelectItemIndicator class="flex h-3.5 w-3.5 items-center justify-center text-accent">
              <CheckIcon class="h-3.5 w-3.5" />
            </SelectItemIndicator>
          </SelectItem>
        </SelectViewport>
      </SelectContent>
    </SelectPortal>
  </SelectRoot>
</template>
