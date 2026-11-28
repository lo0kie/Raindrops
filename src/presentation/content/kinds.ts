// 内容类型注册表：新增剪贴板内容类型时，前端只需在这里补一条定义。
// Record<ContentKind, ...> 会强制覆盖联合类型中的每一种 kind。
import type { ClipboardItem, ContentKind, ContentKindFilter } from '@/domain/entity/clipboard-item';

/** 一种内容类型的展示与预览能力配置 */
export interface ContentKindDefinition {
  /** 内容类型标识 */
  kind: ContentKind;
  /** 筛选栏文案 key */
  labelKey: string;
  /** 是否出现在筛选栏 */
  filterable: boolean;
  /** 以缩略图为主布局 */
  visual: boolean;
  /** 支持分词预览 */
  segmentable: boolean;
  /** 支持悬浮预览 */
  hoverPreview: boolean;
  /** 预览需要按需加载原图 */
  fullImagePreview: boolean;
  /** 虚拟列表行高估算（px） */
  rowHeight: number;
}

/** 各内容类型的默认配置表；Record 类型强制覆盖 ContentKind 联合中的每一种 */
const DEFINITIONS: Record<ContentKind, Omit<ContentKindDefinition, 'kind'>> = {
  text: {
    labelKey: 'history.filterText',
    filterable: true,
    visual: false,
    segmentable: true,
    hoverPreview: true,
    fullImagePreview: false,
    rowHeight: 92,
  },
  image: {
    labelKey: 'history.filterImage',
    filterable: true,
    visual: true,
    segmentable: false,
    hoverPreview: true,
    fullImagePreview: true,
    rowHeight: 120,
  },
};

/** 注册表展开成数组，供筛选栏与遍历使用 */
export const CONTENT_KINDS: readonly ContentKindDefinition[] = (Object.keys(DEFINITIONS) as ContentKind[]).map(
  kind => ({ kind, ...DEFINITIONS[kind] })
);

/** 按类型标识索引定义表的快速查找表 */
const REGISTRY = new Map(CONTENT_KINDS.map(definition => [definition.kind, definition]));

/**
 * 未知类型（例如后端升级后新增）按纯文本降级，保证旧前端不崩。
 * @param kind - 待查询的内容类型标识
 * @returns 对应类型的定义；未注册时返回纯文本降级定义
 */
export function contentKindDefinition(kind: ContentKind): ContentKindDefinition {
  return (
    REGISTRY.get(kind) ?? {
      kind,
      labelKey: 'history.filterText',
      filterable: false,
      visual: false,
      segmentable: false,
      hoverPreview: true,
      fullImagePreview: false,
      rowHeight: 92,
    }
  );
}

/**
 * 从条目取内容类型定义；未知类型由 contentKindDefinition 按纯文本降级。
 * @param item - 剪贴板条目，读取其 kind 字段
 * @returns 该条目的内容类型定义
 */
export function contentKindOf(item: ClipboardItem): ContentKindDefinition {
  return contentKindDefinition(item.kind);
}

/** 筛选栏选项：内容类型注册表 + 特殊筛选（URL） */
export const HISTORY_FILTER_OPTIONS: ReadonlyArray<{
  /** 筛选项对应的类型过滤值 */
  value: ContentKindFilter;
  /** 筛选项的 i18n 文案 key */
  labelKey: string;
}> = [
  { value: 'all', labelKey: 'history.filterAll' },
  ...CONTENT_KINDS.filter(definition => definition.filterable).map(definition => ({
    value: definition.kind,
    labelKey: definition.labelKey,
  })),
  { value: 'url', labelKey: 'history.filterUrl' },
];
