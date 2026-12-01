<script setup lang="ts">
import { useDebounceFn, useScroll } from '@vueuse/core';
import {
  ListboxContent,
  ListboxItem,
  ListboxRoot,
  ListboxVirtualizer,
  ScrollAreaRoot,
  ScrollAreaScrollbar,
  ScrollAreaThumb,
  ScrollAreaViewport,
} from '@/presentation/ui';
import { computed, nextTick, onActivated, onDeactivated, onUnmounted, ref, useTemplateRef, watch } from 'vue';
import { useI18n } from 'vue-i18n';

import ArrowUpIcon from '~icons/lucide/arrow-up';
import CopyIcon from '~icons/lucide/copy';
import InboxIcon from '~icons/lucide/inbox';
import SearchIcon from '~icons/lucide/search';
import XIcon from '~icons/lucide/x';

import AppButton from '@/presentation/components/AppButton.vue';
import AppDialog from '@/presentation/components/AppDialog.vue';
import HistoryItem from '@/presentation/components/HistoryItem.vue';
import { closeHoverPreview } from '@/presentation/composables/useHoverPreview';
import { useHistoryKeyboard } from '@/presentation/composables/useHistoryKeyboard';
import { useScrollFade } from '@/presentation/composables/useScrollFade';
import { useSegmentSelection } from '@/presentation/composables/useSegmentSelection';
import { useSortableList } from '@/presentation/composables/useSortableList';
import type { ClipboardItem, ContentKindFilter } from '@/domain/entity/clipboard-item';
import { contentKindOf, HISTORY_FILTER_OPTIONS } from '@/presentation/content/kinds';
import { useAppStore } from '@/presentation/stores/app';
import { useHistoryStore } from '@/presentation/stores/history';
import { useSettingsStore } from '@/presentation/stores/settings';
import { notify } from '@/presentation/toast';

const { t } = useI18n();
const store = useHistoryStore();
const settingsStore = useSettingsStore();
/**
 * 原图按需加载：注入给条目组件，避免条目直接依赖 store。
 * @param id - 图片条目主键
 * @returns 原图 data URL 的 Promise，非图片条目返回 null
 */
const loadImagePreviewForItem = (id: number) => store.loadImagePreview(id);
const appStore = useAppStore();
const searchInput = ref('');
/** ListboxRoot 暴露的 highlightFirstItem，供聚焦列表时把高亮交给库管理 */
const listboxRootRef = ref<{ highlightFirstItem: () => void } | null>(null);
/** ScrollAreaRoot 暴露的 viewport：真正滚动的元素，同时是 ListboxVirtualizer 的 scrollElement */
const scrollAreaRef = ref<{ viewport: HTMLElement } | null>(null);
/**
 * 真正的滚动容器，由 ScrollAreaRoot 暴露的 viewport 提供。
 * @returns 当前滚动元素，未就绪时为 null
 */
const scrollRef = computed(() => scrollAreaRef.value?.viewport ?? null);
const listRef = useTemplateRef<HTMLElement>('listRef');
const BACK_TO_TOP_THRESHOLD = 200;
// 滚动边缘羽化：viewport 元素就绪后由 useScrollFade 自动绑定（原来由 AppScrollArea 内部处理）
useScrollFade(scrollRef);

const filterOptions = HISTORY_FILTER_OPTIONS;

/** 已展示的筛选类型：仅在数据加载完成后更新，用于触发列表切换过渡 */
const displayKind = ref<ContentKindFilter>('all');

/** 分词弹窗当前展示的条目 */
const segmentItem = ref<ClipboardItem | null>(null);
/** 分词弹窗开关：由条目是否存在派生，关闭时清空选中态 */
const segmentDialogOpen = computed({
  get: () => segmentItem.value !== null,
  set: onSegmentDialogOpen,
});
/** 分词选择状态与拖动交互由 composable 统一管理 */
const { selectedSegments, reset: resetSegments, onPointerDown, onPointerEnter, onClick } = useSegmentSelection();

