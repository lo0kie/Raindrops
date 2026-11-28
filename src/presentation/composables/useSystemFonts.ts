// 界面字体选项：系统字体列表按需加载一次，空列表也能正常显示设置页。
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';

import { fontUseCases } from '@/composition/bootstrap';
import { notify } from '@/presentation/toast';
import { reportError } from '@/presentation/error-report';
import { logDebug } from '@/presentation/logger';
import { compareFontNames } from '@/presentation/utils/font-sort';
import { useSettingsStore } from '@/presentation/stores/settings';

/**
 * 进程内字体列表缓存：字体安装很少变化，设置页反复挂载时不再重复枚举。
 * 首次加载失败不会写入缓存，下次进入设置页会重试。
 */
let fontCache: string[] | null = null;

/**
 * 系统字体选项；当前字体即使已卸载也保留，避免下拉框显示空白。
 * @returns 字体下拉选项与加载系统字体列表的方法
 */
export function useSystemFonts() {
  const { t } = useI18n();
  const settings = useSettingsStore();
  const systemFonts = ref<string[]>(fontCache ?? []);

  /**
   * 字体下拉选项：系统默认 + 当前字体（即使已卸载）+ 其余系统字体。
   * @returns 带 value/label 的选项数组
   */
  const fontFamilyOptions = computed(() => {
    const current = settings.fontFamily;
    const names = systemFonts.value.filter(name => name !== current).sort(compareFontNames);
    const options = [
      { value: 'system', label: t('settings.fontSystem') },
      ...names.map(name => ({ value: name, label: name })),
    ];
    // 当前字体可能已卸载，仍保留选项避免 Select 显示空白
    return current === 'system' ? options : options.toSpliced(1, 0, { value: current, label: current });
  });

  /**
   * 按需加载系统字体列表，命中缓存时直接复用；失败时清空列表并提示，保证设置页仍可用。
   * @returns 无返回值（异步完成加载）
   */
  async function loadSystemFonts() {
    if (fontCache) {
      systemFonts.value = fontCache;
      logDebug('settings:fontsCacheHit', { count: fontCache.length });
      return;
    }
    try {
      const fonts = await fontUseCases.listSystemFonts();
      fontCache = fonts;
      systemFonts.value = fonts;
      logDebug('settings:fontsLoaded', { count: fonts.length });
    } catch (e) {
      reportError('settings:fonts', e);
      systemFonts.value = [];
      notify('settings.fontLoadFailed', 'error');
    }
  }

  return { fontFamilyOptions, loadSystemFonts };
}
