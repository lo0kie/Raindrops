<script setup lang="ts">
import { ToastDescription, ToastRoot, ToastTitle, ToastViewport, useToastManager } from '@/presentation/ui';
import { useI18n } from 'vue-i18n';
import { computed } from 'vue';

import { expiredToastIds } from '@/presentation/toast';

const { t } = useI18n();
const { toasts } = useToastManager();

/**
 * 过滤掉失焦期间已到期、但被冻结的关闭动画卡住的 toast。
 * 直接不渲染即可即时移除，无需依赖 reka-ui 依赖动画的关闭流程。
 */
const visibleToasts = computed(() => toasts.value.filter(toast => !expiredToastIds.value.has(toast.id)));
</script>

<template>
  <ToastViewport :label="t('toast.label')">
    <ToastRoot v-for="toast in visibleToasts" :key="toast.id" :toast>
      <ToastTitle />
      <ToastDescription v-if="toast.description" />
    </ToastRoot>
  </ToastViewport>
</template>
