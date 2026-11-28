// 设置仓储接口（port）
import type { Settings } from '../entity/settings';

/** 设置读写端口 */
export interface SettingsRepository {
  /**
   * 读取全部已持久化的设置项。
   * @returns 完整的应用设置快照
   */
  getAll(): Promise<Settings>;
  /**
   * 泛型写入：具体存储键与序列化由 settings schema 决定。
   * @param key - 要写入的设置项名称
   * @param value - 与 key 类型对应的新值
   * @returns 无返回
   */
  set<K extends keyof Settings>(key: K, value: Settings[K]): Promise<void>;
}
