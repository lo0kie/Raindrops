// 系统集运用例：编排 Win+V 让位、管理员重启与提权自启。
import type { SystemRepository } from '@/domain/repository/system-repository';

/** 系统集成用例集合 */
export interface SystemUseCases {
  isElevated(): Promise<boolean>;
  restartAsAdmin(): Promise<void>;
  isWinVOptimized(): Promise<boolean>;
  setWinVOptimized(enable: boolean): Promise<boolean>;
  restartExplorer(): Promise<void>;
  isElevatedAutostartEnabled(): Promise<boolean>;
  setElevatedAutostart(enable: boolean): Promise<void>;
}

/**
 * 组装系统用例：系统操作全部交给仓储，UI 只消费语义结果。
 * @param repo - 系统集成仓储端口
 * @returns 可注入 UI 的系统用例集合
 */
export function createSystemUseCases(repo: SystemRepository): SystemUseCases {
  return {
    isElevated: () => repo.isElevated(),
    restartAsAdmin: () => repo.restartAsAdmin(),
    isWinVOptimized: () => repo.isWinVOptimized(),
    setWinVOptimized: enable => repo.setWinVOptimized(enable),
    restartExplorer: () => repo.restartExplorer(),
    isElevatedAutostartEnabled: () => repo.isElevatedAutostartEnabled(),
    setElevatedAutostart: enable => repo.setElevatedAutostart(enable),
  };
}
