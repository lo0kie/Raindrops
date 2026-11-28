<script setup lang="ts">
// 通用按钮：正交轴接口（appearance 底/描边浓淡 × tone 语义色 × size 尺寸 × iconOnly 形态）。
// 调用点只声明业务语义，样式由轴映射集中管理，不再手写 h-3 w-3 / px-2 等细节。
import { computed, ref } from 'vue';

/** 外观轴：solid 实底 / soft 浅底 / ghost 幽灵 / text 纯文字 */
type Appearance = 'solid' | 'soft' | 'ghost' | 'text';
/** 语义色轴：neutral 中性 / accent 强调 / danger 危险 */
type Tone = 'neutral' | 'accent' | 'danger';
/** 尺寸轴：xs 紧凑 / sm 标准 / md 强调 */
type ButtonSize = 'xs' | 'sm' | 'md';

defineOptions({ inheritAttrs: false });

const props = withDefaults(
  defineProps<{
    /** 外观轴，默认实底 */
    appearance?: Appearance;
    /** 语义色轴，默认中性 */
    tone?: Tone;
    /** 尺寸轴，默认 sm */
    size?: ButtonSize;
    /** 图标按钮形态：渲染为方形，尺寸由 size 决定，不再手写图标 class */
    iconOnly?: boolean;
    /** 紧凑：收紧水平内边距，高度不变（标题栏等空间有限处） */
    compact?: boolean;
    /** 占满父容器宽度 */
    block?: boolean;
    /** 悬浮操作：绝对定位到父级右侧垂直居中（历史项滑出的「更多」按钮） */
    floating?: boolean;
    /** 选中态（aria-pressed=true），用于筛选/置顶等切换按钮 */
    active?: boolean;
    /** 加载中：显示禁用态并阻止点击 */
    loading?: boolean;
    /** 禁用 */
    disabled?: boolean;
  }>(),
  {
    appearance: 'solid',
    tone: 'neutral',
    size: 'sm',
    iconOnly: false,
    compact: false,
    block: false,
    floating: false,
    active: false,
    loading: false,
    disabled: false,
  }
);

// 尺寸：普通按钮的 padding/字号/高度；图标按钮的方形尺寸与内部图标尺寸分开映射
// 图标按钮 sm=h-5 对应历史项操作按钮，md=h-6 对应标题栏/回到顶部，与重写前一致
const SIZE_CLASSES: Record<ButtonSize, string> = {
  xs: 'h-6 gap-1 text-xs',
  sm: 'h-7 gap-1 text-xs',
  md: 'h-8 gap-2 text-sm',
};
/** 水平内边距：紧凑档减半，图标按钮由方形尺寸接管，无需 padding */
const PADDING_CLASSES: Record<ButtonSize, string> = {
  xs: 'px-2',
  sm: 'px-2.5',
  md: 'px-3',
};
const COMPACT_PADDING_CLASSES: Record<ButtonSize, string> = {
  xs: 'px-1',
  sm: 'px-1.25',
  md: 'px-1.5',
};
const ICON_ONLY_CLASSES: Record<ButtonSize, string> = {
  xs: 'h-4 w-4',
  sm: 'h-5 w-5',
  md: 'h-6 w-6',
};
/** 图标槽内的图标统一尺寸，调用点不必再写 h-3 w-3 */
const ICON_SIZE_CLASSES: Record<ButtonSize, string> = {
  xs: '[&>svg]:h-3 [&>svg]:w-3',
  sm: '[&>svg]:h-3 [&>svg]:w-3',
  md: '[&>svg]:h-3.5 [&>svg]:w-3.5',
};

// 外观 × 语义色：raindrops 仅 control/surface/border/content/accent 几档，按现有 token 映射
const APPEARANCE_TONE_CLASSES: Record<Appearance, Record<Tone, string>> = {
  solid: {
    neutral: 'border border-border bg-control text-content hover:bg-control-hover',
    accent: 'border border-border bg-control text-accent hover:bg-control-hover',
    danger: 'border border-border bg-red-500/20 text-red-500 hover:bg-red-500/30',
  },
  soft: {
    neutral: 'bg-surface-hover text-content hover:bg-border',
    accent: 'bg-accent/15 text-accent hover:bg-accent/25',
    danger: 'bg-red-500/15 text-red-500 hover:bg-red-500/25',
  },
  ghost: {
    neutral: 'text-content-muted hover:bg-control-hover hover:text-content',
    accent: 'text-accent hover:bg-accent/15',
    danger: 'text-red-500 hover:bg-red-500/15',
  },
  text: {
    neutral: 'text-content-muted hover:text-content',
    accent: 'text-accent hover:opacity-80',
    danger: 'text-red-500 hover:opacity-80',
  },
};

const sizeClass = computed(() =>
  props.iconOnly
    ? ICON_ONLY_CLASSES[props.size]
    : `${SIZE_CLASSES[props.size]} ${props.compact ? COMPACT_PADDING_CLASSES[props.size] : PADDING_CLASSES[props.size]}`
);
const iconSizeClass = computed(() => ICON_SIZE_CLASSES[props.size]);
const appearanceClass = computed(() => APPEARANCE_TONE_CLASSES[props.appearance][props.tone]);
const isDisabled = computed(() => props.disabled || props.loading);

const buttonRef = ref<HTMLButtonElement | null>(null);
/** 转发原生 focus，供弹窗关闭后回焦等场景使用 */
function focus(options?: FocusOptions) {
  buttonRef.value?.focus(options);
}
defineExpose({ focus });
</script>

<template>
  <button
    ref="buttonRef"
    v-wave
    type="button"
    :aria-pressed="active || undefined"
    :aria-busy="loading || undefined"
    :disabled="isDisabled"
    :class="[
      sizeClass,
      iconSizeClass,
      appearanceClass,
      iconOnly ? 'inline-flex shrink-0 items-center justify-center' : 'inline-flex items-center justify-center',
      block ? 'w-full' : '',
      floating ? 'absolute right-2 top-1/2 -translate-y-1/2' : '',
      active ? 'ring-1 ring-accent' : '',
    ]"
    class="cursor-pointer rounded-lg outline-hidden transition-[color,background-color,border-color,opacity,box-shadow,transform] duration-150 focus-visible:ring-2 focus-visible:ring-accent disabled:cursor-not-allowed disabled:opacity-50"
    v-bind="$attrs"
  >
    <slot />
  </button>
</template>
