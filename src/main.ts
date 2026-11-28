import { createPinia } from 'pinia';
import { createApp } from 'vue';
import VWave from 'v-wave';

import App from './App.vue';
import './assets/tailwind.css';
import { reportError } from './presentation/error-report';
import { i18n } from './presentation/i18n';
import { logInfo } from './presentation/logger';
import { router } from './presentation/router';
import { applyColorStyle, DEFAULT_COLOR_STYLE } from './presentation/theme/color-styles';

// 全局拦截原生右键菜单（窗口主体不显示任何系统菜单）
document.addEventListener('contextmenu', event => event.preventDefault());

// 默认玻璃配色；加载设置后会按持久化值切换
applyColorStyle(DEFAULT_COLOR_STYLE.id);
logInfo('app:bootstrap', { mode: import.meta.env.MODE });

const app = createApp(App);

// 渲染 / 生命周期错误统一进日志文件，release 版没有控制台也能排查
app.config.errorHandler = (error, _instance, info) => reportError(`vue:${info}`, error);

window.addEventListener('unhandledrejection', event => {
  reportError('unhandledrejection', event.reason);
});
window.addEventListener('error', event => {
  reportError('window.error', event.error ?? event.message);
});

app.use(createPinia());
app.use(i18n);
app.use(router);
app.use(VWave, {});
app.mount('#app');
logInfo('app:mounted');
