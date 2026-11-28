<script setup lang="ts">
import { ColorFieldInput, ColorFieldRoot } from '@/presentation/ui';
import { useSettingLabel } from '@/presentation/composables/useSettingLabel';
import { computed } from 'vue';

import { normalizeHexColor } from '@/domain/entity/settings';

const props = defineProps<{
  /** 当前颜色，六位十六进制，如 #7c3aed */
  modelValue: string;
  /** 无障碍名称；缺省时取所在 SettingRow 的 label */
  label?: string;
}>();

const emit = defineEmits<{
  /** 用户确认了新的合法颜色，载荷为规范化后的 #rrggbb */
  'update:modelValue': [value: string];
}>();

const ariaLabel = useSettingLabel(props);

/** 库给出的已是规范 hex，仍过一道校验，避免异常值进入持久化 */
const color = computed(() => normalizeHexColor(props.modelValue) ?? '#000000');

/**
 * 颜色字段提交：库在 blur/Enter 校验后 emit 规范 hex。
 * @param value - 库提交的颜色值
 * @returns 无返回值
 */
function onColorChange(value: string) {
  const normalized = normalizeHexColor(value);
  if (normalized && normalized !== props.modelValue) emit('update:modelValue', normalized);
}

/**
 * 原生取色器变更：只接受规范化后的颜色。
 * @param event - 原生 color 输入框的 change 事件
 * @returns 无返回值
 */
function onPickColor(event: Event) {
  const normalized = normalizeHexColor((event.target as HTMLInputElement).value);
  if (normalized && normalized !== props.modelValue) emit('update:modelValue', normalized);
}
</script>

<template>
  <div class="flex items-center gap-1.5">
    <span
      class="setting-color-swatch relative h-5 w-5 shrink-0 overflow-hidden rounded-full border border-border"
      :style="{ backgroundColor: color }"
    >
      <input
        type="color"
        class="absolute inset-0 h-full w-full cursor-pointer opacity-0"
        :value="color"
        :aria-label
        @change="onPickColor"
      />
    </span>
    <ColorFieldRoot :model-value="color" @update:model-value="onColorChange">
      <ColorFieldInput
        maxlength="7"
        spellcheck="false"
        autocomplete="off"
        :aria-label
        class="h-7 w-[5.5rem] rounded-lg border border-border bg-control px-2 font-mono text-xs text-content uppercase outline-hidden"
      />
    </ColorFieldRoot>
  </div>
</template>
