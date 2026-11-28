// 发布平台注册表：当前只启用 Windows x64。
// 新增架构时：在这里加一条配置，并在 CI 里构建对应 Rust target；
// 发布校验与 Gitee 上传会按这里的 installerSuffix 自动匹配产物。
export const RELEASE_PLATFORMS = [
  {
    platform: 'windows-x86_64',
    target: 'x86_64-pc-windows-msvc',
    arch: 'x64',
    installerSuffix: '_x64-setup.exe',
    enabled: true,
  },
  // 预留：启用前需要 CI 先构建对应 target，并确认 Tauri NSIS 支持。
  // {
  //   platform: 'windows-i686',
  //   target: 'i686-pc-windows-msvc',
  //   arch: 'x86',
  //   installerSuffix: '_x86-setup.exe',
  //   enabled: false,
  // },
  // {
  //   platform: 'windows-aarch64',
  //   target: 'aarch64-pc-windows-msvc',
  //   arch: 'arm64',
  //   installerSuffix: '_arm64-setup.exe',
  //   enabled: false,
  // },
];

export function enabledPlatforms() {
  return RELEASE_PLATFORMS.filter(item => item.enabled);
}

export function platformForInstaller(fileName) {
  return enabledPlatforms().find(item => fileName.endsWith(item.installerSuffix)) ?? null;
}
