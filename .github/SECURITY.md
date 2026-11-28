# Security Policy

## 支持的版本

只为最新发布版本提供安全修复，旧版本请先升级再复测。

| 版本     | 支持 |
| -------- | ---- |
| 最新发布 | ✅   |
| 更早版本 | ❌   |

## 报告漏洞

请不要公开提交 Issue。请使用 GitHub 的私密漏洞报告：

https://github.com/lo0kie/Raindrops/security/advisories/new

报告中请尽量包含：

- Raindrops 版本（设置页底部可见）
- Windows 版本与 WebView2 版本
- 复现步骤与影响范围（例如是否可读取剪贴板、是否能绕过更新签名校验）
- 相关日志：`%LOCALAPPDATA%\com.raindrops.desktop\logs\raindrops.log`
  （日志默认不记录剪贴板正文，贴出前仍建议自行检查）

我们会在 7 天内确认收到，并在修复版本发布后致谢（如你愿意公开署名）。
