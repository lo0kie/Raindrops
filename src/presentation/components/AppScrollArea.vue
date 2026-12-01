<script setup lang="ts">
// 通用滚动容器：统一 reka-ui ScrollArea 接线、细滚动条与边缘羽化。
// 常用尺寸/内边距用语义 props 表达，class 仍可透传作兜底；对外暴露 viewport 供虚拟列表/滚动监听使用。
import { ScrollAreaRoot, ScrollAreaScrollbar, ScrollAreaThumb, ScrollAreaViewport } from '@/presentation/ui';
import { useScrollFade } from '@/presentation/composables/useScrollFade';
import { computed, ref } from 'vue';

defineOptions({ inheritAttrs: false });

const props = withDefaults(
  defineProps<{
    /** 撑满父容器高度（flex-1 min-h-0） */
    grow?: boolean;
    /** 固定高度 class，如 h-48 */
    height?: string | undefined;
    /** 最大高度 class，如 max-h-48 */
    maxHeight?: string | undefined;
    /** viewport 内边距 class，如 p-3 / px-1 */
    padding?: string | undefined;
  }>(),
  { grow: false }
);

const root = ref<{ viewport: HTMLElement } | null>(null);
/** 底层 ScrollArea 暴露的 viewport，未就绪时为 null */
const viewport = computed(() => root.value?.viewport ?? null);
defineExpose({ viewport });
useScrollFade(viewport);

/** 外壳尺寸 class：固定高度档优先，其次撑满，再取最大高度 */
const rootClass = computed(() =>
  [props.height ?? (props.grow ? 'min-h-0 flex-1' : ''), props.maxHeight].filter(Boolean).join(' ')
);
/**
 * viewport 必须撑满 Root 的高度，否则内容会把 Root 撑开、overflow 不生效（滚不动）。
 * reka-ui 的 viewport 自带 overflow:scroll 但没有高度，故这里统一加 h-full；
 * 调用点的 padding class 追加在后，SettingsView 等处重复写 h-full 也无妨。
 */
const viewportClass = computed(() => `h-full ${props.padding ?? ''}`.trim());
</script>

<template>
  <ScrollAreaRoot ref="root" type="hover" :class="rootClass">
    <ScrollAreaViewport v-bind="$attrs" :class="viewportClass"><slot /></ScrollAreaViewport>
    <ScrollAreaScrollbar orientation="vertical" class="reka-scrollbar">
      <ScrollAreaThumb class="reka-thumb" />
    </ScrollAreaScrollbar>
  </ScrollAreaRoot>
</template>
