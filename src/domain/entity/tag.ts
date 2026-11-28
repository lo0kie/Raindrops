// 领域实体：自定义标签。纯 TS，不依赖 Vue / Tauri / 任何框架。

/** 用户给历史条目打的自定义标签 */
export interface Tag {
  /** 标签主键，由后端分配 */
  id: number;
  /** 标签名（全局唯一） */
  name: string;
  /** 可选颜色，约定 `#rrggbb`，未设色为 null */
  color: string | null;
  /** 挂有该标签的条目数，后端查询时统计 */
  itemCount: number;
}