/** 同一 locale 的 Segmenter 复用实例，避免每次换条目都重建内部词典 */
const segmenterCache = new Map<string, Intl.Segmenter>();
/**
 * 按 locale 获取复用的分词器实例，避免换条目时重复构建内部词典。
 * @param locale - 分词所用语言标记，如 zh-CN
 * @returns 对应 locale 的 Intl.Segmenter 实例
 */
function getSegmenter(locale: string): Intl.Segmenter {
  return segmenterCache.getOrInsertComputed(locale, () => new Intl.Segmenter(locale, { granularity: 'word' }));
}

/**
 * 用浏览器内置的 Intl.Segmenter 做自动分词（中文按词切分，无需额外词典依赖）。
 * 保留标点但不计入词性，空白只作为分隔不展示。
 * @returns 当前条目的分词结果，每项含文本与是否为词标记
 */
const segments = computed(() => {
  const text = segmentItem.value?.content ?? '';
  if (!text) return [];
  if (typeof Intl.Segmenter === 'undefined')
    return text
      .split(/\s+/)
      .filter(Boolean)
      .map(part => ({ text: part, word: true }));

  // 含中文时用中文词典切分；纯外文沿用系统语言，避免 zh 规则拆散英文单词
  const locale = /[\u4e00-\u9fff]/.test(text) ? 'zh-CN' : navigator.language;
  const segmenter = getSegmenter(locale);
  return [...segmenter.segment(text)]
    .filter(seg => seg.segment.trim().length > 0)
    .map(seg => ({ text: seg.segment, word: seg.isWordLike }));
});

useSortableList({
  target: listRef,
  onReorder: ids => void store.reorder(ids),
});

// 虚拟化阈值：行数 < 30 全量渲染（sortablejs 拖拽在此分支），达到阈值切到 reka-ui 虚拟列表。
// ListboxVirtualizer 自己持有虚拟窗口，不再需要 useVirtualRows 的 measureRow/scrollToIndex。
const VIRTUAL_MIN_ROWS = 30;
const virtualEnabled = computed(() => store.items.length >= VIRTUAL_MIN_ROWS);
/** 虚拟列表当前条目顺序，用于区分分页追加与置顶/重排 */
const virtualIds = computed(() => store.items.map(item => item.id));

/**
 * 虚拟行高估值：以默认行数为基准，正文行数变化时按每行高度修正。
 * 图片项走固定缩略图；紧凑模式正文同样按设置行数截断，只是行高更紧凑。
 * reka-ui 的 Virtualizer 用索引回调，故按 index 取值。
 * 估值含行间距，与虚拟分支给 ListboxItem 补的 paddingBottom 保持一致。
 * @param index - 行在 items 中的下标
 * @returns 该行的估计高度（px）
 */
const estimateRowSize = (index: number): number => {
  const item = store.items[index];
  if (!item) return 40;
  const kind = contentKindOf(item);
  // 行间距由虚拟项的 paddingBottom 承担；末行不需要额外下边距
  const gap = index === store.items.length - 1 ? 0 : settingsStore.listGap;
  if (kind.visual) return (settingsStore.compactList ? 56 : kind.rowHeight) + gap;
  // 正文行高 17.5px（leading 1.25 × 14px）；紧凑模式只有正文，非紧凑再加底部操作行
  if (settingsStore.compactList) return 14 + settingsStore.contentMaxLines * 17.5 + gap;
  return kind.rowHeight + (settingsStore.contentMaxLines - 3) * 17.5 + gap;
};

/**
 * 挂载后把行的真实高度交给 tanstack 虚拟器。
 * reka-ui 的虚拟列表只按估值定位，短文本行、图片行与估值不一致时会留下多余间距；
 * 行间距由 ListboxItem 的 paddingBottom 承担，使 TanStack 内置 ResizeObserver
 * 测得的 border-box 高度与虚拟行尺寸一致，避免手动测量值被覆盖后卡片重叠。
 * @param rowRef - ListboxItem 的组件实例（取其根元素）或 DOM 节点
 * @param virtualizer - reka-ui 插槽暴露的 tanstack 虚拟器实例
 * @param index - 行在 items 中的下标
 * @returns 无返回值
 */
