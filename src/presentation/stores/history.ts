import { useDebounceFn } from '@vueuse/core';
import { defineStore } from 'pinia';
import { ref } from 'vue';

import { clipboardUseCases } from '@/composition/bootstrap';
import type { ClipboardItem, ContentKindFilter } from '@/domain/entity/clipboard-item';
import { reportError } from '@/presentation/error-report';
import { logDebug } from '@/presentation/logger';
import { notify } from '@/presentation/toast';

const PAGE_SIZE = 40;
/** 刷新时最多回填的条数，与后端分页 limit 上限保持一致 */
const MAX_KEEP_LOADED = 500;
/** 条目出入场动画时长（毫秒），与 tailwind.css 的 history-item-* 动画保持一致 */
const ITEM_ANIMATION_MS = 200;
/** 原图预览缓存条数上限 */
const IMAGE_PREVIEW_LIMIT = 24;
/** 原图预览缓存字符数上限（data URL 为 ASCII，字符数约等于字节数） */
const IMAGE_PREVIEW_CHARS = 24 * 1024 * 1024;

// UI 状态层：只编排 application 用例，管理分页状态。
export const useHistoryStore = defineStore('history', () => {
  const items = ref<ClipboardItem[]>([]);
  /**
   * 正在播放入场/退场动画的条目 id 集合。
   * 视图层按 id 加动画 class；动画结束或条目真正移除后清掉标记。
   * 不用 TransitionGroup：虚拟化分支的行是复用 DOM + transform 定位，FLIP 会与虚拟定位打架。
   */
  const enteringIds = ref<Set<number>>(new Set());
  const leavingIds = ref<Set<number>>(new Set());
  const loading = ref(false);
  const loadingMore = ref(false);
  const error = ref<string | null>(null);
  const keyword = ref('');
  const kind = ref<ContentKindFilter>('all');
  const total = ref(0);
  const hasMore = ref(true);
  /** 已加载 id 常驻集合，翻页去重从每次 O(n) 重建降为 O(1) 查询 */
  const loadedIds = new Set<number>();
  /** 悬浮预览按需加载的原图 data URL 缓存；Map 插入顺序即 LRU 顺序 */
  const imagePreviewCache = new Map<number, string>();
  let imagePreviewChars = 0;
  /** 是否已完成过首屏加载，返回历史页时可跳过无意义的重复查询 */
  let loadedOnce = false;
  /** 非历史页期间是否收到过剪贴板变化，回到页面时需要刷新 */
  let historyDirty = false;
  /** 历史页当前是否处于激活状态 */
  let viewActive = false;
  /** 剪贴板订阅是否已建立 */
  let watching = false;

  /**
   * 读取预览缓存并把命中项移到队尾。
   * @param id - 图片条目主键
   * @returns 命中时返回 data URL，否则 undefined
   */
  function readPreviewCache(id: number): string | undefined {
    const url = imagePreviewCache.get(id);
    if (url === undefined) return undefined;
    imagePreviewCache.delete(id);
    imagePreviewCache.set(id, url);
    return url;
  }

  /**
   * 写入预览缓存，超出条数或体积上限时淘汰最久未使用项。
   * @param id - 图片条目主键
   * @param url - 原图 data URL
   * @returns 无返回值
   */
  function writePreviewCache(id: number, url: string) {
    const previous = imagePreviewCache.get(id);
    if (previous !== undefined) {
      imagePreviewCache.delete(id);
      imagePreviewChars -= previous.length;
    }
    imagePreviewCache.set(id, url);
    imagePreviewChars += url.length;
    while (imagePreviewCache.size > IMAGE_PREVIEW_LIMIT || imagePreviewChars > IMAGE_PREVIEW_CHARS) {
      const oldest = imagePreviewCache.keys().next().value;
      if (oldest === undefined) break;
      const evicted = imagePreviewCache.get(oldest);
      imagePreviewCache.delete(oldest);
      imagePreviewChars -= evicted?.length ?? 0;
    }
  }

  /**
   * 删除指定条目的预览缓存。
   * @param id - 图片条目主键
   * @returns 无返回值
   */
  function evictPreviewCache(id: number) {
    const cached = imagePreviewCache.get(id);
    if (cached === undefined) return;
    imagePreviewCache.delete(id);
    imagePreviewChars -= cached.length;
  }

  /**
   * 剪贴板事件防抖刷新：历史页激活时直接刷新，否则只标记脏数据，回到页面再拉取。
   * 传 animate=true，让本次新捕获的条目播放入场动画。
   * @returns 无返回值（触发 debounce 后的刷新或失效标记）
   */
  const refresh = useDebounceFn(() => {
    if (!viewActive) {
      historyDirty = true;
      return;
    }
    void load(true);
  }, 250);

  /**
   * 统一错误出口：列表错误显示在页面横幅，操作错误额外弹 toast。
   * @param context - 出错的操作上下文，用于错误上报定位
   * @param e - 原始异常对象
   * @param notifyUser - 是否额外弹出 toast 通知用户
   * @returns 无返回值
   */
  function fail(context: string, e: unknown, notifyUser: boolean) {
    error.value = String(e);
    reportError(`history:${context}`, e);
    if (notifyUser) notify('toast.operationFailed', 'error');
  }

  /**
   * 首屏加载：同时取第一页与总数，翻页时不再重复统计。
   * 剪贴板事件刷新时按已加载条数回填，避免列表突然缩回顶部。
   * @param animate - 是否给本次新出现的条目播放入场动画（仅剪贴板事件刷新时为 true）
   * @returns 无返回值（异步完成或内部兜底错误）
   */
  async function load(animate = false) {
    loading.value = true;
    error.value = null;
    try {
      const reloadLimit =
        animate && items.value.length > PAGE_SIZE ? Math.min(items.value.length, MAX_KEEP_LOADED) : PAGE_SIZE;
      // 首屏同时取总数与第一页；翻页只取条目，不再重复统计
      const [page, count] = await Promise.all([
        clipboardUseCases.listPage(keyword.value, kind.value, 0, reloadLimit),
        clipboardUseCases.count(keyword.value, kind.value),
      ]);
      // 标记本次真正新增的 id：此前未加载过、且不在退场中的条目
      if (animate) {
        const fresh = new Set(page.filter(item => !loadedIds.has(item.id)).map(item => item.id));
        if (fresh.size > 0) {
          enteringIds.value = new Set([...enteringIds.value, ...fresh]);
          clearMarkersLater(enteringIds, fresh);
        }
      }
      items.value = page;
      loadedIds.clear();
      for (const item of page) loadedIds.add(item.id);
      total.value = count;
      hasMore.value = page.length < count;
      loadedOnce = true;
      historyDirty = false;
      logDebug('history:load', {
        count: page.length,
        total: count,
        kind: kind.value,
        hasKeyword: keyword.value.length > 0,
      });
    } catch (e) {
      fail('load', e, false);
    } finally {
      loading.value = false;
    }
  }

  /**
   * 动画结束后清掉指定 id 的标记，让 DOM 上的动画 class 可以移除。
   * 用一次性定时器而非 useTimeoutFn：标记集合是短生命周期的 UI 状态，无需取消语义。
   * @param target - 要清理的标记集合
   * @param ids - 本次要移除的 id 集合
   * @returns 无返回值
   */
  function clearMarkersLater(target: ReturnType<typeof ref<Set<number>>>, ids: Set<number>) {
    setTimeout(() => {
      const next = new Set(target.value);
      for (const id of ids) next.delete(id);
      target.value = next;
    }, ITEM_ANIMATION_MS + 40);
  }

  /**
   * 追加下一页；常驻 id 集合去重，防止并发事件把同一行追加两次。
   * @returns 无返回值（无更多数据或正在加载时直接返回）
   */
  async function loadMore() {
    if (!hasMore.value || loadingMore.value || loading.value) return;
    loadingMore.value = true;
    const before = items.value.length;
    try {
      const page = await clipboardUseCases.listPage(keyword.value, kind.value, items.value.length, PAGE_SIZE);
      // 去重追加，避免并发事件导致重复
      for (const item of page) {
        if (loadedIds.has(item.id)) continue;
        loadedIds.add(item.id);
        items.value.push(item);
      }
      hasMore.value = items.value.length < total.value;
      logDebug('history:loadMore', { appended: items.value.length - before, total: total.value });
    } catch (e) {
      fail('loadMore', e, false);
    } finally {
      loadingMore.value = false;
    }
  }

  /**
   * 关键词变化后回第一页重新查询。
   * @param value - 新的搜索关键词，空串表示不过滤
   * @returns 无返回值（异步完成加载）
   */
  async function search(value: string) {
    logDebug('history:search', { hasKeyword: value.length > 0 });
    keyword.value = value;
    await load();
  }

  /**
   * 切换内容类型筛选：与关键词正交，共用同一条分页查询链路。
   * @param value - 目标内容类型筛选值，all 表示全部类型
   * @returns 无返回值（同值时直接返回）
   */
  async function setKind(value: ContentKindFilter) {
    if (kind.value === value) return;
    logDebug('history:kind', { kind: value });
    kind.value = value;
    await load();
  }

  /**
   * 复制条目到剪贴板并提示成功。
   * @param id - 要复制的条目主键
   * @returns 无返回值（失败内部兜底并提示）
   */
  async function copy(id: number) {
    try {
      await clipboardUseCases.copyItem(id);
      logDebug('history:copy', { id });
      notify('toast.copied');
    } catch (e) {
      fail('copy', e, true);
    }
  }

  /**
   * 点击条目：写回剪贴板并直接粘贴到此前的前台窗口。
   * @param id - 要粘贴的条目主键
   * @returns 无返回值（失败内部兜底并提示）
   */
  async function paste(id: number) {
    try {
      // 窗口通常会在粘贴时隐藏，无需 toast 反馈
      await clipboardUseCases.pasteItem(id);
      logDebug('history:paste', { id });
    } catch (e) {
      fail('paste', e, true);
    }
  }

  /**
   * 把任意文本写入剪贴板（分词结果等派生内容）；失败由调用方提示。
   * @param text - 要写入剪贴板的文本内容
   * @returns 无返回值（失败时向上抛出以便调用方提示）
   */
  async function copyText(text: string) {
    try {
      await clipboardUseCases.copyText(text);
      logDebug('history:copyText', { length: text.length });
    } catch (e) {
      fail('copyText', e, false);
      throw e;
    }
  }

  /**
   * 用系统默认应用打开条目关联的链接或文件。
   * @param id - 要打开的条目主键
   * @returns 无返回值（失败内部兜底并提示）
   */
  async function open(id: number) {
    try {
      await clipboardUseCases.openItem(id);
      logDebug('history:open', { id });
    } catch (e) {
      fail('open', e, true);
    }
  }

  /**
   * 悬浮放大用：首次请求时加载原图，后续直接命中缓存。
   * @param id - 图片条目主键
   * @returns 原图 data URL；非图片条目或未取到时为 null
   */
  async function loadImagePreview(id: number): Promise<string | null> {
    const cached = readPreviewCache(id);
    if (cached) {
      logDebug('history:previewCacheHit', { id });
      return cached;
    }
    const url = await clipboardUseCases.getImageDataUrl(id);
    if (url) writePreviewCache(id, url);
    logDebug('history:previewLoaded', { id, found: Boolean(url) });
    return url;
  }

  /**
   * 切换置顶后重新加载，让列表顺序立即反映新状态。
   * @param id - 要切换置顶状态的条目主键
   * @returns 无返回值（失败内部兜底并提示）
   */
  async function togglePin(id: number) {
    const wasPinned = items.value.find(item => item.id === id)?.pinned ?? false;
    try {
      await clipboardUseCases.togglePin(id);
      logDebug('history:pin', { id, pinned: !wasPinned });
      notify(wasPinned ? 'toast.unpinned' : 'toast.pinned');
      // 置顶改变排序，但保留已加载页数，避免列表缩回第一页
      await load(true);
    } catch (e) {
      fail('togglePin', e, true);
    }
  }

  /**
   * 后端删除成功后同步本地列表与计数。
   * @param id - 要删除的条目主键
   * @returns 无返回值（失败内部兜底并提示）
   */
  async function remove(id: number) {
    // 退场动画期间重复点击不重复删除
    if (leavingIds.value.has(id)) return;
    try {
      await clipboardUseCases.deleteItem(id);
      evictPreviewCache(id);
      // 先标记退场，让视图层播放动画；动画结束后才从数组移除，避免行瞬间消失
      leavingIds.value = new Set([...leavingIds.value, id]);
      logDebug('history:remove', { id });
      notify('toast.deleted');
      setTimeout(() => {
        items.value = items.value.filter(item => item.id !== id);
        loadedIds.delete(id);
        total.value = Math.max(0, total.value - 1);
        const next = new Set(leavingIds.value);
        next.delete(id);
        leavingIds.value = next;
      }, ITEM_ANIMATION_MS);
    } catch (e) {
      fail('remove', e, true);
    }
  }

  /**
   * 拖拽重排：乐观更新当前列表，失败则回滚。
   * @param orderedIds - 重排后的条目主键顺序
   * @returns 无返回值（失败时回滚列表并提示）
   */
  async function reorder(orderedIds: number[]) {
    const previous = [...items.value];
    const byId = new Map(previous.map(item => [item.id, item]));
    items.value = orderedIds
      .map(id => byId.get(id))
      .filter((item): item is (typeof previous)[number] => item !== undefined);
    try {
      await clipboardUseCases.reorder(orderedIds);
      logDebug('history:reorder', { count: orderedIds.length });
    } catch (e) {
      items.value = previous;
      fail('reorder', e, true);
    }
  }

  /**
   * 清空历史；返回 false 表示失败（调用方据此决定是否关闭确认框）。
   * @returns 清空是否成功，false 表示失败
   */
  async function clear(): Promise<boolean> {
    try {
      await clipboardUseCases.clearHistory();
      logDebug('history:clear');
      await load();
      imagePreviewCache.clear();
      imagePreviewChars = 0;
      return error.value === null;
    } catch (e) {
      fail('clear', e, true);
      return false;
    }
  }

  /**
   * 建立剪贴板订阅；只建立一次，离开历史页后仍继续监听并把变化记为脏数据。
   * @returns 无返回值（异步完成订阅）
   */
  async function startWatching() {
    if (watching) return;
    watching = true;
    logDebug('history:subscribe');
    try {
      await clipboardUseCases.subscribe(() => refresh());
    } catch (e) {
      watching = false;
      fail('subscribe', e, false);
    }
  }

  /**
   * 历史页激活：首次进入加载首屏；已有数据时先展示缓存，有变化再后台刷新。
   * @returns 无返回值（异步完成）
   */
  async function activate() {
    viewActive = true;
    await startWatching();
    if (!loadedOnce) {
      await load();
      return;
    }
    if (historyDirty) {
      historyDirty = false;
      void load(true);
    }
  }

  /**
   * 历史页失活：期间的变化只标记脏数据，回到页面时再刷新。
   * @returns 无返回值
   */
  function deactivate() {
    viewActive = false;
  }

  /**
   * 主动标记历史数据已变化（如保留条数调整导致裁剪），回到页面时强制刷新。
   * @returns 无返回值
   */
  function markDirty() {
    historyDirty = true;
  }

  /**
   * 清除页面横幅上的错误提示。
   * @returns 无返回值
   */
  function clearError() {
    error.value = null;
  }

  return {
    items,
    enteringIds,
    leavingIds,
    loading,
    loadingMore,
    error,
    keyword,
    kind,
    total,
    hasMore,
    pageSize: PAGE_SIZE,
    load,
    loadMore,
    search,
    setKind,
    copy,
    copyText,
    paste,
    open,
    loadImagePreview,
    togglePin,
    remove,
    reorder,
    clear,
    activate,
    deactivate,
    markDirty,
    clearError,
  };
});
