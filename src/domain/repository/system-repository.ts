// 领域端口：Windows 系统集成（Win+V 让位、管理员提权、提权自启）。
// 非 Windows 平台由 Rust 侧返回空实现，UI 按平台能力裁剪入口。
/** 系统集成端口：只暴露业务语义，不泄漏注册表/计划任务细节 */
export interface SystemRepository {
  /** 当前进程是否已以管理员身份运行 */
  isElevated(): Promise<boolean>;
  /** 以管理员身份重启应用；UAC 被取消时抛错 */
  restartAsAdmin(): Promise<void>;
  /** Win+V 是否已让位给本应用 */
  isWinVOptimized(): Promise<boolean>;
  /** 让位/恢复 Win+V；返回注册表是否实际改动 */
  setWinVOptimized(enable: boolean): Promise<boolean>;
  /** 重启资源管理器让热键改动生效 */
  restartExplorer(): Promise<void>;
  /** 提权自启任务是否已安装 */
  isElevatedAutostartEnabled(): Promise<boolean>;
  /** 开关提权自启（通过一次性提权 helper） */
  setElevatedAutostart(enable: boolean): Promise<void>;
}