/** 虚拟器实例由行 ref 回调提供，用于在顺序/布局变化时清除高度缓存 */
let activeVirtualizer: {
  measure: () => void;
  resizeItem: (index: number, size: number) => void;
} | null = null;

function measureVirtualRow(
  rowRef: unknown,
  virtualizer: { measure: () => void; resizeItem: (index: number, size: number) => void },
  index: number
) {
  activeVirtualizer = virtualizer;
  const node = (rowRef as { $el?: unknown } | null)?.$el ?? rowRef;
  if (!(node instanceof HTMLElement)) return;
  /** 节点可能还没插入文档（挂载期 ref 早于父级插入），此时留到下一帧再量 */
  const measure = () => {
    if (!node.isConnected) return;
    virtualizer.resizeItem(index, node.getBoundingClientRect().height);
  };
  if (node.isConnected) measure();
  else requestAnimationFrame(measure);
}

// 置顶、重排或筛选会改变同一索引对应的条目，旧的按索引测量缓存会让卡片重叠；
// 分页只是在末尾追加，已有索引不变，无需清缓存。
watch(virtualIds, (ids, previous) => {
  const appendedOnly = previous.length < ids.length && previous.every((id, index) => id === ids[index]);
  const trimmedOnly = ids.length < previous.length && ids.every((id, index) => id === previous[index]);
  if (!appendedOnly && !trimmedOnly) activeVirtualizer?.measure();
});

// 布局设置改变会影响未渲染行的估值，一并清除测量缓存。
watch(
  () => [settingsStore.compactList, settingsStore.contentMaxLines, settingsStore.listGap],
  () => activeVirtualizer?.measure()
);

/**
 * 打字跳转用的行文本；正文前 200 字足够区分条目，避免整段超长文本进入匹配。
 * @param item - 条目
 * @returns 参与 typeahead 的文本
 */
const typeAheadText = (item: ClipboardItem): string => item.content.slice(0, 200).toLowerCase();

/** 当前高亮行的条目 id，由 Listbox 的 highlight/leave 事件维护（-1 表示无高亮） */
const activeId = ref(-1);
/** 用户开始用键盘导航后才显示活动项描边，避免自动聚焦第一行时像被选中 */
const keyboardNavigating = ref(false);
/**
 * 当前高亮行对应的条目。
 * @returns 高亮条目，无高亮时为 null
 */
const activeItem = computed(() => store.items.find(item => item.id === activeId.value) ?? null);
/**
 * 供屏幕阅读器朗读的当前活动项说明。
 * @returns 含位置、总数与截断内容的提示文本，未导航时为空串
 */
const activeAnnouncement = computed(() => {
  const item = activeItem.value;
  if (!item || !keyboardNavigating.value) return '';
  const text = item.content.length > 80 ? `${item.content.slice(0, 80)}…` : item.content;
  return t('history.activeItem', {
    position: store.items.findIndex(entry => entry.id === item.id) + 1,
    total: store.items.length,
    content: text,
  });
});

/**
 * Listbox 高亮变化回调：同步当前条目 id，供描边、播报与自定义键使用。
 * @param item - reka-ui highlight 事件携带的 collection item，value 为传入的条目 id
 * @returns 无返回值
 */
function onHighlight(item: { value?: unknown } | null) {
  const value = item?.value;
  if (typeof value === 'number') activeId.value = value;
}

/**
 * 条目被选中（指针点击或 Enter 由 reka-ui 统一触发）时执行粘贴。
 * 退场中的条目需要屏蔽：reka 的 disabled 只拦内部状态更新，select 事件仍会发出。
 * @param event - reka-ui 的 listbox.select 自定义事件，条目 id 在 detail.value
 * @returns 无返回值
 */
function onItemSelect(event: CustomEvent<{ value?: unknown }>) {
  const id = event?.detail?.value;
  if (typeof id !== 'number' || store.leavingIds.has(id)) return;
  keyboardNavigating.value = true;
  void store.paste(id);
}

/**
 * 列表失焦时清掉高亮态，隐藏描边。
 * @returns 无返回值
 */
function onListboxLeave() {
  keyboardNavigating.value = false;
  activeId.value = -1;
}

