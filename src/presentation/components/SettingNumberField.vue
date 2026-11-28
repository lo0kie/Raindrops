<script setup lang="ts">
// 设置页统一的数字输入框：左侧图标 + reka-ui NumberField，校验与持久化由调用方处理。
import { NumberFieldInput, NumberFieldRoot } from '@/presentation/ui';
import { useSettingLabel } from '@/presentation/composables/useSettingLabel';
import LayersIcon from '~icons/lucide/layers';

const props = defineProps<{
  /** 当前值 */
  modelValue: number;
  /** 最小值 */
  min: number;
  /** 最大值 */
  max: number;
  /** 无障碍名称；缺省时取所在 SettingRow 的 label */
  label?: string;
}>();

const emit = defineEmits<{
  /** 输入值变化 */
  'update:modelValue': [value: number];
}>();

const ariaLabel = useSettingLabel(props);

/** 保留条数按纯数字显示，不自动插入千分位 */
const NUMBER_FORMAT: Intl.NumberFormatOptions = { useGrouping: false };
</script>

<template>
  <div class="relative w-28">
    <LayersIcon
      aria-hidden="true"
      class="pointer-events-none absolute left-2 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-content-muted"
    />
    <NumberFieldRoot
      :model-value
      :min
      :max
      :step="1"
      :format-options="NUMBER_FORMAT"
      disable-wheel-change
      class="w-full"
      @update:model-value="emit('update:modelValue', $event)"
    >
      <NumberFieldInput :aria-label class="py-1 pl-6 pr-2" />
    </NumberFieldRoot>
  </div>
</template>
