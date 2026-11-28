import type { PlatformCapabilities } from '@/domain/entity/platform';
import type { PlatformRepository } from '@/domain/repository/platform-repository';

/** 平台能力用例集合 */
export interface PlatformUseCases {
  /**
   * 探测当前平台支持的剪贴板、窗口等能力。
   * @returns 当前平台的能力快照
   */
  capabilities(): Promise<PlatformCapabilities>;
}

/**
 * 组装平台用例：能力探测交给仓储，UI 只消费探测结果。
 * @param repo - 平台能力探测仓储端口
 * @returns 可注入 UI 的平台用例集合
 */
export function createPlatformUseCases(repo: PlatformRepository): PlatformUseCases {
  return {
    capabilities: () => repo.capabilities(),
  };
}
