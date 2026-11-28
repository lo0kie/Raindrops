import type { PlatformCapabilities } from '@/domain/entity/platform';

// 领域端口：平台能力探测
/** 平台能力探测端口 */
export interface PlatformRepository {
  /**
   * 探测当前平台支持的剪贴板、窗口等能力。
   * @returns 当前平台的能力快照
   */
  capabilities(): Promise<PlatformCapabilities>;
}
