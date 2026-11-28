// 更新检查与安装：GitHub / Gitee 并行检查 + 官方 updater 下载安装，失败回退下载页。
import { onMounted, ref } from 'vue';

import { externalLinkUseCases, updateUseCases, updaterUseCases } from '@/composition/bootstrap';
import type { UpdateCheckResult } from '@/domain/entity/release';
import { reportError } from '@/presentation/error-report';
import { logDebug, logWarn } from '@/presentation/logger';
import { notify } from '@/presentation/toast';

/** 非“有更新”结果的短时缓存：5 分钟内重复点击不再请求远端 */
const UPDATE_CHECK_TTL_MS = 5 * 60 * 1000;
let cachedCheck: { at: number; result: UpdateCheckResult } | null = null;

/**
 * 更新检查与安装；updater 失败时退回系统浏览器打开 Release 页。
 * @returns 当前版本、检查/安装中状态、进度与检查方法
 */
export function useUpdateCheck() {
  const currentVersion = ref('0.1.0');
  const checkingUpdate = ref(false);
  const updating = ref(false);
  const updateProgress = ref(0);

  onMounted(async () => {
    try {
      currentVersion.value = await updateUseCases.getCurrentVersion();
    } catch {
      // 非 Tauri 环境（纯浏览器预览）拿不到应用版本，保留构建版本兜底
    }
  });

  /**
   * 处理检查结果：有更新时安装，失败回退下载页；否则给出对应提示。
   * @param result - 版本检查结果
   * @returns 无返回值（安装可能异步耗时）
   */
  async function handleResult(result: UpdateCheckResult) {
    currentVersion.value = result.currentVersion;
    logDebug('update:checkResult', {
      status: result.status,
      currentVersion: result.currentVersion,
      latest: result.status === 'available' ? result.latest.version : undefined,
      source: result.status === 'available' ? result.latest.source : undefined,
    });
    if (result.status === 'available') {
      notify('settings.updateAvailable', 'info', { version: result.latest.version });
      updating.value = true;
      updateProgress.value = 0;
      try {
        await updaterUseCases.install(progress => {
          updateProgress.value = progress.total ? Math.round((progress.downloaded / progress.total) * 100) : 0;
        });
      } catch (e) {
        // updater 未配置签名或网络失败时，退回 Release 下载页
        logWarn('update:installFailed', e);
        notify('settings.updateInstallFailed', 'error');
        await externalLinkUseCases.open(result.latest.url);
      } finally {
        updating.value = false;
      }
    } else if (result.status === 'unpublished') notify('settings.noRelease', 'info');
    else notify('settings.upToDate');
  }

  /**
   * 检查更新：优先命中 5 分钟内的“无更新”结果；有更新时每次都重新检查并尝试安装。
   * @returns 无返回值（正在检查或安装时直接返回）
   */
  async function checkForUpdates() {
    if (checkingUpdate.value || updating.value) return;
    checkingUpdate.value = true;
    logDebug('update:checkStart', { currentVersion: currentVersion.value });
    try {
      if (cachedCheck && Date.now() - cachedCheck.at < UPDATE_CHECK_TTL_MS) {
        logDebug('update:checkCacheHit', { ageMs: Date.now() - cachedCheck.at });
        await handleResult(cachedCheck.result);
        return;
      }
      const result = await updateUseCases.check();
      // 只缓存“无更新/未发布”：有更新结果不缓存，避免重复点击反复触发安装
      cachedCheck = result.status === 'available' ? null : { at: Date.now(), result };
      await handleResult(result);
    } catch (e) {
      reportError('update:check', e);
      notify('settings.updateFailed', 'error');
    } finally {
      checkingUpdate.value = false;
    }
  }

  return {
    currentVersion,
    checkingUpdate,
    updating,
    updateProgress,
    checkForUpdates,
  };
}