watch(
  () => store.items.map(item => item.id),
  ids => {
    if (activeId.value >= 0 && !ids.includes(activeId.value)) activeId.value = -1;
  }
);

watch(
  () => [store.keyword, store.kind] as const,
  () => {
    activeId.value = -1;
  }
);

/**
 * 防抖搜索入口：关键词变化 200ms 后才回第一页重新查询。
 * @param value - 输入框中的最新关键词
 * @returns 无返回值
 */
const debouncedSearch = useDebounceFn((value: string) => {
  void store.search(value);
}, 200);

/**
 * 搜索框输入时把当前值交给防抖搜索。
 * @returns 无返回值
 */
function onSearchInput() {
  void debouncedSearch(searchInput.value);
}

/**
 * 清空搜索：取消待执行的防抖搜索并立即回查全部。
 * @returns 无返回值
 */
function clearSearch() {
  // 取消尚未落地的防抖搜索，避免清空后又被旧输入覆盖
  debouncedSearch.cancel();
  searchInput.value = '';
  void store.search('');
}

/** 搜索框与列表的键盘处理器统一由 composable 管理 */
const { onSearchKeydown, onListKeydown } = useHistoryKeyboard({
  items: () => store.items,
  hasKeyword: () => store.keyword.length > 0,
  hasSearchInput: () => searchInput.value.length > 0,
  activeId,
  keyboardNavigating,
  focusList,
  clearSearch,
  paste: id => void store.paste(id),
  remove: id => void store.remove(id),
});

// 搜索栏隐藏时同时清空筛选，避免列表被不可见的条件继续限制
watch(
  () => settingsStore.showSearchBar,
  visible => {
    if (!visible) clearSearch();
  }
);

// 底栏隐藏时回到“全部”，避免筛选条件不可见
watch(
  () => settingsStore.showBottomBar,
  visible => {
    if (!visible && store.kind !== 'all') void changeKind('all');
  }
);

/**
 * 切换内容类型筛选并重置活动行、回到列表顶部。
 * @param kind - 目标内容类型筛选值
 * @returns 无返回值（同值时直接返回）
 */
async function changeKind(kind: ContentKindFilter) {
  if (kind === store.kind) return;
  await store.setKind(kind);
  activeId.value = -1;
  // 数据就绪后再切换 key，让 Transition 用新内容做入场动画
  displayKind.value = kind;
  scrollRef.value?.scrollTo({ top: 0 });
  appStore.backToTopEnabled = false;
}

/**
 * 搜索框按 ↓ 进入列表：reka-ui 的 ListboxContent 接管焦点与高亮。
 * 键盘用户不必再 Tab 一轮。
 * @returns 无返回值（列表为空时直接返回）
 */
function focusList() {
  if (store.items.length === 0) return;
  keyboardNavigating.value = true;
  scrollRef.value?.focus();
  // 高亮交给库：highlight 事件会经 onHighlight 回写 activeId
  listboxRootRef.value?.highlightFirstItem();
}

/**
 * 打开分词弹窗：按 id 取条目并重置选中片段。
 * @param id - 要分词的条目主键
 * @returns 无返回值（未找到条目时不打开）
 */
function openSegment(id: number) {
  segmentItem.value = store.items.find(item => item.id === id) ?? null;
  resetSegments();
}

/**
 * 分词弹窗开关变化时，关闭时清空当前条目与选中态。
 * @param open - 弹窗是否打开
 * @returns 无返回值
 */
function onSegmentDialogOpen(open: boolean) {
  if (!open) segmentItem.value = null;
}

/**
 * 复制分词结果：有选中项时只复制选中词，否则复制全部分词。
 * @returns 无返回值（无文本可复制时直接返回）
 */
async function copySegments() {
  // 有选中项就只复制选中的词；没选中时复制全部分词结果
  const picked =
    selectedSegments.value.size > 0
      ? [...selectedSegments.value].toSorted((a, b) => a - b)
      : segments.value.map((_, index) => index);
  const text = picked
    .map(index => segments.value[index]?.text ?? '')
    .filter(Boolean)
    .join('');
  if (!text) return;
  try {
    await store.copyText(text);
    notify('toast.segmentCopied');
  } catch {
    notify('toast.copyFailed', 'error');
  }
}

