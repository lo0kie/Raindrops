<script setup lang="ts">
// 分隔线：统一横线/竖线的粗细、长度与浓淡档，调用点不再手写 h-px / w-px / bg-border。
// 只负责「线本身」：方向、长度、外观与语义 role="separator"。
import { computed } from 'vue';

/** 浓淡档：default 标准描边 / subtle 弱描边（玻璃浮层内等低对比场景） */
type DividerTone = 'default' | 'subtle';

const props = withDefaults(
  defineProps<{
    /** 线的方向 */
    orientation?: 'horizontal' | 'vertical';
    /** 描边浓淡档 */
    tone?: DividerTone;
    /** 线长，数字按 px、字符串原样（如 '60%'）；不传则占满交叉轴 */
    length?: number | string | undefined;
  }>(),
  { orientation: 'horizontal', tone: 'default', length: undefined }
);

/** 数字按 px、字符串原样输出 */
function toCss(value: number | string | undefined): string | undefined {
  if (value === undefined) return undefined;
  return typeof value === 'number' ? `${value}px` : value;
}

/** 粗细固定 1px；长度按方向映射到宽或高，未指定时拉伸占满交叉轴 */
const lineStyle = computed(() => {
  const isVertical = props.orientation === 'vertical';
  const length = toCss(props.length);
  return {
    [isVertical ? 'width' : 'height']: '1px',
    ...(length !== undefined ? { [isVertical ? 'height' : 'width']: length } : {}),
  };
});

const stretchClass = computed(() =>
  props.length !== undefined ? '' : props.orientation === 'vertical' ? 'self-stretch' : 'w-full'
);
const toneClass = computed(() => (props.tone === 'subtle' ? 'bg-border/60' : 'bg-border'));
</script>

<template>
  <div
    role="separator"
    :aria-orientation="orientation"
    :class="[toneClass, stretchClass]"
    :style="lineStyle"
    class="shrink-0"
  />
</template>
