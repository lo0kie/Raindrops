// UI 库薄封装层：所有 reka-ui 组件只在这里引入。
// 默认类名统一视觉细节，业务组件通过 class 覆盖即可；未来换 UI 库只需改这里。
import {
  ColorFieldInput as RaColorFieldInput,
  ColorFieldRoot as RaColorFieldRoot,
  CollapsibleContent as RaCollapsibleContent,
  CollapsibleRoot as RaCollapsibleRoot,
  DialogContent as RaDialogContent,
  DialogDescription as RaDialogDescription,
  DialogOverlay as RaDialogOverlay,
  DialogPortal as RaDialogPortal,
  DialogRoot as RaDialogRoot,
  DialogTitle as RaDialogTitle,
  DropdownMenuContent as RaDropdownMenuContent,
  DropdownMenuItem as RaDropdownMenuItem,
  DropdownMenuLabel as RaDropdownMenuLabel,
  DropdownMenuPortal as RaDropdownMenuPortal,
  DropdownMenuRoot as RaDropdownMenuRoot,
  DropdownMenuSeparator as RaDropdownMenuSeparator,
  DropdownMenuTrigger as RaDropdownMenuTrigger,
  HoverCardArrow as RaHoverCardArrow,
  HoverCardContent as RaHoverCardContent,
  HoverCardPortal as RaHoverCardPortal,
  HoverCardRoot as RaHoverCardRoot,
  HoverCardTrigger as RaHoverCardTrigger,
  ListboxContent as RaListboxContent,
  ListboxItem as RaListboxItem,
  ListboxRoot as RaListboxRoot,
  ListboxVirtualizer as RaListboxVirtualizer,
  NumberFieldInput as RaNumberFieldInput,
  NumberFieldRoot as RaNumberFieldRoot,
  Primitive as RaPrimitive,
  ScrollAreaRoot as RaScrollAreaRoot,
  ScrollAreaScrollbar as RaScrollAreaScrollbar,
  ScrollAreaThumb as RaScrollAreaThumb,
  ScrollAreaViewport as RaScrollAreaViewport,
  SelectContent as RaSelectContent,
  SelectItem as RaSelectItem,
  SelectItemIndicator as RaSelectItemIndicator,
  SelectItemText as RaSelectItemText,
  SelectPortal as RaSelectPortal,
  SelectRoot as RaSelectRoot,
  SelectTrigger as RaSelectTrigger,
  SelectValue as RaSelectValue,
  SelectViewport as RaSelectViewport,
  SliderRange as RaSliderRange,
  SliderRoot as RaSliderRoot,
  SliderThumb as RaSliderThumb,
  SliderTrack as RaSliderTrack,
  SwitchRoot as RaSwitchRoot,
  SwitchThumb as RaSwitchThumb,
  ToastDescription as RaToastDescription,
  ToastProvider as RaToastProvider,
  ToastRoot as RaToastRoot,
  ToastTitle as RaToastTitle,
  ToastViewport as RaToastViewport,
  Toggle as RaToggle,
} from 'reka-ui';
import { defineComponent, h, ref, type Component } from 'vue';

/**
 * 生成透传 props/事件/插槽的薄封装，并附加统一默认类名与默认属性。
 * exposeKeys 用于把底层组件暴露的实例属性（如 ScrollAreaRoot 的 viewport）桥接给父级 ref，
 * 否则模板 ref 只能拿到封装层实例，宿主会读不到 viewport。
 * defaultAttrs 供整窗拖拽这类横切语义在组件定义处一次声明（如滚动视口 deep、滑块 false）。
 * @param component - 被包装的 reka-ui 组件
 * @param defaultClass - 附加到组件根节点的默认类名
 * @param exposeKeys - 需要桥接给父级 ref 的底层实例属性名
 * @param defaultAttrs - 附加到组件上的默认属性
 * @returns 带统一默认类名/属性与透传能力的组件定义
 */
function wrap(
  component: Component,
  defaultClass: string,
  exposeKeys: string[] = [],
  defaultAttrs: Record<string, unknown> = {}
) {
  return defineComponent({
    name: `Ui${(component as { name?: string }).name ?? 'Component'}`,
    inheritAttrs: false,
    /**
     * 建立底层实例桥接并返回渲染函数，实现 props/插槽的透明透传。
     * @param _ - 组件 props，本封装不使用
     * @param context - 组件上下文，提供 attrs/slots/expose
     * @returns 渲染函数
     */
    setup(_, { attrs, slots, expose }) {
      const inner = ref<Record<string, unknown> | null>(null);
      if (exposeKeys.length > 0) {
        const bridge: Record<string, unknown> = {};
        for (const key of exposeKeys)
          Object.defineProperty(bridge, key, {
            enumerable: true,
            get: () => inner.value?.[key],
          });

        expose(bridge);
      }
      return () => {
        const { class: customClass, ...rest } = attrs;
        // 只透传真正的插槽函数，避免 Vue 内部的 slot 标记被当成具名插槽传给 reka-ui
        const forwardedSlots = Object.fromEntries(
          Object.entries(slots).filter(([, value]) => typeof value === 'function')
        );
        return h(
          component,
          {
            ref: inner,
            ...defaultAttrs,
            ...rest,
            class: [defaultClass, customClass].filter(Boolean),
          },
          forwardedSlots
        );
      };
    },
  });
}

