// 领域实体：剪贴板条目。纯 TS，不依赖 Vue / Tauri / 任何框架。
/**
 * 条目内容形态：text 为纯文本，image 为图片。
 * - text：文本条目，content 存放原始文本。
 * - image：图片条目，content 通常为占位说明，像素数据见 imageMeta。
 */
export type ContentKind = 'text' | 'image';

/**
 * 列表筛选口径：
 * - text：只看文本条目。
 * - image：只看图片条目。
 * - all：不过滤，返回全部条目。
 * - url：按正则识别出的文本条目（链接）。
 */
export type ContentKindFilter = ContentKind | 'all' | 'url';

/** 图片条目的尺寸与缩略图元数据 */
export interface ImageMeta {
  /** 图片原始宽度（px） */
  width: number;
  /** 图片原始高度（px） */
  height: number;
  /** PNG 缩略图 data URL */
  thumbnail: string;
}

/** 历史条目：文本内容或图片，附指纹、置顶状态与创建时间 */
export interface ClipboardItem {
  /** 历史条目主键，由后端分配 */
  id: number;
  /** 文本内容；图片条目为占位说明 */
  content: string;
  /** 条目内容形态，决定界面渲染方式 */
  kind: ContentKind;
  /** 内容指纹，用于检测重复条目 */
  fingerprint: string;
  /** 是否置顶；置顶条目在列表中优先展示 */
  pinned: boolean;
  /** 创建时间，Unix 毫秒时间戳 */
  createdAt: number;
  /** 图片条目的元数据；文本条目为 null */
  imageMeta: ImageMeta | null;
  /** 复制时所在应用名（Windows 取前台进程文件名），采集不到为 null */
  sourceApp: string | null;
  /** 复制时所在窗口标题，采集不到为 null */
  sourceTitle: string | null;
  /** 原始 HTML 富文本（仅文本条目可能有），纯文本为 null */
  html: string | null;
  /** 用户自定义标签名列表（按名称排序），无标签为空数组 */
  tags: string[];
}

/**
 * 领域行为：条目是否置顶。
 * @param item - 待判断的历史条目
 * @returns 置顶返回 true，否则 false
 */
export function isPinned(item: ClipboardItem): boolean {
  return item.pinned;
}

/**
 * 领域行为：是否为图片条目。同时校验类型标记与元数据，避免脏数据误判。
 * @param item - 待判断的历史条目
 * @returns 携带有效元数据的图片条目返回 true，否则 false
 */
export function isImage(item: ClipboardItem): boolean {
  return item.kind === 'image' && item.imageMeta !== null;
}
