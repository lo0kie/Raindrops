# raindrops

Windows 剪贴板历史工具（Tauri 2）。已实现剪贴板监听与历史、复制回写、全局热键、SQLite 持久化。

## 技术栈

- **桌面壳**：Tauri 2（Rust）
- **前端**：Vue 3 + TypeScript + Vite 8 + pnpm
- **UI**：Reka UI（headless 组件）+ Tailwind CSS v4
- **状态/路由/工具**：Pinia 3 + Vue Router 4 + VueUse 14 + v-wave 3
- **工程**：TypeScript 最严档、亮暗双 token、DDD 四层分层

## 目录结构

```text
raindrops/
├── src/                            # 前端
│   ├── domain/                     # 领域层（实体/值对象/仓储接口/领域服务）
│   ├── application/                # 应用层（用例）
│   ├── composition/                # 组合根（依赖装配）
│   ├── infrastructure/             # 基础设施层（Tauri IPC / SQLite / 原生能力）
│   ├── presentation/               # 表现层
│   │   ├── components/             #   UI 组件（自绘标题栏等）
│   │   ├── router/                 #   路由
│   │   ├── stores/                 #   Pinia store
│   │   └── views/                  #   页面视图
│   ├── assets/tailwind.css         # 亮暗双 token + Tailwind v4
│   └── App.vue / main.ts
├── src-tauri/                      # Rust 侧（DDD 四层）
│   ├── src/{domain,application,infrastructure,presentation}/
│   ├── capabilities/default.json
│   └── tauri.conf.json
└── scripts/                        # 非阻塞启动 / 停止脚本
```

## 窗口行为

- 固定比例窗口，提供超小 280×480 / 小 300×520 / 中 340×600
  / 大 400×700 四档；切换时保持左上角位置并做短过渡，不可手动拖拽调整、不可最大化
- 自绘标题栏（设置 + 关闭按钮），不显示系统原生右键菜单（已拦截）
- 启动时不显示任务栏图标（`skipTaskbar: true`），靠托盘或热键唤起
- 窗口失焦时自动隐藏到托盘（Rust `Focused(false)` 事件 + 前端 `blur` 双保险），不销毁窗口，托盘/热键可随时唤起
- header 的图钉按钮可**固定窗口**：置顶（always-on-top）且失焦不再隐藏；固定状态跨前后端同步（Rust `AtomicBool` + 命令）
- header 的关闭按钮只隐藏到托盘（不销毁窗口）；真正退出走托盘右键菜单的"退出"。前端 `hide()` 依赖 capability 的
  `core:window:allow-hide` 权限（已授予）
- 启动时即加载持久化主题（含"跟随系统"偏好），无需进入设置页
- 条目按钮区提供**复制 / 打开 / 置顶 / 删除**；"打开"用系统默认应用：图片导出临时 PNG、URL 交给浏览器、其余导出临时 txt（Tauri
  opener 插件）
- 标题栏与内容区同色；亮暗双 token 跟随系统偏好

## 已实现功能

- **剪贴板监听**：Rust 侧 400ms 轮询，捕获文本与图片变化并落库，自动去重
- **图片支持**：arboard 读图片 → image crate 编码 PNG + 160px 缩略图 → SQLite
  BLOB 存储；历史列表展示缩略图，点击复制回剪贴板原图；`image` crate 编译期嵌入，`base64` 传输缩略图 data URL
- **历史列表**：置顶优先、时间倒序；点击条目复制回剪贴板；支持置顶、删除、清空
- **全局热键**：`Ctrl+Shift+V` 显示/隐藏窗口（配合 `skipTaskbar`）
- **SQLite 持久化**：Diesel ORM（query builder，无手写 CRUD SQL），数据存于 `%APPDATA%/com.raindrops.desktop/history.db`
- **搜索**：历史页顶部搜索框，200ms 防抖，Rust 侧 `LIKE` 模糊匹配，置顶优先、时间倒序
- **虚拟化**：移植 FretLogic 的 `useVirtualRows`（基于 `@tanstack/vue-virtual`）——动态加载内核、行数 <
  30 自动降级全量渲染、行高实测、按 id 做 key
- **拖拽排序**：sortablejs（参考 FretLogic 直接用原生库而非 Vue 封装），全量列表可拖拽；排序落库到 `sort_order`
  列（置顶仍优先，组内按手动顺序），链路贯通 domain port → use case → Tauri 命令 → SQLite
