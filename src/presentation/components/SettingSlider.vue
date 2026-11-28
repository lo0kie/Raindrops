<script setup lang="ts">
// 设置页统一的滑块行控件：拖动期间只更新展示值，松手后由 persist 回调持久化。
import { SliderRange, SliderRoot, SliderThumb, SliderTrack } from '@/presentation/ui';
import { useSettingLabel } from '@/presentation/composables/useSettingLabel';
import { computed } from 'vue';

const props = withDefaults(
  defineProps<{
    /** 当前值 */
    modelValue: number;
    /** 最小值 */
    min: number;
    /** 最大值 */
    max: number;
    /** 无障碍名称；缺省时取所在 SettingRow 的 label */
    label?: string;
    /** 松手后的持久化回调 */
    persist: (value: number) => void;
    /** 步进，默认 1 */
    step?: number;
    /** 默认值在轨道上的刻度位置（传入实际默认值） */
    defaultValue?: number;
    /** 紧凑模式下禁用 */
    disabled?: boolean;
    /** 禁用时的悬停提示 */
    title?: string | undefined;
  }>(),
  { step: 1 }
);

const emit = defineEmits<{
  /** 拖动中的展示值变化 */
  'update:modelValue': [value: number];
}>();

const ariaLabel = useSettingLabel(props);

/** 默认值刻度在轨道上的百分比；无默认值时不渲染刻度 */
const defaultTick = computed(() =>
  props.defaultValue === undefined ? null : ((props.defaultValue - props.min) / (props.max - props.min)) * 100
);

/**
 * 拖动中只更新展示值，避免每帧走 IPC。
 * @param value - 滑块发出的数值数组
 * @returns 无返回值
 */
function onInput(value: number[] | undefined) {
  const next = value?.[0];
  if (next !== undefined) emit('update:modelValue', next);
}

/**
 * 松手后持久化最终值。
 * @param value - 滑块发出的数值数组，空数组时沿用当前值
 * @returns 无返回值
 */
function onCommit(value: number[]) {
  props.persist(value[0] ?? props.modelValue);
}
</script>

<template>
  <div class="flex w-36 items-center gap-2">
    <SliderRoot
      :model-value="[modelValue]"
      :min
      :max
      :step
      :disabled
      :aria-label
      :title
      class="relative flex h-4 flex-1 touch-none select-none items-center"
      :class="disabled ? 'data-[disabled]:cursor-not-allowed data-[disabled]:opacity-50' : ''"
      @update:model-value="onInput"
      @value-commit="onCommit"
    >
      <SliderTrack>
        <SliderRange />
        <span
          v-if="defaultTick !== null"
          class="pointer-events-none absolute top-1/2 h-1.5 w-1.5 -translate-x-1/2 -translate-y-1/2 rounded-full bg-accent/70 ring-1 ring-white/70"
          :style="{ left: `${defaultTick}%` }"
        />
      </SliderTrack>
      <SliderThumb />
    </SliderRoot>
    <span class="w-5 text-right text-xs text-content-muted">{{ modelValue }}</span>
  </div>
</template>
