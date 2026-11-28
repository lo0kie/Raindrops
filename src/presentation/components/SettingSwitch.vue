<script setup lang="ts">
// 设置页开关控件：SwitchRoot 管理键盘/无障碍状态，轨道是开关专用形态（圆角长条），不套通用按钮。
import { SwitchRoot, SwitchThumb } from '@/presentation/ui';
import { useSettingLabel } from '@/presentation/composables/useSettingLabel';

const props = defineProps<{
  /** 当前开关状态 */
  modelValue: boolean;
  /** 无障碍名称；缺省时取所在 SettingRow 的 label */
  label?: string;
  /** 平台不支持时禁用，配 title 给出原因 */
  disabled?: boolean;
  /** 悬停提示文案 */
  title?: string | undefined;
}>();

const emit = defineEmits<{
  /** 开关状态变化 */
  'update:modelValue': [value: boolean];
}>();

const ariaLabel = useSettingLabel(props);
</script>

<template>
  <SwitchRoot :model-value :disabled as-child @update:model-value="emit('update:modelValue', $event)">
    <button
      v-wave
      type="button"
      :aria-label
      :title
      :disabled
      class="relative h-5 w-9 cursor-pointer rounded-full bg-surface-hover transition-colors data-[state=checked]:bg-accent disabled:cursor-not-allowed disabled:opacity-50"
    >
      <SwitchThumb
        class="block h-4 w-4 translate-x-0.5 rounded-full bg-white transition-transform data-[state=checked]:translate-x-[18px]"
      />
    </button>
  </SwitchRoot>
</template>
