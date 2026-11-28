// Infrastructure 层：domain 仓储接口的具体实现，基于 Tauri IPC。
// 负责把外部数据格式（snake_case）适配为领域模型（camelCase）。
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

import { parseSettings, serializeSetting, settingStorageKey } from '@/infrastructure/tauri/settings-schema';

import type { ClipboardItem, ContentKindFilter, ImageMeta } from '@/domain/entity/clipboard-item';
import type { Settings } from '@/domain/entity/settings';
import type { ClipboardRepository } from '@/domain/repository/clipboard-repository';
import type { SettingsRepository } from '@/domain/repository/settings-repository';

/** Rust 侧返回的原始行（snake_case） */
interface RawClipboardRow {
  /** 历史条目主键 */
  id: number;
  /** 文本内容或图片占位说明 */
  content: string;
  /** 内容形态：text 文本 / image 图片 */
  kind: 'text' | 'image';
  /** 内容指纹，用于去重 */
  fingerprint: string;
  /** 是否置顶 */
  pinned: boolean;
  /** 创建时间，Unix 毫秒时间戳 */
  created_at: number;
  /** 图片元数据；文本条目为 null */
  image_meta: ImageMeta | null;
  /** 复制来源应用名；采集不到为 null */
  source_app: string | null;
  /** 复制来源窗口标题；采集不到为 null */
  source_title: string | null;
  /** 原始 HTML 富文本；纯文本条目为 null */
  html: string | null;
  /** 自定义标签名列表；无标签为空数组 */
  tags: string[];
}

/**
 * Rust 返回的 snake_case 行转成领域模型的 camelCase，隔离后端字段名。
 * @param row - Rust 侧返回的原始历史行
 * @returns 对应的领域历史条目
 */
function toDomain(row: RawClipboardRow): ClipboardItem {
  return {
    id: row.id,
    content: row.content,
    kind: row.kind,
    fingerprint: row.fingerprint,
    pinned: row.pinned,
    createdAt: row.created_at,
    imageMeta: row.image_meta,
    sourceApp: row.source_app,
    sourceTitle: row.source_title,
    html: row.html,
    tags: row.tags,
  };
}

/** Tauri 剪贴板仓储：实现 domain ClipboardRepository */
export class TauriClipboardRepository implements ClipboardRepository {
  /**
   * 分页查询历史，并把后端行转换为领域条目。
   * @param keyword - 搜索关键词，空串表示不过滤
   * @param kind - 内容类型筛选口径
   * @param offset - 分页起始偏移（跳过的条目数）
   * @param limit - 本页最多返回的条目数
   * @returns 本页历史条目数组
   */
  async page(
    keyword: string,
    kind: ContentKindFilter,
    offset: number,
    limit: number,
    tag?: string
  ): Promise<ClipboardItem[]> {
    const rows = await invoke<RawClipboardRow[]>('list_history_page', {
      keyword,
      kind,
      offset,
      limit,
      tag: tag ?? null,
    });
    return rows.map(toDomain);
  }

  /**
   * 查询同一筛选条件下的历史总条数。
   * @param keyword - 搜索关键词，空串表示不过滤
   * @param kind - 内容类型筛选口径
   * @returns 命中的历史条目总数
   */
  count(keyword: string, kind: ContentKindFilter, tag?: string): Promise<number> {
    return invoke<number>('count_history', { keyword, kind, tag: tag ?? null });
  }

  /**
   * 把指定条目的内容写入系统剪贴板。
   * @param id - 历史条目主键
   * @returns 无返回
   */
  async copyToClipboard(id: number): Promise<void> {
    await invoke('copy_to_clipboard', { id });
  }

  /**
   * 把任意文本写入系统剪贴板。
   * @param text - 待写入的纯文本
   * @returns 无返回
   */
  async copyText(text: string): Promise<void> {
    await writeClipboardText(text);
  }

  /**
   * 写入剪贴板后向目标应用发送粘贴。
   * @param id - 待粘贴的历史条目主键
   * @returns 无返回
   */
  async pasteItem(id: number): Promise<void> {
    await invoke('paste_item', { id });
  }

  /**
   * 用系统默认应用打开条目内容。
   * @param id - 待打开的历史条目主键
   * @returns 无返回
   */
  async openItem(id: number): Promise<void> {
    await invoke('open_item', { id });
  }

  /**
   * 取图片条目的 PNG data URL。
   * @param id - 历史条目主键
   * @returns 图片的 data URL；文本条目为 null
   */
  getImageDataUrl(id: number): Promise<string | null> {
    return invoke<string | null>('get_image_data_url', { id });
  }

  /**
   * 切换条目置顶状态。
   * @param id - 待切换的历史条目主键
   * @returns 无返回
   */
  async togglePin(id: number): Promise<void> {
    await invoke('toggle_pin', { id });
  }

  /**
   * 删除指定条目。
   * @param id - 待删除的历史条目主键
   * @returns 无返回
   */
  async delete(id: number): Promise<void> {
    await invoke('delete_item', { id });
  }

  /**
   * 按给定顺序重排历史并持久化。
   * @param orderedIds - 按目标顺序排列的历史条目主键数组
   * @returns 无返回
   */
  async reorder(orderedIds: number[]): Promise<void> {
    await invoke('reorder_history', { orderedIds });
  }

  /**
   * 清空全部历史记录。
   * @returns 无返回
   */
  async clear(): Promise<void> {
    await invoke('clear_history');
  }

  /**
   * 订阅历史变更事件；返回的取消函数供调用方在卸载时解绑。
   * @param handler - 历史发生增删改时调用的回调
   * @returns 用于取消订阅的函数
   */
  async onChanged(handler: () => void): Promise<() => void> {
    return listen('history-changed', handler);
  }
}

/** Tauri 设置仓储：实现 domain SettingsRepository */
export class TauriSettingsRepository implements SettingsRepository {
  /**
   * 读取后端键值表并解析为完整设置快照。
   * @returns 补齐默认值后的应用设置
   */
  async getAll(): Promise<Settings> {
    const raw = await invoke<Record<string, string>>('get_settings');
    return parseSettings(raw);
  }

  /**
   * 按 schema 转换键名与值后写入后端。
   * @param key - 要更新的设置项名称
   * @param value - 与 key 类型对应的新值
   * @returns 无返回
   */
  async set<K extends keyof Settings>(key: K, value: Settings[K]): Promise<void> {
    await invoke('set_setting', {
      key: settingStorageKey(key),
      value: serializeSetting(key, value),
    });
  }
}

/**
 * 把任意文本写入系统剪贴板（用于分词结果等派生内容）。
 * @param text - 待写入的纯文本
 * @returns 无返回
 */
export function writeClipboardText(text: string): Promise<void> {
  return invoke<void>('write_clipboard_text', { text });
}

/**
 * 托盘导航事件（不属于仓储契约，单独暴露）。
 * @param handler - 用户从托盘选择「设置」时调用的回调
 * @returns 用于取消订阅的函数
 */
export function onNavigateSettings(handler: () => void): Promise<() => void> {
  return listen('navigate-settings', handler);
}

/**
 * 托盘切换开机自启后的反馈。
 * @param handler - 收到自启状态变化时的回调，参数为最新启用状态
 * @returns 用于取消订阅的函数
 */
export function onTrayAutoStartChanged(handler: (enabled: boolean) => void): Promise<() => void> {
  return listen<boolean>('tray-auto-start-changed', event => handler(event.payload));
}
