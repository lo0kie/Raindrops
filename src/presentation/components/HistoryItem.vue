<script setup lang="ts">
import {
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuPortal,
  DropdownMenuRoot,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
  HoverCardArrow,
  HoverCardContent,
  HoverCardPortal,
  HoverCardRoot,
  HoverCardTrigger,
  Toggle,
} from '@/presentation/ui';
import { computed, onUnmounted, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';

import CopyIcon from '~icons/lucide/copy';
import ExternalLinkIcon from '~icons/lucide/external-link';
import GripVerticalIcon from '~icons/lucide/grip-vertical';
import MoreHorizontalIcon from '~icons/lucide/more-horizontal';
import PinIcon from '~icons/lucide/pin';
import ScissorsIcon from '~icons/lucide/scissors';
import TrashIcon from '~icons/lucide/trash-2';

import type { ClipboardItem } from '@/domain/entity/clipboard-item';
import AppButton from '@/presentation/components/AppButton.vue';
import AppScrollArea from '@/presentation/components/AppScrollArea.vue';
import { useHoverPreview } from '@/presentation/composables/useHoverPreview';
import { contentKindDefinition } from '@/presentation/content/kinds';
import { reportError } from '@/presentation/error-report';

const props = defineProps<{
  /** 要展示的剪贴板条目数据 */
  item: ClipboardItem;
  /** 键盘活动项 */
  active?: boolean;
  /** 当前条目在列表中的位置（从 1 开始），用于无障碍朗读 */
  position?: number;
  /** 列表总条数，用于无障碍朗读 */
  total?: number;
  /** 紧凑排列：由列表页统一传入，条目本身不读全局状态 */
  compact?: boolean;
  /** 正文最大行数，由列表页统一传入 */
  maxLines?: number;
  /** 是否正在播放入场动画（新捕获条目） */
  entering?: boolean;
  /** 是否正在播放退场动画（删除中） */
  leaving?: boolean;
  /** 是否显示悬浮预览 */
  showHoverPreview?: boolean;
  /** 原图按需加载：由列表页注入，条目只负责展示 */
  loadPreview?: (id: number) => Promise<string | null>;
}>();

const emit = defineEmits<{
  /** 请求复制条目，载荷为条目主键 */
  copy: [id: number];
  /** 请求打开条目关联链接或文件，载荷为条目主键 */
  open: [id: number];
  /** 请求切换条目置顶状态，载荷为条目主键 */
  togglePin: [id: number];
  /** 请求删除条目，载荷为条目主键 */
  remove: [id: number];
  /** 请求打开分词弹窗，载荷为条目主键 */
  segment: [id: number];
}>();

const { t, locale } = useI18n();
const imagePreview = ref<string | null>(null);
/** 全列表共用一个 activePreviewId，保证同一时间只出现一个提示 */
const { activePreviewId, previewEpoch } = useHoverPreview();
/**
 * 当前条目的悬浮预览是否处于打开状态。
 * @returns 共享的激活预览 id 是否等于本条目 id
 */
const previewOpen = computed(() => activePreviewId.value === props.item.id);
const OPEN_DELAY = 400;
const CLOSE_DELAY = 150;
/** 本次指针驻留对应的 epoch，滚动后用它作废旧排队（库的内部计时无法直接取消） */
let queuedEpoch = -1;

/**
 * HoverCard 的开关走全局单例：延时与指针过渡由库负责，库的计时结束后 emit update:open，
 * 这里只决定是否真正打开/关闭，保证同一时间只有一条预览。
 * 若排队后发生过滚动（epoch 变化），丢弃这次打开请求。
 * @param open - 库请求的目标状态
 * @returns 无返回值
 */
function onPreviewOpenChange(open: boolean) {
  if (open) {
    if (!previewEnabled.value || queuedEpoch !== previewEpoch.value) return;
    activePreviewId.value = props.item.id;
    loadImagePreview();
  } else if (activePreviewId.value === props.item.id) activePreviewId.value = null;
}

/**
 * 按需加载原图预览，已加载或非图片类型跳过；失败只记日志。
 * @returns 无返回值
 */
function loadImagePreview() {
  if (!kindMeta.value.fullImagePreview || imagePreview.value) return;
  const loader = props.loadPreview;
  if (!loader) return;
  void loader(props.item.id)
    .then(url => {
      imagePreview.value = url;
    })
    .catch(e => reportError('history:imagePreview', e));
}

/**
 * 指针进入行区域：记录当前 epoch，供滚动后作废库的排队打开。
 * 延时由 HoverCardRoot 的 openDelay 负责。
 * @returns 无返回值
 */
function onTriggerEnter() {
  queuedEpoch = previewEpoch.value;
}

onUnmounted(() => {
  if (activePreviewId.value === props.item.id) activePreviewId.value = null;
  if (moreCloseTimer) clearTimeout(moreCloseTimer);
});

/**
 * 内容类型能力由注册表统一描述，新增类型无需改这里的布局分支。
 * @returns 本条目内容类型的展示与预览能力配置
 */
const kindMeta = computed(() => contentKindDefinition(props.item.kind));
/**
 * 该类型是否以缩略图为主布局。
 * @returns 内容类型是否标记为 visual
 */
const visualKind = computed(() => kindMeta.value.visual);
/**
 * 该类型是否支持分词预览。
 * @returns 内容类型是否标记为 segmentable
 */
const segmentable = computed(() => kindMeta.value.segmentable);

/**
 * 开关打开时，所有可预览类型都显示悬浮预览。
 * @returns 是否允许本条目展示悬浮预览
 */
const previewEnabled = computed(() => (props.showHoverPreview ?? true) && kindMeta.value.hoverPreview);
/**
 * 是否使用紧凑列表布局，未传入时关闭。
 * @returns 紧凑布局开关
 */
const compact = computed(() => props.compact ?? false);
/**
 * 图片尺寸的界面文案在表现层生成，领域层只存中性的宽高文本。
 * @returns 条目正文；图片类型则返回格式化后的尺寸文案
 */
const displayContent = computed(() => {
  const meta = props.item.imageMeta;
  if (!kindMeta.value.visual || !meta) return props.item.content;
  return t('history.imageSize', { width: meta.width, height: meta.height });
});
/**
 * Tailwind 只扫描源码里出现的完整类名，行数到 class 的映射必须写成静态字面量。
 */
const LINE_CLAMP_CLASSES: Record<number, string> = {
  1: 'line-clamp-1',
  2: 'line-clamp-2',
  3: 'line-clamp-3',
  4: 'line-clamp-4',
  5: 'line-clamp-5',
  6: 'line-clamp-6',
};
const moreOpen = ref(false);
/**
 * 正文截断样式：图片项单行省略，其余（含紧凑模式）按设置的行数截断。
 * 紧凑模式置顶时正文右侧让出图钉的位置（图钉占位）；更多按钮悬浮不占空间。
 * @returns 正文区的 class 列表
 */
const contentClass = computed(() => {
  if (visualKind.value) return 'truncate';
  const clamp = `${LINE_CLAMP_CLASSES[props.maxLines ?? 3] ?? 'line-clamp-3'} min-h-0`;
  if (compact.value && props.item.pinned) return `${clamp} pr-6`;
  return clamp;
});
/**
 * 菜单关闭动画时长（与 .select-content[data-state=closed] 的 110ms 对齐）。
 * 关闭后延迟复位更多按钮，避免它右移回退时把正在淡出的菜单一起带走。
 */
const MORE_CLOSE_ANIMATION_MS = 110;
/** 菜单关闭动画期间持有更多按钮的展开态；组件卸载时清除 */
let moreCloseTimer: ReturnType<typeof setTimeout> | null = null;
/**
 * 菜单开合状态：展开时立即固定按钮，关闭时等淡出动画结束再复位。
 * @param open - 菜单是否打开
 * @returns 无返回值
 */
function onMoreOpen(open: boolean) {
  if (moreCloseTimer) {
    clearTimeout(moreCloseTimer);
    moreCloseTimer = null;
  }
  if (open) {
    moreOpen.value = true;
    return;
  }
  moreCloseTimer = setTimeout(() => {
    moreOpen.value = false;
    moreCloseTimer = null;
  }, MORE_CLOSE_ANIMATION_MS);
}

// 关闭设置时立刻收起已打开的预览
watch(previewEnabled, enabled => {
  if (!enabled && activePreviewId.value === props.item.id) activePreviewId.value = null;
});

/**
 * 指针进入操作按钮区时立即关闭预览。
 * 递增 epoch 让库的待打开计时失效，避免移入按钮后预览又弹出。
 * @returns 无返回值
 */
function closePreviewNow() {
  if (activePreviewId.value === props.item.id) activePreviewId.value = null;
  previewEpoch.value++;
}

/**
 * 条目创建时间的本地化短格式，按月/日/时/分展示。
 * @returns 本地化后的时间文本
 */
const timeText = computed(() =>
  new Date(props.item.createdAt).toLocaleString(locale.value, {
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
  })
);
</script>

<template>
  <!-- 卡片：整卡点击由外层 ListboxItem 的 select 统一处理粘贴；操作按钮阻止冒泡保持各自行为 -->
  <HoverCardRoot
    :open="previewOpen"
    :open-delay="OPEN_DELAY"
    :close-delay="CLOSE_DELAY"
    @update:open="onPreviewOpenChange"
  >
    <!-- 整行作为单一触发源，Popper 以整行定位；按钮内部单独屏蔽 -->
    <HoverCardTrigger as-child @pointerenter="onTriggerEnter">
      <div
        :id="`history-item-${item.id}`"
        v-wave
        data-tauri-drag-region="false"
        role="listitem"
        :aria-current="active ? 'true' : undefined"
        :aria-posinset="position"
        :aria-setsize="total"
        :aria-label="visualKind ? displayContent : item.content"
        tabindex="-1"
        class="group relative flex cursor-pointer gap-2 rounded-lg border border-border bg-card px-2.5 transition-colors hover:bg-card-hover"
        :class="[
          compact && !visualKind ? 'py-1.5' : 'py-2',
          visualKind ? 'items-center' : 'items-start',
          active ? 'border-accent bg-card-hover' : '',
          entering ? 'history-item-enter' : '',
          leaving ? 'history-item-leave' : '',
        ]"
      >
        <!-- 图片缩略图 -->
        <img
          v-if="visualKind && item.imageMeta"
          :src="item.imageMeta.thumbnail"
          :alt="t('history.imageAlt')"
          class="shrink-0 cursor-pointer rounded-sm border border-border object-cover"
          :class="compact ? 'h-[34px] w-[34px]' : 'h-14 w-14'"
        />

        <!-- 文字区：正文 + 底部时间/按钮；图片项高度与缩略图一致 -->
        <div
          class="flex min-w-0 flex-1 flex-col"
          :class="
            visualKind ? (compact ? 'justify-start gap-0' : 'min-h-14 justify-between') : 'justify-between gap-0.5'
          "
        >
          <p class="break-words text-sm leading-[1.25] text-content" :class="contentClass">
            {{ displayContent }}
          </p>
          <!-- 底部行同样属于整行触发源，只有按钮区域单独屏蔽 -->
          <div v-if="!compact || visualKind" class="flex w-full shrink-0 flex-nowrap items-center gap-2">
            <!-- 操作按钮在左，时间靠右；阻止指针事件冒泡，避免按钮上悬浮时弹出条目预览 -->
            <div class="flex shrink-0 items-center gap-1" @pointerenter.stop="closePreviewNow" @pointermove.stop>
              <AppButton
                icon-only
                appearance="ghost"
                :aria-label="t('history.copy')"
                @pointerdown.stop
                @click.stop="emit('copy', item.id)"
              >
                <CopyIcon />
              </AppButton>
              <AppButton
                icon-only
                appearance="ghost"
                :aria-label="t('history.open')"
                @pointerdown.stop
                @click.stop="emit('open', item.id)"
              >
                <ExternalLinkIcon />
              </AppButton>
              <AppButton
                v-if="segmentable"
                icon-only
                appearance="ghost"
                :aria-label="t('history.segment')"
                @pointerdown.stop
                @click.stop="emit('segment', item.id)"
              >
                <ScissorsIcon />
              </AppButton>
              <Toggle
                :model-value="item.pinned"
                :aria-label="t(item.pinned ? 'history.unpin' : 'history.pin')"
                as-child
                @pointerdown.stop
                @click.stop
                @update:model-value="emit('togglePin', item.id)"
              >
                <AppButton
                  icon-only
                  appearance="ghost"
                  :class="
                    item.pinned ? 'bg-accent! text-canvas! hover:bg-accent!' : 'text-content-muted hover:text-accent!'
                  "
                >
                  <PinIcon />
                </AppButton>
              </Toggle>
              <AppButton
                icon-only
                appearance="ghost"
                class="hover:bg-red-500/15! hover:text-red-500!"
                :aria-label="t('history.remove')"
                @pointerdown.stop
                @click.stop="emit('remove', item.id)"
              >
                <TrashIcon />
              </AppButton>
            </div>
            <span class="ml-auto flex-none whitespace-nowrap text-[11px] leading-4 text-content-muted">{{
              timeText
            }}</span>
          </div>

          <!-- 拖拽手柄：前端隐藏入口，排序接口链路保留（composable / store.reorder / Tauri 命令） -->
          <div
            class="drag-handle hidden h-full w-4 shrink-0 cursor-grab items-center justify-center text-content-muted opacity-40 hover:opacity-100 active:cursor-grabbing"
            @click.stop
          >
            <GripVerticalIcon class="h-3.5 w-3.5" />
          </div>

          <!-- 紧凑模式：置顶标记固定在右侧，悬停时由“更多”按钮覆盖 -->
          <PinIcon
            v-if="compact && !visualKind && item.pinned"
            class="pointer-events-none absolute right-2.5 top-1/2 h-3 w-3 -translate-y-1/2 text-accent"
          />

          <!-- 紧凑模式：更多操作从右侧滑出，点击打开菜单 -->
          <DropdownMenuRoot v-if="compact && !visualKind" @update:open="onMoreOpen">
            <DropdownMenuTrigger as-child>
              <AppButton
                icon-only
                floating
                class="bg-overlay!"
                :aria-label="t('history.more')"
                :class="
                  moreOpen
                    ? 'pointer-events-auto translate-x-0 opacity-100'
                    : 'pointer-events-none translate-x-2 opacity-0 group-hover:pointer-events-auto group-hover:translate-x-0 group-hover:opacity-100 focus-visible:pointer-events-auto focus-visible:translate-x-0 focus-visible:opacity-100'
                "
                @pointerenter.stop="closePreviewNow"
                @pointerdown.stop
                @click.stop
              >
                <MoreHorizontalIcon />
              </AppButton>
            </DropdownMenuTrigger>
            <DropdownMenuPortal>
              <DropdownMenuContent
                align="end"
                :side-offset="4"
                :collision-padding="8"
                class="history-more-menu w-36 shadow-2xl"
              >
                <!-- 紧凑模式无底部时间行，菜单内补一行时间 -->
                <DropdownMenuLabel>{{ timeText }}</DropdownMenuLabel>
                <DropdownMenuSeparator />
                <DropdownMenuItem v-wave @select="emit('copy', item.id)">
                  <CopyIcon class="h-3.5 w-3.5 text-content-muted" />
                  {{ t('history.copy') }}
                </DropdownMenuItem>
                <DropdownMenuItem v-wave @select="emit('open', item.id)">
                  <ExternalLinkIcon class="h-3.5 w-3.5 text-content-muted" />
                  {{ t('history.open') }}
                </DropdownMenuItem>
                <DropdownMenuItem v-if="segmentable" v-wave @select="emit('segment', item.id)">
                  <ScissorsIcon class="h-3.5 w-3.5 text-content-muted" />
                  {{ t('history.segment') }}
                </DropdownMenuItem>
                <DropdownMenuItem v-wave @select="emit('togglePin', item.id)">
                  <PinIcon class="h-3.5 w-3.5 text-content-muted" />
                  {{ t(item.pinned ? 'history.unpin' : 'history.pin') }}
                </DropdownMenuItem>
                <DropdownMenuSeparator />
                <DropdownMenuItem
                  v-wave
                  class="text-red-500 data-[highlighted]:bg-red-500/20"
                  @select="emit('remove', item.id)"
                >
                  <TrashIcon />
                  {{ t('history.remove') }}
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenuPortal>
          </DropdownMenuRoot>
        </div>
      </div>
    </HoverCardTrigger>

    <HoverCardPortal>
      <HoverCardContent
        side="top"
        align="center"
        :side-offset="8"
        :collision-padding="12"
        class="tooltip-preview z-50 max-w-[calc(100vw-1.5rem)] rounded-lg border border-border bg-canvas px-2.5 py-2 text-xs text-content shadow-xl"
        :class="visualKind ? 'w-56' : ''"
      >
        <div v-if="visualKind" class="flex justify-center">
          <img
            :src="imagePreview ?? item.imageMeta?.thumbnail"
            :alt="t('history.imageAlt')"
            class="max-h-40 max-w-full rounded-sm object-contain"
          />
        </div>
        <AppScrollArea v-else max-height="max-h-48" class="tooltip-scroll">
          <p class="whitespace-pre-wrap break-words">{{ item.content }}</p>
        </AppScrollArea>
        <HoverCardArrow :width="10" :height="5" />
      </HoverCardContent>
    </HoverCardPortal>
  </HoverCardRoot>
</template>