- **服务端分页**：每页 40 条，Diesel `count + offset/limit`，滚动到底部自动加载下一页，底部显示 `已加载/总数`
- **前端 DDD 落地**：domain（实体 + 仓储 port）→ application（用例）→ infrastructure（Tauri 实现）→
  composition（唯一装配入口）→ presentation（store/视图），依赖单向、用例只依赖 port
- **托盘图标**：左键显示/隐藏窗口，右键菜单（显示窗口 / 设置 / 退出）
- **设置页**：主题三选一（亮/暗/跟随系统）、历史保留条数、窗口大小四档、紧凑排列、开机自启开关（Reka UI
  Switch）、快捷键说明、清空历史，全部持久化到 SQLite `app_settings` 表
- **紧凑排列**：文本条目按「正文行数」设置显示（1–5 行），隐藏时间和操作按钮；悬浮时右侧滑出“更多”按钮，点击打开操作菜单。图片缩略图缩为 34px，仍保留按钮和时间
- **检查更新**：GitHub 与 Gitee 发布版并行检查，谁先返回可用版本就采用并中止另一个；有新版本时由官方 updater 下载并安装后自动重启，安装失败时回退到 Release 下载页，两处都还没有 Release 时给出明确提示
- **前端页面**：历史页 + 设置页，hash 路由，Pinia 管理状态
- 全局文字禁选中（输入框等可交互元素例外）；窗口主体右键菜单已拦截
- **删除/复制不会被轮询插回**：删除/清空时抑制对应指纹，复制时写前+读回双重抑制；剪贴板内容真正变化后自动恢复捕获
- **图片指纹用像素 MD5**（`md5`
  crate）：PNG 字节经剪贴板往返会被重新编码，故对解码后的 RGBA 像素取 MD5，保证库里与轮询读回的指纹一致；旧库图片在
  `open()` 时自动迁移
- **动画**：路由切换淡入淡出（`mode="out-in"`）；列表增删/重排用 TransitionGroup（FLIP + 缩放淡入淡出），命名约定对齐 FretLogic

## 开发

```bash
pnpm install          # 安装依赖
pnpm dev:desktop      # 后台启动应用（立即返回，不阻塞）
pnpm dev:log          # 查看应用日志
pnpm dev:stop         # 停止应用
pnpm typecheck        # TypeScript 类型检查
pnpm build            # 前端生产构建
cd src-tauri && cargo check   # Rust 侧检查
```

打包：`pnpm tauri build`（需要更新签名私钥，见下节“发布”；仅本地验证可临时把 `bundle.createUpdaterArtifacts` 置为
`false`）

## 发布

推送 `v*` tag 触发 `.github/workflows/release.yml`：

1. 校验 tag 与 `package.json` / `Cargo.toml` / `Cargo.lock` / `tauri.conf.json` 版本一致；
2. 构建 NSIS 安装包与 updater 产物（`latest.json` + `.sig`）并发布 GitHub Release；
3. 发布后校验 Release 不是草稿/预发布，并确认 `latest.json`、`.sig` 与 `*-setup.exe` 都已上传。

仓库需要配置两个 Actions secret：`TAURI_SIGNING_PRIVATE_KEY`（本地 `.tauri/raindrops.key` 的内容）与
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD`（生成密钥时设置的密码）。公钥已写入 `src-tauri/tauri.conf.json` 的
`plugins.updater.pubkey`，私钥文件已被 `.gitignore` 忽略，禁止提交。

### 同步到 Gitee（可选）

配置 Actions secret `GITEE_TOKEN`（Gitee 私人令牌，需要 projects 权限）；可选仓库 variables `GITEE_OWNER` /
`GITEE_REPO`（默认 `look1e/Raindrops`）。GitHub Release 校验通过后，workflow 会把安装包、
签名和改写成 Gitee 下载地址的 `latest.json` 上传到同名 Gitee Release。

Gitee 仅作为手动下载镜像，客户端自动更新仍以 GitHub 为源；Gitee 仓库需要先同步到对应 tag（仓库镜像会同步 tag）。

客户端检查更新会并行请求 GitHub `releases/latest` 与 Gitee Releases
API，先返回可用版本的一方生效并中止另一个请求；正式版本必须通过该 workflow 发布，不要手工上传草稿或预发布版本。Gitee 仓库需要已创建并与 GitHub 同步 tag，否则该数据源会被跳过。

## License

[MIT](LICENSE) © 2026 lo0kie
