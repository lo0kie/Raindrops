// 组合根（Composition Root）：唯一把抽象（port）绑定到具体实现的地方。
// 单独放在 composition 层，避免 application 反向依赖 infrastructure。
import { createBackupUseCases } from '@/application/use-case/backup-use-cases';
import { createClipboardUseCases } from '@/application/use-case/clipboard-use-cases';
import { createExternalLinkUseCases } from '@/application/use-case/external-link-use-cases';
import { createFontUseCases } from '@/application/use-case/font-use-cases';
import { createLogUseCases } from '@/application/use-case/log-use-cases';
import { createMetricsUseCases } from '@/application/use-case/metrics-use-cases';
import { createPlatformUseCases } from '@/application/use-case/platform-use-cases';
import { createSettingsUseCases } from '@/application/use-case/settings-use-cases';
import { createSyncUseCases } from '@/application/use-case/sync-use-cases';
import { createSystemUseCases } from '@/application/use-case/system-use-cases';
import { createTagUseCases } from '@/application/use-case/tag-use-cases';
import { createUpdaterUseCases } from '@/application/use-case/updater-use-cases';
import { createUpdateUseCases } from '@/application/use-case/update-use-cases';
import { createWindowUseCases } from '@/application/use-case/window-use-cases';

import { TauriBackupRepository } from '@/infrastructure/tauri/tauri-backup';
import { TauriFontRepository } from '@/infrastructure/tauri/tauri-font';
import { TauriLogRepository } from '@/infrastructure/tauri/tauri-log';
import { TauriMetricsRepository } from '@/infrastructure/tauri/tauri-metrics';
import { TauriPlatformRepository } from '@/infrastructure/tauri/tauri-platform';
import { TauriSyncRepository } from '@/infrastructure/tauri/tauri-sync';
import { TauriSystemRepository } from '@/infrastructure/tauri/tauri-system';
import { TauriTagRepository } from '@/infrastructure/tauri/tauri-tags';
import { TauriUpdaterRepository } from '@/infrastructure/tauri/tauri-updater';
import { RemoteUpdateRepository } from '@/infrastructure/tauri/release-update';
import { TauriExternalLinkRepository } from '@/infrastructure/tauri/tauri-open';
import {
  onNavigateSettings,
  onTrayAutoStartChanged,
  TauriClipboardRepository,
  TauriSettingsRepository,
} from '@/infrastructure/tauri/tauri-repositories';
import { TauriWindowRepository } from '@/infrastructure/tauri/tauri-window';

const clipboardRepository = new TauriClipboardRepository();
const settingsRepository = new TauriSettingsRepository();
const windowRepository = new TauriWindowRepository();
const backupRepository = new TauriBackupRepository();
const externalLinkRepository = new TauriExternalLinkRepository();
const updateRepository = new RemoteUpdateRepository();
const fontRepository = new TauriFontRepository();
const platformRepository = new TauriPlatformRepository();
const updaterRepository = new TauriUpdaterRepository();
const logRepository = new TauriLogRepository();
const metricsRepository = new TauriMetricsRepository();
const syncRepository = new TauriSyncRepository();
const tagRepository = new TauriTagRepository();
const systemRepository = new TauriSystemRepository();

export const clipboardUseCases = createClipboardUseCases(clipboardRepository);
export const settingsUseCases = createSettingsUseCases(settingsRepository);
export const windowUseCases = createWindowUseCases(windowRepository);
export const backupUseCases = createBackupUseCases(backupRepository);
export const externalLinkUseCases = createExternalLinkUseCases(externalLinkRepository);
export const updateUseCases = createUpdateUseCases(updateRepository);
export const fontUseCases = createFontUseCases(fontRepository);
export const platformUseCases = createPlatformUseCases(platformRepository);
export const updaterUseCases = createUpdaterUseCases(updaterRepository);
export const logUseCases = createLogUseCases(logRepository);
export const metricsUseCases = createMetricsUseCases(metricsRepository);
export const syncUseCases = createSyncUseCases(syncRepository);
export const tagUseCases = createTagUseCases(tagRepository);
export const systemUseCases = createSystemUseCases(systemRepository);

/** 托盘事件订阅：只向表现层暴露应用语义，不暴露基础设施监听器本身 */
export const appEvents = {
  onSettingsRequested: onNavigateSettings,
  onAutoStartChanged: onTrayAutoStartChanged,
};
