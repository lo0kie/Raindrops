import { createRouter, createWebHashHistory } from 'vue-router';

import type { RouteRecordRaw } from 'vue-router';

import { reportError } from '@/presentation/error-report';
import { logDebug } from '@/presentation/logger';

/** 页面路由表：根路径为历史页，/settings 为设置页，组件均按需懒加载 */
const routes: RouteRecordRaw[] = [
  {
    path: '/',
    name: 'history',
    component: () => import('@/presentation/views/HistoryView.vue'),
  },
  {
    path: '/settings',
    name: 'settings',
    component: () => import('@/presentation/views/SettingsView.vue'),
  },
];

/** hash 路由：Tauri 自定义协议下无需服务端路径重写 */
export const router = createRouter({
  // Tauri 自定义协议下 hash 模式最稳
  history: createWebHashHistory(),
  routes,
});

// 懒加载 chunk 失败 / 导航守卫异常：页面会停在空白，至少留下日志
router.onError(error => reportError('router', error));

// 开发期记录页面切换，便于对照操作流程
router.afterEach(to => logDebug('router:navigate', to.fullPath));
