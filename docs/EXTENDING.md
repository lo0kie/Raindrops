# 扩展指南

## 扩展点索引

| 想扩展                       | 需要改的入口                                                                                                               |
| ---------------------------- | -------------------------------------------------------------------------------------------------------------------------- |
| 剪贴板内容类型               | 前端 `src/presentation/content/kinds.ts`；Rust `ContentKind` + 捕获/存储/备份                                              |
| 主题 / 强调色 / 窗口尺寸档位 | `src/presentation/theme/themes.json`、`themes.ts`、`src/presentation/settings/options.ts`、`src/domain/entity/settings.ts` |
| 界面语言                     | `src/presentation/i18n/index.ts` 的 `LOCALES`                                                                              |
| 设置项                       | 前端 `Settings` + `src/infrastructure/tauri/settings-schema.ts` + store；Rust `keys` + `settings_effects.rs`               |
| 平台能力                     | `PlatformPort` / `PlatformCapabilities`；窗口相关 `WindowControlPort` / `WindowEffectsPort`                                |
| 更新源                       | 预检查 `UpdateRepository`，安装 `UpdaterRepository`                                                                        |
| 存储 / 文件 / 对话框 / 日志  | `src-tauri/src/application/port.rs` 的端口 + infrastructure 实现                                                           |
| 复制/粘贴内容后处理          | `ClipboardEntryTransformer`（无 UI 入口），在 `composition.rs` 替换 `PassthroughTransformer`                               |
| 备份格式                     | `src-tauri/src/application/backup.rs` 的 `BACKUP_VERSION` 与导入/导出                                                      |
| 托盘菜单 / 快捷键动作        | `src-tauri/src/presentation/tray.rs`、`presentation/window.rs`                                                             |

新增一个端口时，只需在 `src-tauri/src/application/service.rs` 的 `AppStateDeps` 加字段、在
`composition.rs` 组装实现，不需要改构造函数参数顺序。

## 新增主题

1. 在 `src/presentation/theme/themes.json` 的 `themes` 里追加一项：`id`、`labelKey`、`colorScheme`、
   10 个语义 token，以及 `opaqueTokens`（关闭模糊/失焦时的实色覆盖）。
2. 在 `src/presentation/i18n/locales/*.json` 补 `settings.themes.<id>` 文案。
3. 在 `src/domain/entity/settings.ts` 的 `THEME_MODES` / `ThemeMode` 增加 id。
4. 同步后端设置契约：`shared/settings.json` 的 `theme.values` 与 Rust `Settings::validate`，
   否则新主题保存时会被后端回退成默认主题。

设置页的主题下拉会自动出现新选项；配色与实色覆盖也会随 JSON 自动生效。

## 新增强调色 / 窗口尺寸档位

1. 在 `src/domain/entity/settings.ts` 扩展对应联合类型与校验函数。
2. 在 `src/presentation/settings/options.ts` 的 `ACCENT_OPTIONS` / `WINDOW_SIZE_OPTIONS` 追加下拉项。
3. 强调色还需要在 `src/presentation/theme/themes.ts` 的 `ACCENT_COLOR_VALUES` 补明暗两档色值；
   自定义颜色使用独立的 `accentCustomColor` 设置项，前端 `normalizeHexColor` 与 Rust `Settings::validate`
   都会校验 `#RRGGBB`。
4. 在语言 JSON 补文案；窗口尺寸还需要在 Rust `Settings::validate` 与 `WINDOW_SIZES` 同步。

## 新增语言

1. 复制 `src/presentation/i18n/locales/zh-CN.json` 为目标语言 JSON 并翻译。
2. 在 `src/presentation/i18n/index.ts` 的 `LOCALES` 注册：
   ```ts
   import enUS from "./locales/en-US.json" with { type: "json" };
   const LOCALES = { "zh-CN": ..., "en-US": { labelKey: "settings.locales.enUS", messages: enUS } };
   ```
3. 在语言 JSON 补 `settings.locales.enUS`，并把 `Language` 类型扩展到新 locale。
4. `resolveLocale` 会自动按 `navigator.language` 选择已注册语言，找不到回退中文。

## 新增设置项