/**
 * 滚动位置由 VueUse 接管：y 驱动回到顶部按钮，arrivedState.bottom 驱动触底翻页。
 * offset.bottom=120 对应原来的“距底 120px 触发加载更多”。
 */
const { y: scrollY, arrivedState } = useScroll(scrollRef, {
  offset: { bottom: 120 },
  onScroll: () => {
    // 滚动一发生就关闭悬浮预览
    closeHoverPreview();
    appStore.backToTopEnabled = scrollY.value > BACK_TO_TOP_THRESHOLD;
    if (arrivedState.bottom && store.hasMore && !store.loadingMore) void store.loadMore();
  },
});

/**
 * 激活历史页：注册返回顶部并恢复订阅；首次挂载与 KeepAlive 切回时都会触发。
 * 首次额外把焦点交给列表（搜索框不抢占），切回时由路由的 main-content 聚焦统一处理。
 * @returns 无返回值（异步完成激活）
 */
let firstActivate = true;
/** 失活时记下的滚动位置，切回后恢复（虚拟列表重建会把它归零） */
let savedScrollTop = 0;
onActivated(async () => {
  appStore.registerBackToTop(() => scrollRef.value?.scrollTo({ top: 0, behavior: 'smooth' }));
  await store.activate();
  await nextTick();
  if (firstActivate) {
    firstActivate = false;
    // 搜索框不自动抢占焦点；焦点交给 ListboxContent，方向键导航由 reka-ui 接管
    scrollRef.value?.focus();
  } else if (savedScrollTop > 0) {
    // 虚拟列表重建后需等布局稳定再滚，否则 scrollHeight 不足会滚不到位
    const target = savedScrollTop;
    savedScrollTop = 0;
    requestAnimationFrame(() => {
      scrollRef.value?.scrollTo({ top: target });
      appStore.backToTopEnabled = target > BACK_TO_TOP_THRESHOLD;
    });
  }
});

/** 失活历史页：缓存切走时停掉返回顶部并标记订阅脏数据；真正卸载时由 onUnmounted 兜底 */
function deactivateHistory() {
  savedScrollTop = scrollRef.value?.scrollTop ?? scrollY.value;
  appStore.registerBackToTop(null);
  appStore.backToTopEnabled = false;
  store.deactivate();
}

onDeactivated(deactivateHistory);
onUnmounted(deactivateHistory);
</script>

