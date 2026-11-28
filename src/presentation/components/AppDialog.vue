<script setup lang="ts">
// 业务弹窗：header / content / footer 三段式，所有结构、边距与滚动都在组件内部。
// 调用点只需 v-model:open + title + 内容/页脚插槽，不再自己组装 Root/Portal/Overlay/Panel。
import {
  DialogDescription,
  DialogOverlay,
  DialogPanel,
  DialogPortal,
  DialogRoot,
  DialogTitle,
} from '@/presentation/ui';
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';

import AppButton from '@/presentation/components/AppButton.vue';
import AppScrollArea from '@/presentation/components/AppScrollArea.vue';
import CloseIcon from '~icons/lucide/x';

defineOptions({ inheritAttrs: false });
const open = defineModel<boolean>('open', { required: true });

const props = withDefaults(
  defineProps<{
    /** 标题文案；用 title 插槽可自定义 */
    title?: string;
    /** 描述文案，渲染在标题下方 */
    description?: string;
    /** 面板宽度 class，默认紧凑 */
    widthClass?: string;
    /** 正文固定高度 class（如 h-64）；不传则随内容自适应并带视口上限 */
    bodyHeight?: string;
    /** 隐藏右上角关闭按钮 */
    hideClose?: boolean;
  }>(),
  {
    title: '',
    widthClass: 'w-[calc(100%-1.5rem)] max-w-sm',
    hideClose: false,
  }
);

const { t } = useI18n();

/** 自适应档的正文高度上限；固定高度档由 bodyHeight 覆盖 */
const bodyMaxHeight = computed(() => (props.bodyHeight ? undefined : 'max-h-[min(28rem,calc(100vh-6rem))]'));
</script>

<template>
  <DialogRoot v-model:open="open">
    <DialogPortal>
      <DialogOverlay />
      <DialogPanel
        v-bind="$attrs"
        class="mx-auto flex max-h-[min(32rem,calc(100vh-1.5rem))] flex-col gap-3"
        :class="widthClass"
      >
        <!-- header：标题 + 右侧操作；标题用插槽时可完全接管 -->
        <div class="flex shrink-0 items-start justify-between gap-3">
          <div class="min-w-0 flex-1">
            <slot name="title">
              <DialogTitle class="truncate text-sm font-medium text-content">{{ title }}</DialogTitle>
            </slot>
            <DialogDescription v-if="description" class="mt-1.5 text-xs text-content-muted">
              {{ description }}
            </DialogDescription>
          </div>
          <div class="flex shrink-0 items-center gap-1">
            <slot name="header-extra" />
            <AppButton v-if="!hideClose" icon-only size="md" :aria-label="t('history.close')" @click="open = false">
              <CloseIcon class="h-3.5 w-3.5" />
            </AppButton>
          </div>
        </div>

        <!-- content：正文统一左右留 4px，滚动容器与高度上限由组件内部决定 -->
        <AppScrollArea grow :height="bodyHeight" :max-height="bodyMaxHeight" padding="px-1">
          <slot />
        </AppScrollArea>

        <!-- footer：调用点只放按钮，位置与间距统一 -->
        <div v-if="$slots['footer']" class="flex shrink-0 justify-end gap-2">
          <slot name="footer" />
        </div>
      </DialogPanel>
    </DialogPortal>
  </DialogRoot>
</template>