1. 在 `Settings` 接口和 `DEFAULT_SETTINGS` 加字段。
2. 在 `src/infrastructure/tauri/settings-schema.ts` 加一条定义（storageKey / parse / serialize）。
3. 在 `src/presentation/stores/settings.ts` 暴露 ref 和 setter（内部调用 `settingsUseCases.update(key, value)`）。
4. 在设置页用 `SettingRow` + `SettingSelect` / `Switch` 组合 UI。
5. 如果 Rust 侧也需要默认值，在 `src-tauri/src/domain/service.rs` 的 `keys` / `Settings::defaults` 补上。
6. 如果该设置需要同步系统状态（自启、托盘、窗口等），在
   `src-tauri/src/application/settings_effects.rs` 的 `EFFECTS` 追加一项；不需要改动 `set_setting`。

## 复制内容后处理（无 UI 入口）

复制与粘贴都会经过 `ClipboardCapture::copy_item`，写回剪贴板前会调用
`application/port.rs` 的 `ClipboardEntryTransformer::transform`：

1. 实现 `ClipboardEntryTransformer`：返回 `Ok(Some(ClipboardPayload::Text(..)))` 或
   `ClipboardPayload::Image(png)` 时完全覆盖写回内容；返回 `Ok(None)`（默认）保持原条目。
2. 返回 `Err` 会中止本次复制/粘贴并把错误抛给前端。
3. 在 `src-tauri/src/composition.rs` 把 `AppStateDeps` 里的 `PassthroughTransformer` 换成自定义实现。
4. 覆盖后的文本指纹会自动加入抑制集合，不会被监听循环重新捕获入库；无需额外处理。

该扩展点没有 UI 入口，也不会改动历史条目本身，只影响写回剪贴板的内容。

## 新增剪贴板内容类型

1. Rust：扩展 `ContentKind`（以及 `has_attachment` / `is_image` 等能力声明）、`ClipboardItem` 构造、
   捕获逻辑、`ClipboardRepository` 与 SQLite 映射。
2. 前端：扩展 `ContentKind`，在 `src/presentation/content/kinds.ts` 追加一条 `ContentKindDefinition`。
   筛选栏、行高估算、分词/预览开关会自动跟随注册表；`HistoryItem` 不再需要新增 `kind === ...` 分支。
3. 如果新类型带二进制附件：扩展 `ClipboardPort` / `ImageCodecPort` 或新增附件端口，并同步
   `backup.rs` 的导入导出。
4. 如果新类型需要新的系统能力：在 `application/port.rs` 加端口，在 `AppStateDeps` 加字段，
   在 `lib.rs` 绑定实现。

## 新增平台

1. 实现 `PlatformPort`（能力探测）与 `WindowControlPort`（焦点/粘贴/光标）。
2. 如需要原生材质，实现 `WindowEffectsPort`；如窗口隐藏逻辑不同，实现 `WindowVisibilityPort`。
3. 在 `src-tauri/src/lib.rs` 的 `AppStateDeps` 里替换对应实现。
4. 前端通过 `PlatformCapabilities` 自动禁用不可用设置项，不需要写平台分支。

## 新增发布架构（已预留，当前只启用 x64）

1. 在 `scripts/release-platforms.mjs` 的 `RELEASE_PLATFORMS` 增加一条配置（`platform` / `target` /
   `installerSuffix`），把 `enabled` 设为 `true`。
2. CI 安装对应 Rust target，并为该 target 执行 `tauri build --target ... --bundles nsis`。
3. 为每个 target 生成/合并 `latest.json` 里的 `platforms` 条目，确保签名与安装包对应。
4. 产物名必须匹配 `installerSuffix`（如 `_x64-setup.exe`）。

发布校验 `scripts/verify-release-assets.mjs` 和 Gitee 上传 `scripts/upload-gitee.mjs` 会自动按注册表检查各架构安装包与
`.sig`；未实现的架构保持 `enabled: false` 即可。

## 新增更新源

- 预检查（版本/发布说明）：实现 `UpdateRepository`（当前为 GitHub Releases）。
- 下载安装：实现 `UpdaterRepository`（当前为官方 updater）。
- 在 `src/composition/bootstrap.ts` 替换绑定；`settings` 页面不需要改。

## 新增用例

- 前端：在 `src/application/use-case/` 加文件，通过 `src/composition/bootstrap.ts` 绑定端口。
- Rust：在 `src-tauri/src/application/use_case.rs` 加函数，由 `presentation/command.rs` 薄封装暴露。
- 新增 Tauri 命令后无需手动登记：`scripts/check-commands.mjs` 会比对 `generate_handler!` 与前端
  `invoke` 调用，`pnpm check` 自动执行并报告命令名、必填参数或参数名不一致。
