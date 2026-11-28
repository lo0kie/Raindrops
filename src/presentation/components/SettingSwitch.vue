<script setup lang="ts">
// 设置页开关控件：SwitchRoot 管理键盘/无障碍状态，轨道是开关专用形态（圆角长条），不套通用按钮。
import { SwitchRoot, SwitchThumb } from '@/presentation/ui';
import { useSettingLabel } from '@/presentation/composables/useSettingLabel';
import { computed } from 'vue';

import LoaderCircleIcon from '~icons/lucide/loader-circle';

const props = defineProps<{
  /** 当前开关状态 */
  modelValue: boolean;
  /** 无障碍名称；缺省时取所在 SettingRow 的 label */
  label?: string;
  /** 平台不支持时禁用，配 title 给出原因 */
  disabled?: boolean;
  /** 异步操作进行中：禁用交互并在滑块内显示加载图标 */
  loading?: boolean;
  /** 悬停提示文案 */
  title?: string | undefined;
}>();

const emit = defineEmits<{
  /** 开关状态变化 */
  'update:modelValue': [value: boolean];
}>();

const ariaLabel = useSettingLabel(props);
/** 加载中同样不可交互 */
const isDisabled = computed(() => props.disabled || props.loading);
</script>

<template>
  <SwitchRoot :model-value :disabled="isDisabled" as-child @update:model-value="emit('update:modelValue', $event)">
    <button
      v-wave
      type="button"
      :aria-label
      :aria-busy="loading || undefined"
      :title
      :disabled="isDisabled"
      class="relative h-5 w-9 cursor-pointer rounded-full bg-surface-hover transition-colors data-[state=checked]:bg-accent disabled:cursor-not-allowed disabled:opacity-50"
    >
      <SwitchThumb
        class="flex h-4 w-4 translate-x-0.5 items-center justify-center rounded-full bg-white transition-transform data-[state=checked]:translate-x-[18px]"
      >
        <LoaderCircleIcon v-if="loading" aria-hidden="true" class="h-3 w-3 animate-spin text-accent" />
      </SwitchThumb>
    </button>
  </SwitchRoot>
</template>