<template>
  <div class="flex min-h-0 flex-1 flex-col">
    <h1 class="sr-only">{{ t('history.title') }}</h1>
    <p id="history-keyboard-help" class="sr-only">{{ t('history.keyboardHelp') }}</p>
    <p class="sr-only" aria-live="polite" aria-atomic="true">{{ activeAnnouncement }}</p>
    <!-- 搜索框 -->
    <div v-if="settingsStore.showSearchBar" class="shrink-0 px-3 pb-2">
      <label class="flex items-center gap-2 rounded-lg bg-card px-2.5 py-1.5">
        <SearchIcon class="h-4 w-4 shrink-0 text-content-muted" aria-hidden="true" />
        <span class="sr-only">{{ t('history.searchLabel') }}</span>
        <input
          v-model="searchInput"
          type="text"
          autocomplete="off"
          spellcheck="false"
          :placeholder="t('history.searchPlaceholder', { total: store.total })"
          class="min-w-0 flex-1 bg-transparent text-sm text-content outline-hidden placeholder:text-content-muted"
          @input="onSearchInput"
          @keydown="onSearchKeydown"
        />
        <AppButton v-if="searchInput.length > 0" icon-only :aria-label="t('history.clearSearch')" @click="clearSearch">
          <XIcon class="h-3.5 w-3.5" />
        </AppButton>
      </label>
    </div>

    <!-- 加载/操作错误：横幅常驻，避免错误只写进不可见的 ref -->
    <div
      v-if="store.error"
      role="alert"
      class="mx-3 mb-2 flex shrink-0 items-center gap-2 rounded-lg bg-surface px-2.5 py-1.5 text-xs text-content"
    >
      <span class="min-w-0 flex-1">{{ t('history.loadFailed') }}</span>
      <AppButton appearance="text" tone="accent" @click="store.load()">{{ t('history.retry') }}</AppButton>
      <AppButton icon-only :aria-label="t('history.dismissError')" @click="store.clearError()">
        <XIcon class="h-3.5 w-3.5" />
      </AppButton>
    </div>

    <!--
      列表框：方向键/Home/End/Enter/打字跳转/焦点轮转全部交给 reka-ui Listbox。
      自定义业务键（Ctrl+数字/Delete/Escape/PageUp·PageDown）在 capture 阶段处理，
      避免与库内置的按键意图冲突。
    -->
    <ListboxRoot
      ref="listboxRootRef"
      class="flex min-h-0 flex-1 flex-col"
      @highlight="onHighlight"
      @leave="onListboxLeave"
      @keydown.capture="onListKeydown"
    >
      <Transition name="list-fade" mode="out-in">
        <div
          v-if="store.items.length === 0 && !store.loading"
          key="empty"
          role="status"
          class="flex min-h-0 flex-1 flex-col items-center justify-center gap-2 px-3 text-content-muted"
        >
          <InboxIcon class="h-8 w-8 opacity-40" />
          <p class="text-sm">
            {{ t(store.keyword ? 'history.noMatch' : 'history.empty') }}
          </p>
        </div>

        <!--
          滚动容器恢复为 reka-ui ScrollArea：viewport 提供真正的滚动 div 与覆盖式自绘滚动条。
          ListboxContent / ScrollAreaViewport 都用 as-child，使两层 wrapper 不产生额外 DOM；
          这样 ListboxVirtualizer 的父元素就是 viewport 滚动 div（useParentElement 取它作 scrollElement）。
        -->
        <ScrollAreaRoot v-else ref="scrollAreaRef" key="list" type="hover" class="min-h-0 flex-1">
          <ListboxContent
            as-child
            :aria-label="t('history.listLabel')"
            aria-describedby="history-keyboard-help"
            aria-keyshortcuts="ArrowUp ArrowDown Home End Enter Delete"
            :aria-busy="store.loading"
          >
            <ScrollAreaViewport
              as-child
              class="history-viewport relative h-full w-full outline-hidden"
              :style="{ paddingBottom: `var(--list-padding)` }"
            >
              <!-- 虚拟化分支：reka-ui 的虚拟列表按索引估值，自行维护绝对定位窗口 -->
              <ListboxVirtualizer
                v-if="virtualEnabled"
                :options="store.items"
                :estimate-size="estimateRowSize"
                :text-content="typeAheadText"
                :overscan="6"
              >
                <template #default="{ option, virtualizer, virtualItem }">
                  <ListboxItem
                    :ref="el => measureVirtualRow(el, virtualizer, virtualItem.index)"
                    :value="option.id"
                    :data-id="option.id"
                    :disabled="store.leavingIds.has(option.id)"
                    class="w-full"
                    :style="{
                      paddingInline: 'var(--list-padding)',
                      paddingBottom:
                        virtualItem.index === store.items.length - 1 ? '0px' : `${settingsStore.listGap}px`,
                    }"
                    @select="onItemSelect"
                  >
                    <HistoryItem
                      :item="option"
                      :entering="store.enteringIds.has(option.id)"
                      :leaving="store.leavingIds.has(option.id)"
                      :compact="settingsStore.compactList"
                      :max-lines="settingsStore.contentMaxLines"
                      :show-hover-preview="settingsStore.showHoverPreview"
                      :load-preview="loadImagePreviewForItem"
                      :active="keyboardNavigating && activeId === option.id"
                      :position="store.items.findIndex(entry => entry.id === option.id) + 1"
                      :total="store.items.length"
                      @copy="store.copy"
                      @open="store.open"
                      @toggle-pin="store.togglePin"
                      @remove="store.remove"
                      @segment="openSegment"
                    />
                  </ListboxItem>
                </template>
              </ListboxVirtualizer>

              <!-- 全量分支：行数未达阈值（sortablejs 提供拖拽排序，animation 由它统一处理） -->
              <div
                v-else
                ref="listRef"
                class="relative flex flex-col"
                :style="{ rowGap: `${settingsStore.listGap}px`, paddingInline: `var(--list-padding)` }"
              >
                <ListboxItem
                  v-for="(item, index) in store.items"
                  :key="item.id"
                  :value="item.id"
                  :data-id="item.id"
                  :disabled="store.leavingIds.has(item.id)"
                  class="w-full"
                  @select="onItemSelect"
                >
                  <HistoryItem
                    :item
                    :entering="store.enteringIds.has(item.id)"
                    :leaving="store.leavingIds.has(item.id)"
                    :compact="settingsStore.compactList"
                    :max-lines="settingsStore.contentMaxLines"
                    :show-hover-preview="settingsStore.showHoverPreview"
                    :load-preview="loadImagePreviewForItem"
                    :active="keyboardNavigating && activeId === item.id"
                    :position="index + 1"
                    :total="store.items.length"
                    @copy="store.copy"
                    @open="store.open"
                    @toggle-pin="store.togglePin"
                    @remove="store.remove"
                    @segment="openSegment"
                  />
                </ListboxItem>
              </div>
            </ScrollAreaViewport>
          </ListboxContent>
          <ScrollAreaScrollbar orientation="vertical" class="reka-scrollbar">
            <ScrollAreaThumb class="reka-thumb" />
          </ScrollAreaScrollbar>
        </ScrollAreaRoot>
      </Transition>
    </ListboxRoot>

    <!-- 底栏：类型筛选 + 回到顶部 -->
    <footer
      v-if="settingsStore.showBottomBar"
      class="flex shrink-0 items-center gap-2 border-t border-border/60 px-3 py-1.5"
    >
      <div role="group" :aria-label="t('history.filterLabel')" class="flex items-center gap-1">
        <AppButton
          v-for="option in filterOptions"
          :key="option.value"
          appearance="text"
          size="xs"
          :tone="store.kind === option.value ? 'accent' : 'neutral'"
          :class="store.kind === option.value ? 'bg-accent/15' : undefined"
          :aria-pressed="store.kind === option.value"
          @click="changeKind(option.value)"
        >
          {{ t(option.labelKey) }}
        </AppButton>
      </div>
      <AppButton
        icon-only
        size="md"
        :aria-label="t('titlebar.backToTop')"
        :disabled="!appStore.backToTopEnabled"
        class="ml-auto h-full aspect-square disabled:text-content-muted/40 disabled:hover:bg-surface"
        @click="appStore.triggerBackToTop()"
      >
        <ArrowUpIcon />
      </AppButton>
    </footer>

    <!-- 分词弹窗：把条目内容按词切分后逐段展示 -->
    <AppDialog
      v-model:open="segmentDialogOpen"
      :title="t('history.segmentTitle', { total: segments.length })"
      width-class="w-[min(28rem,calc(100vw-1.5rem))]"
      body-height="h-64 max-h-[55vh]"
      hide-close
    >
      <template #header-extra>
        <AppButton appearance="soft" tone="neutral" @click="copySegments">
          <CopyIcon />
          <span>{{
            selectedSegments.size > 0
              ? t('history.copySelected', { count: selectedSegments.size })
              : t('history.copyAll')
          }}</span>
        </AppButton>
      </template>
      <div class="flex flex-wrap content-start gap-1.5 select-none" @dragstart.prevent>
        <AppButton
          v-for="(seg, index) in segments"
          :key="index"
          appearance="soft"
          size="xs"
          class="border"
          :class="[
            selectedSegments.has(index)
              ? 'border-accent! bg-accent/15! text-accent! hover:bg-accent/25!'
              : seg.word
                ? 'border-border! bg-control! text-content! hover:bg-surface-hover!'
                : 'border-border! bg-control! text-content-muted! hover:bg-surface-hover!',
          ]"
          @pointerdown="onPointerDown(index, $event)"
          @pointerenter="onPointerEnter(index)"
          @click="onClick(index)"
        >
          {{ seg.text }}
        </AppButton>
      </div>
    </AppDialog>
  </div>
</template>