/** toast 管理器与 hook 直接透传，业务侧统一走通知入口 */
export { createToastManager, useToastManager } from 'reka-ui';

/** 对话框面板：统一位置、皮肤与内边距，由 AppDialog 业务组件使用 */
export const DialogPanel = wrap(
  RaDialogContent,
  'dialog-content fixed inset-x-3 top-1/2 z-50 -translate-y-1/2 rounded-lg border border-border bg-surface px-2 py-3 shadow-xl'
);
/** 普通对话框的描述文本 */
export const DialogDescription = wrap(RaDialogDescription, 'mt-1.5 text-xs text-content-muted');
/** 普通对话框的遮罩层 */
export const DialogOverlay = wrap(RaDialogOverlay, 'dialog-overlay fixed inset-0 z-50 bg-black/50');
/** 普通对话框的传送门 */
export const DialogPortal = wrap(RaDialogPortal, '');
/** 普通对话框的根容器 */
export const DialogRoot = wrap(RaDialogRoot, '');
/** 普通对话框的标题 */
export const DialogTitle = wrap(RaDialogTitle, 'text-sm font-medium text-content');

/** 下拉菜单内容；浮层样式集中定义，避免各页面重复 */
export const DropdownMenuContent = wrap(
  RaDropdownMenuContent,
  'select-content z-50 min-w-[8rem] overflow-hidden rounded-lg border border-border p-1 shadow-xl'
);
/** 下拉菜单项，高亮态由 data-[highlighted] 驱动 */
export const DropdownMenuItem = wrap(
  RaDropdownMenuItem,
  'flex cursor-pointer items-center gap-2 rounded-lg px-2 py-1.5 text-sm text-content outline-hidden data-[highlighted]:bg-surface-hover'
);
/** 下拉菜单标签：用于菜单内的说明性文字（如时间），不可选中 */
export const DropdownMenuLabel = wrap(RaDropdownMenuLabel, 'px-2 py-1 text-xs text-content-muted');
/** 下拉菜单传送门 */
export const DropdownMenuPortal = wrap(RaDropdownMenuPortal, '');
/** 下拉菜单根容器 */
export const DropdownMenuRoot = wrap(RaDropdownMenuRoot, '');
/** 菜单分隔线 */
export const DropdownMenuSeparator = wrap(RaDropdownMenuSeparator, 'my-1 h-px bg-border');
/** 菜单触发器 */
export const DropdownMenuTrigger = wrap(RaDropdownMenuTrigger, '');

/**
 * 列表框族：键盘导航（方向键/Home/End/打字跳转/焦点管理）交给 reka-ui。
 * 默认样式保持为空，由 HistoryView 按行自行控制，避免覆盖自定义条目外观。
 */
/** 暴露 highlightFirstItem，供宿主在聚焦列表时把高亮交给库管理 */
export const ListboxRoot = wrap(RaListboxRoot, '', ['highlightFirstItem']);
export const ListboxContent = wrap(RaListboxContent, '');
export const ListboxItem = wrap(RaListboxItem, '');
export const ListboxVirtualizer = wrap(RaListboxVirtualizer, '');

/**
 * 颜色字段：库负责草稿输入与 blur/Enter 提交，onUpdate:modelValue 已是 #rrggbb。
 * 样式由调用方覆盖（SettingColor 自带下划线输入框外观）。
 */
export const ColorFieldRoot = wrap(RaColorFieldRoot, '');
export const ColorFieldInput = wrap(RaColorFieldInput, '');

/** 折叠内容：data-state 驱动开合，动画由调用方的 CSS 接管 */
export const CollapsibleRoot = wrap(RaCollapsibleRoot, '');
export const CollapsibleContent = wrap(RaCollapsibleContent, '');

/**
 * 悬浮卡片族：延时显示/隐藏与指针过渡由库管理，视觉沿用 tooltip-preview 样式。
 */
export const HoverCardRoot = wrap(RaHoverCardRoot, '');
export const HoverCardTrigger = wrap(RaHoverCardTrigger, '');
export const HoverCardPortal = wrap(RaHoverCardPortal, '');
export const HoverCardContent = wrap(
  RaHoverCardContent,
  'tooltip-preview z-50 max-w-[calc(100vw-1.5rem)] rounded-lg border border-border bg-canvas px-2.5 py-2 text-xs text-content shadow-xl'
);
export const HoverCardArrow = wrap(RaHoverCardArrow, 'fill-border');

/** 数字输入框；统一右对齐外观 */
export const NumberFieldInput = wrap(
  RaNumberFieldInput,
  'w-full appearance-none rounded-lg border border-border bg-control px-2 py-1 text-right text-sm text-content outline-hidden'
);
/** 数字输入根容器 */
export const NumberFieldRoot = wrap(RaNumberFieldRoot, '');

