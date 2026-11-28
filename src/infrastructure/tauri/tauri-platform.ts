import { invoke } from '@tauri-apps/api/core';

import type { PlatformCapabilities } from '@/domain/entity/platform';
import type { PlatformRepository } from '@/domain/repository/platform-repository';

/** Tauri 平台能力仓储：能力清单由 Rust 侧按系统探测后返回 */
export class TauriPlatformRepository implements PlatformRepository {
  /**
   * 读取 Rust 侧按当前系统探测出的能力清单。
   * @returns 当前平台的能力快照
   */
  capabilities(): Promise<PlatformCapabilities> {
    return invoke<PlatformCapabilities>('get_platform_capabilities');
  }
}
