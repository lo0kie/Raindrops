import { defineStore } from 'pinia';
import { ref } from 'vue';

import { settingsUseCases, windowUseCases } from '@/composition/bootstrap';
import {
  normalizeHexColor,
  type AccentColor,
  type FontFamily,
  type Language,
  type Settings,
  type ColorStyle,
  type WindowSizeMode,
} from '@/domain/entity/settings';
import { reportError } from '@/presentation/error-report';
import { i18n, resolveLocale } from '@/presentation/i18n';
import { logDebug } from '@/presentation/logger';
import {
  applyColorStyle,
  applyCornerRadius,
  applyFontFamily,
  applyFontScale,
  applyListGap,
  applyListPadding,
} from '@/presentation/theme/color-styles';
import { getLayout } from '@/presentation/theme/layouts';
import { notify } from '@/presentation/toast';

// UI 状态层：只编排 application 用例，主题/语言的 DOM 副作用集中在这里。
export const useSettingsStore = defineStore('settings', () => {
  const colorStyle = ref<ColorStyle>('glass');
  const layout = ref('default');
  const maxItems = ref(10000);
  const autoStart = ref(false);
  const backgroundBlur = ref(true);
  const language = ref<Language>('zh-CN');
  const showAtCursor = ref(false);
  const fontSize = ref(14);
  const cornerRadius = ref(16);
  const listGap = ref(8);
  const listPadding = ref(12);
  const toggleShortcut = ref('Ctrl+Shift+V');
  const hideTrayIcon = ref(false);
  const showHoverPreview = ref(true);
  const windowSize = ref<WindowSizeMode>('medium');
  const compactList = ref(false);
  const contentMaxLines = ref(3);
  const showSearchBar = ref(true);
  const showBottomBar = ref(true);
  const moveToFrontOnPaste = ref(true);
  const accentColor = ref<AccentColor>('style');
  const accentCustomColor = ref('#7c3aed');
  const fontFamily = ref<FontFamily>('system');
  const loaded = ref(false);

  /**
   * 同步领域设置到 UI，并集中应用主题/字体/语言等 DOM 副作用。
   * @param settings - 来自领域层的最新设置对象
   * @returns 无返回值
   */
  function syncFromDomain(settings: Settings) {
    colorStyle.value = settings.colorStyle;
    layout.value = settings.layout;
    maxItems.value = settings.maxItems;
    autoStart.value = settings.autoStart;
    backgroundBlur.value = settings.backgroundBlur;
    language.value = settings.language;
    showAtCursor.value = settings.showAtCursor;
    fontSize.value = settings.fontSize;
    cornerRadius.value = settings.cornerRadius;
    listGap.value = settings.listGap;
    listPadding.value = settings.listPadding;
    toggleShortcut.value = settings.toggleShortcut;
    hideTrayIcon.value = settings.hideTrayIcon;
    showHoverPreview.value = settings.showHoverPreview;
    windowSize.value = settings.windowSize;
    compactList.value = settings.compactList;
    contentMaxLines.value = settings.contentMaxLines;
    showSearchBar.value = settings.showSearchBar;
    showBottomBar.value = settings.showBottomBar;
    moveToFrontOnPaste.value = settings.moveToFrontOnPaste;
    accentColor.value = settings.accentColor;
    accentCustomColor.value = settings.accentCustomColor;
    fontFamily.value = settings.fontFamily;
    applyColorStyle(settings.colorStyle, settings.accentColor, settings.accentCustomColor);
    applyFontFamily(settings.fontFamily);
    applyFontScale(settings.fontSize);
    applyCornerRadius(settings.cornerRadius);
    applyListGap(settings.listGap);
    applyListPadding(settings.listPadding);
    i18n.global.locale.value = resolveLocale(settings.language);
    document.documentElement.classList.toggle('no-blur', !settings.backgroundBlur);
    logDebug('settings:sync', {
      colorStyle: settings.colorStyle,
      layout: settings.layout,
      accentColor: settings.accentColor,
      accentCustomColor: settings.accentCustomColor,
      language: settings.language,
      windowSize: settings.windowSize,
      maxItems: settings.maxItems,
      compactList: settings.compactList,
    });
  }

  /**
   * 启动时加载设置并应用持久化窗口尺寸；尺寸失败不影响设置页可用。
   * @returns 无返回值（异步完成加载）
   */
  async function load() {
    const settings = await settingsUseCases.load();
    syncFromDomain(settings);
    loaded.value = true;
    // 启动时应用持久化窗口尺寸；失败只记日志，不影响设置页可用
    try {
      await windowUseCases.setWindowSize(settings.windowSize);
    } catch (e) {
      reportError('settings:applyWindowSize', e);
    }
  }

  /**
   * 设置项统一兜底：失败写日志 + toast，并把结果告诉调用方。
   * @param update - 持久化设置的用例调用，返回更新后的设置对象
   * @param after - 持久化成功后的可选副作用（如刷新窗口状态），失败仅记日志
   * @returns 设置是否保存成功，false 表示持久化失败
   */
  async function apply(
    update: () => Promise<Settings>,
    after?: (settings: Settings) => Promise<void>
  ): Promise<boolean> {
    try {
      const next = await update();
      syncFromDomain(next);
      if (after)
        // 持久化已成功，副作用失败不应让 UI 误报“保存失败”
        try {
          await after(next);
        } catch (e) {
          reportError('settings:apply', e);
        }

      return true;
    } catch (e) {
      reportError('settings:update', e);
      notify('toast.saveFailed', 'error');
      return false;
    }
  }

  /**
   * 设置配色风格。
   * @param style - 目标配色风格
   * @returns 设置是否成功，false 表示持久化失败
   */
  const setColorStyle = (style: ColorStyle) => apply(() => settingsUseCases.update('colorStyle', style));

  /**
   * 切换排版预设：default 会应用预设参数；custom 只记录 id，
   * 保留用户当前参数供弹窗修改。未知 id 回退默认预设。
   * @param id - 排版预设 id
   * @returns 设置是否成功，false 表示持久化失败
   */
  const setLayout = async (id: string): Promise<boolean> => {
    const preset = getLayout(id);
    return apply(async () => {
      if (preset.id === 'custom')
        // 自定义：只标记选中，参数由随后的弹窗逐项写入
        return settingsUseCases.update('layout', 'custom');
      await settingsUseCases.update('layout', preset.id);
      await settingsUseCases.update('fontSize', preset.fontSize);
      await settingsUseCases.update('cornerRadius', preset.cornerRadius);
      await settingsUseCases.update('listGap', preset.listGap);
      await settingsUseCases.update('listPadding', preset.listPadding);
      await settingsUseCases.update('compactList', preset.compactList);
      await settingsUseCases.update('contentMaxLines', preset.contentMaxLines);
      return settingsUseCases.update('fontFamily', preset.fontFamily);
    });
  };

  /**
   * 设置强调色来源。
   * @param value - 目标强调色配置值，style 表示跟随配色
   * @returns 设置是否成功，false 表示持久化失败
   */
  const setAccentColor = (value: AccentColor) => apply(() => settingsUseCases.update('accentColor', value));

  /**
   * 设置自定义强调色；非法值直接拒绝，不写入后端。
   * @param value - #rgb / #rrggbb 颜色，3 位会展开为 6 位
   * @returns 设置是否成功，false 表示颜色非法或持久化失败
   */
  const setAccentCustomColor = (value: string) => {
    const normalized = normalizeHexColor(value);
    if (!normalized) return Promise.resolve(false);
    return apply(() => settingsUseCases.update('accentCustomColor', normalized));
  };

  /**
   * 设置界面字体族。
   * @param value - 目标字体族选项
   * @returns 设置是否成功，false 表示持久化失败
   */
  const setFontFamily = (value: FontFamily) => apply(() => settingsUseCases.update('fontFamily', value));

  /**
   * 设置历史记录最大保留条数。
   * @param value - 最大条数上限
   * @returns 设置是否成功，false 表示持久化失败
   */
  const setMaxItems = (value: number) => apply(() => settingsUseCases.update('maxItems', value));

  /**
   * 设置是否开机自启动。
   * @param value - 是否启用开机自启动
   * @returns 设置是否成功，false 表示持久化失败
   */
  const setAutoStart = (value: boolean) => apply(() => settingsUseCases.update('autoStart', value));

  /**
   * 设置窗口背景模糊效果，并同步到原生窗口。
   * @param value - 是否启用背景模糊
   * @returns 设置是否成功，false 表示持久化失败
   */
  const setBackgroundBlur = (value: boolean) =>
    apply(
      () => settingsUseCases.update('backgroundBlur', value),
      () => windowUseCases.setBlur(value)
    );

  /**
   * 设置界面语言。
   * @param value - 目标语言选项
   * @returns 设置是否成功，false 表示持久化失败
   */
  const setLanguage = (value: Language) => apply(() => settingsUseCases.update('language', value));

  /**
   * 设置是否在鼠标位置显示窗口。
   * @param value - 是否跟随光标定位
   * @returns 设置是否成功，false 表示持久化失败
   */
  const setShowAtCursor = (value: boolean) => apply(() => settingsUseCases.update('showAtCursor', value));

  /**
   * 设置界面基准字号。
   * @param value - 字号像素值
   * @returns 设置是否成功，false 表示持久化失败
   */
  const setFontSize = (value: number) => apply(() => settingsUseCases.update('fontSize', value));

  /**
   * 设置卡片圆角。
   * @param value - 圆角像素值
   * @returns 设置是否成功，false 表示持久化失败
   */
  const setCornerRadius = (value: number) => apply(() => settingsUseCases.update('cornerRadius', value));

  /**
   * 设置列表项间距。
   * @param value - 间距像素值
   * @returns 设置是否成功，false 表示持久化失败
   */
  const setListGap = (value: number) => apply(() => settingsUseCases.update('listGap', value));

  /**
   * 设置列表内容左右边距。
   * @param value - 左右边距像素值
   * @returns 设置是否成功，false 表示持久化失败
   */
  const setListPadding = (value: number) => apply(() => settingsUseCases.update('listPadding', value));

  /**
   * 设置是否隐藏系统托盘图标。
   * @param value - 是否隐藏托盘图标
   * @returns 设置是否成功，false 表示持久化失败
   */
  const setHideTrayIcon = (value: boolean) => apply(() => settingsUseCases.update('hideTrayIcon', value));

  /**
   * 设置是否启用悬浮预览。
   * @param value - 是否启用悬浮预览
   * @returns 设置是否成功，false 表示持久化失败
   */
  const setShowHoverPreview = (value: boolean) => apply(() => settingsUseCases.update('showHoverPreview', value));

  /**
   * 设置粘贴后是否把条目移到列表最前。
   * @param value - 是否启用
   * @returns 设置是否成功，false 表示持久化失败
   */
  const setMoveToFrontOnPaste = (value: boolean) => apply(() => settingsUseCases.update('moveToFrontOnPaste', value));

  /**
   * 设置窗口尺寸档位，并立即应用到原生窗口。
   * @param value - 目标窗口尺寸模式
   * @returns 设置是否成功，false 表示持久化失败
   */
  const setWindowSize = (value: WindowSizeMode) =>
    apply(
      () => settingsUseCases.update('windowSize', value),
      () => windowUseCases.setWindowSize(value, true)
    );

  /**
   * 设置是否使用紧凑列表布局。
   * @param value - 是否启用紧凑布局
   * @returns 设置是否成功，false 表示持久化失败
   */
  const setCompactList = (value: boolean) => apply(() => settingsUseCases.update('compactList', value));

  /**
   * 设置卡片正文最大行数。
   * @param value - 正文显示的行数，由后端收敛到 1–5
   * @returns 设置是否成功，false 表示持久化失败
   */
  const setContentMaxLines = (value: number) => apply(() => settingsUseCases.update('contentMaxLines', value));

  /**
   * 设置是否显示搜索栏。
   * @param value - 是否显示搜索栏
   * @returns 设置是否成功，false 表示持久化失败
   */
  const setShowSearchBar = (value: boolean) => apply(() => settingsUseCases.update('showSearchBar', value));

  /**
   * 设置是否显示底部工具栏。
   * @param value - 是否显示底部栏
   * @returns 设置是否成功，false 表示持久化失败
   */
  const setShowBottomBar = (value: boolean) => apply(() => settingsUseCases.update('showBottomBar', value));

  /**
   * 恢复默认设置；快捷键与窗口副作用失败只记日志，主流程仍算成功。
   * @returns 重置是否成功，false 表示持久化失败
   */
  async function resetToDefaults(): Promise<boolean> {
    try {
      const next = await settingsUseCases.reset();
      syncFromDomain(next);
      // 快捷键与窗口尺寸需要额外重注册 / 应用；失败只记日志
      try {
        await windowUseCases.setBlur(next.backgroundBlur);
        await windowUseCases.setToggleShortcut(next.toggleShortcut);
        await windowUseCases.setWindowSize(next.windowSize);
      } catch (e) {
        reportError('settings:resetApply', e);
      }
      logDebug('settings:reset');
      return true;
    } catch (e) {
      reportError('settings:reset', e);
      return false;
    }
  }

  /**
   * 快捷键走专用命令重注册，随后回读后端结果（组合可能被规范化）。
   * @param value - 新的快捷键组合字符串
   * @returns 设置是否成功，false 表示注册失败
   */
  async function setToggleShortcut(value: string): Promise<boolean> {
    try {
      // 快捷键需要同步重注册全局监听，走专用命令而不是通用 set_setting
      await windowUseCases.setToggleShortcut(value);
      // 后端可能规范化组合，重新读取而不是只改本地 ref
      syncFromDomain(await settingsUseCases.load());
      return true;
    } catch (e) {
      reportError('settings:shortcut', e);
      notify('settings.shortcutFailed', 'error');
      return false;
    }
  }

  return {
    colorStyle,
    layout,
    maxItems,
    autoStart,
    backgroundBlur,
    language,
    showAtCursor,
    fontSize,
    cornerRadius,
    listGap,
    listPadding,
    toggleShortcut,
    hideTrayIcon,
    showHoverPreview,
    windowSize,
    compactList,
    contentMaxLines,
    showSearchBar,
    showBottomBar,
    moveToFrontOnPaste,
    accentColor,
    accentCustomColor,
    fontFamily,
    loaded,
    load,
    setColorStyle,
    setLayout,
    setAccentColor,
    setAccentCustomColor,
    setFontFamily,
    setMaxItems,
    setAutoStart,
    setBackgroundBlur,
    setLanguage,
    setShowAtCursor,
    setFontSize,
    setCornerRadius,
    setListGap,
    setListPadding,
    setToggleShortcut,
    setHideTrayIcon,
    setShowHoverPreview,
    setWindowSize,
    setCompactList,
    setContentMaxLines,
    setShowSearchBar,
    setShowBottomBar,
    setMoveToFrontOnPaste,
    resetToDefaults,
  };
});