/**
 * 链接样式按钮：用 Primitive 承载 as="button"，外部链接仍走 opener 端口而不是 WebView 导航。
 */
export const Link = wrap(
  RaPrimitive,
  'cursor-pointer text-xs text-accent underline decoration-accent/40 underline-offset-2 outline-hidden transition-colors hover:text-content hover:decoration-accent focus-visible:ring-2 focus-visible:ring-accent'
);

/** 滚动区族：视口 deep 标记让整窗拖拽穿透，滚动条自身阻断 */
export const ScrollAreaRoot = wrap(RaScrollAreaRoot, '', ['viewport']);
/**
 * 滚动条本身（含轨道与滑块）点击/拖动只应滚动内容，不能触发整窗拖拽。
 */
export const ScrollAreaScrollbar = wrap(RaScrollAreaScrollbar, 'reka-scrollbar', [], {
  'data-tauri-drag-region': 'false',
});
/** 滚动条滑块；与轨道一样阻断整窗拖拽 */
export const ScrollAreaThumb = wrap(RaScrollAreaThumb, 'reka-thumb', [], {
  'data-tauri-drag-region': 'false',
});
/**
 * 滚动视口：用 deep 标记为整窗拖拽可穿透容器，内部真正的控件再由各自规则阻断。
 * 视口自带 tabindex=0，不标记会被 Tauri 当成控件而阻断整片区域的拖拽。
 */
export const ScrollAreaViewport = wrap(RaScrollAreaViewport, '', [], {
  'data-tauri-drag-region': 'deep',
});

/** 下拉选择的内容浮层；与触发器样式统一 */
export const SelectContent = wrap(RaSelectContent, 'select-content');
/** 下拉选项 */
export const SelectItem = wrap(
  RaSelectItem,
  'flex cursor-pointer items-center justify-between gap-2 rounded-lg px-2 py-1.5 text-sm text-content outline-hidden data-[highlighted]:bg-surface-hover'
);
/** 选项的选中指示图标 */
export const SelectItemIndicator = wrap(
  RaSelectItemIndicator,
  'flex h-3.5 w-3.5 items-center justify-center text-accent'
);
/** 选项文本 */
export const SelectItemText = wrap(RaSelectItemText, '');
/** 选项浮层传送门 */
export const SelectPortal = wrap(RaSelectPortal, '');
/** 下拉选择根容器 */
export const SelectRoot = wrap(RaSelectRoot, '');
/** 下拉触发器 */
export const SelectTrigger = wrap(
  RaSelectTrigger,
  'flex h-7 cursor-pointer items-center justify-between gap-1.5 rounded-lg border border-border bg-control px-2 text-sm text-content outline-hidden'
);
/** 当前选中值展示 */
export const SelectValue = wrap(RaSelectValue, '');
/** 选项滚动视口 */
export const SelectViewport = wrap(RaSelectViewport, '');

/** 滑块已填充区间；轨道点击即改值，需阻断整窗拖拽（见 SliderRoot） */
export const SliderRange = wrap(RaSliderRange, 'absolute h-full rounded-full bg-accent');
/**
 * 滑块根容器：轨道点击即改值，需阻断整窗拖拽。
 */
export const SliderRoot = wrap(RaSliderRoot, 'relative flex h-4 flex-1 touch-none select-none items-center', [], {
  'data-tauri-drag-region': 'false',
});
/** 滑块拖拽柄 */
export const SliderThumb = wrap(
  RaSliderThumb,
  'block h-3 w-3 rounded-full border border-border bg-white shadow-sm outline-hidden focus-visible:ring-2 focus-visible:ring-accent'
);
/** 滑块轨道：用与浮层底色拉开对比的实色，避免玻璃配色下与弹窗融为一体 */
export const SliderTrack = wrap(RaSliderTrack, 'relative h-1 grow rounded-full bg-track');

/** 开关根容器；滑块位移由 data-state 驱动 */
export const SwitchRoot = wrap(RaSwitchRoot, '');
/** 开关滑块 */
export const SwitchThumb = wrap(
  RaSwitchThumb,
  'block h-4 w-4 translate-x-0.5 rounded-full bg-white transition-transform data-[state=checked]:translate-x-[18px]'
);

/** 提示描述文本 */
export const ToastDescription = wrap(RaToastDescription, 'mt-0.5 text-xs text-content-muted');
/** 提示提供者，管理队列与计时 */
export const ToastProvider = wrap(RaToastProvider, '');
/** 提示条本体 */
export const ToastRoot = wrap(
  RaToastRoot,
  'toast-item pointer-events-auto flex w-full flex-col rounded-lg border border-border bg-surface px-3 py-2 shadow-lg'
);
/** 提示标题 */
export const ToastTitle = wrap(RaToastTitle, 'text-sm font-medium text-content');
/** 提示视口：统一位置与层级，避免被浮层遮挡 */
export const ToastViewport = wrap(
  RaToastViewport,
  'fixed inset-x-0 bottom-3 z-[100] flex flex-col gap-2 px-3 outline-hidden'
);

/** 切换按钮 */
export const Toggle = wrap(RaToggle, '');
