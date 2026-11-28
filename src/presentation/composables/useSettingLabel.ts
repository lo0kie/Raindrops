// 设置控件的无障碍名称：优先用显式 label prop，否则取所在 SettingRow 注入的 label。
// 这样调用点只需在 SettingRow 上写一次 label，控件不再重复传。
import { inject, toRef } from 'vue';

import type { Ref } from 'vue';

/** 显式 label prop 的形状 */
interface LabelProp {
  label?: string | undefined;
}

/**
 * 解析设置控件的无障碍名称。
 * @param props - 含可选 label prop 的组件 props
 * @returns 显式 label 优先，其次父级 SettingRow 注入的 label，最后空串
 */
export function useSettingLabel(props: LabelProp): Ref<string> {
  const injected = inject<string>('setting-row-label', '');
  return toRef(() => props.label ?? injected);
}
