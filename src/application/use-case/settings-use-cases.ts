// 应用层用例：设置读写编排。新增设置只需扩展 Settings 与 schema，这里无需加分支。
import { DEFAULT_SETTINGS, type Settings } from '@/domain/entity/settings';
import type { SettingsRepository } from '@/domain/repository/settings-repository';

/** 设置读写用例集合 */
export interface SettingsUseCases {
  /**
   * 读取全部设置；缺失项用默认值补齐。
   * @returns 补齐默认值后的完整设置快照
   */
  load(): Promise<Settings>;
  /**
   * 更新单项设置并回读最新设置；取值校验由 Rust 侧负责，前端只透传。
   * @param key - 要更新的设置项名称
   * @param value - 与 key 类型对应的新值
   * @returns 写入后的最新设置快照
   */
  update<K extends keyof Settings>(key: K, value: Settings[K]): Promise<Settings>;
  /**
   * 把所有设置写回默认值；历史记录不受影响。
   * @returns 重置后的完整设置快照
   */
  reset(): Promise<Settings>;
}

/**
 * 组装设置用例：读取时用默认值补齐缺失项，更新与重置后统一回读最新设置。
 * @param repo - 设置读写仓储端口
 * @returns 可注入 UI 的设置用例集合
 */
export function createSettingsUseCases(repo: SettingsRepository): SettingsUseCases {
  /**
   * 从仓储读取设置，并用默认值补齐后端可能缺失的字段。
   * @returns 补齐默认值后的完整设置快照
   */
  async function read(): Promise<Settings> {
    return { ...DEFAULT_SETTINGS, ...(await repo.getAll()) };
  }

  return {
    load: read,
    async update(key, value) {
      // 校验统一在 Rust 侧 Settings 值对象；前端只负责透传
      await repo.set(key, value);
      return read();
    },
    async reset() {
      for (const key of Object.keys(DEFAULT_SETTINGS) as (keyof Settings)[])
        await repo.set(key, DEFAULT_SETTINGS[key] as Settings[typeof key]);

      return read();
    },
  };
}
