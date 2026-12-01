//! Windows 系统集成：Win+V 系统热键让位、管理员提权重启、提权自启任务。
//! 三个能力只在 Windows 生效，其他平台提供空实现保证统一编译；
//! 全部是进程外系统操作（注册表 / schtasks / ShellExecute），集中在此避免散落到 command。

#[cfg(target_os = "windows")]
mod platform {
    use std::ffi::OsStr;
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    use std::time::Duration;

    use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
    use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken, WaitForSingleObject};
    use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW, ShellExecuteW};
    use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};
    use windows::core::PCWSTR;
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};

    pub const TASK_ARG: &str = "--elevated-autostart";
    pub const INSTALL_HELPER_ARG: &str = "--install-elevated-autostart";
    pub const UNINSTALL_HELPER_ARG: &str = "--uninstall-elevated-autostart";
    pub const MINIMIZED_ARG: &str = "--minimized";
    /// 管理员重启的命令行标记：新进程必须绕过单实例插件，否则会被当作第二个实例退出。
    pub const ELEVATED_RESTART_ARG: &str = "--elevated-restart";

    const TASK_NAME: &str = r"Raindrops\ElevatedAutostart";
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    fn to_wide(value: &str) -> Vec<u16> {
        OsStr::new(value).encode_wide().chain(std::iter::once(0)).collect()
    }

    fn exe_path() -> Result<String, String> {
        std::env::current_exe()
            .map(|path| path.to_string_lossy().to_string())
            .map_err(|e| format!("读取可执行文件路径失败: {e}"))
    }

    pub fn is_elevated() -> bool {
        unsafe {
            let mut token = HANDLE::default();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
                return false;
            }
            let mut elevation = TOKEN_ELEVATION::default();
            let mut length = 0u32;
            let ok = GetTokenInformation(
                token,
                TokenElevation,
                Some(&mut elevation as *mut _ as *mut c_void),
                std::mem::size_of::<TOKEN_ELEVATION>() as u32,
                &mut length,
            )
            .is_ok();
            let _ = CloseHandle(token);
            ok && elevation.TokenIsElevated != 0
        }
    }

    pub fn restart_as_admin() -> Result<(), String> {
        let exe = to_wide(&exe_path()?);
        let verb = to_wide("runas");
        let args = to_wide(ELEVATED_RESTART_ARG);
        unsafe {
            let result = ShellExecuteW(
                None,
                PCWSTR::from_raw(verb.as_ptr()),
                PCWSTR::from_raw(exe.as_ptr()),
                PCWSTR::from_raw(args.as_ptr()),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
            if result.0 as usize <= 32 {
                return Err("以管理员启动失败或已取消 UAC 授权".to_owned());
            }
        }
        Ok(())
    }

    /// 管理员重启启动时释放单实例锁：旧进程会主动退出，新进程接管同一个应用实例。
    pub fn release_single_instance(app: &tauri::AppHandle) {
        tauri_plugin_single_instance::destroy(app);
    }

    /// Win+V 让位：禁用系统剪贴板历史 + 在 DisabledHotkeys 加/删 V。
    /// 返回是否实际改动（调用方据此决定是否需重启 explorer）。
    pub fn disable_win_v(enable: bool) -> Result<bool, String> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let mut changed = false;

        let advanced = hkcu
            .create_subkey_with_flags(
                "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced",
                KEY_READ | KEY_WRITE,
            )
            .map(|(key, _)| key)
            .map_err(|e| format!("打开资源管理器高级设置失败: {e}"))?;
        let current: String = advanced.get_value("DisabledHotkeys").unwrap_or_default();
        let has_v = current.to_uppercase().contains('V');
        if enable && !has_v {
            let next = if current.is_empty() {
                "V".to_owned()
            } else {
                format!("{current}V")
            };
            advanced
                .set_value("DisabledHotkeys", &next)
                .map_err(|e| format!("写入 DisabledHotkeys 失败: {e}"))?;
            changed = true;
        } else if !enable && has_v {
            let clean: String = current.to_uppercase().chars().filter(|&c| c != 'V').collect();
            if clean.is_empty() {
                let _ = advanced.delete_value("DisabledHotkeys");
            } else {
                advanced
                    .set_value("DisabledHotkeys", &clean)
                    .map_err(|e| format!("恢复 DisabledHotkeys 失败: {e}"))?;
            }
            changed = true;
        }
        drop(advanced);

        let clipboard = hkcu
            .create_subkey_with_flags("Software\\Microsoft\\Clipboard", KEY_READ | KEY_WRITE)
            .map(|(key, _)| key)
            .map_err(|e| format!("打开剪贴板设置失败: {e}"))?;
        let value: u32 = if enable { 0 } else { 1 };
        for name in ["EnableClipboardHistory", "EnableCloudClipboard"] {
            let previous = clipboard.get_value::<u32, _>(name).ok();
            clipboard
                .set_value(name, &value)
                .map_err(|e| format!("写入 {name} 失败: {e}"))?;
            if previous != Some(value) {
                changed = true;
            }
        }
        Ok(changed)
    }

    /// 查询 Win+V 是否已被让位（V 被禁用且系统剪贴板历史关闭）
    pub fn is_win_v_disabled() -> Result<bool, String> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let v_disabled = hkcu
            .open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced")
            .ok()
            .and_then(|key| key.get_value::<String, _>("DisabledHotkeys").ok())
            .map(|value: String| value.to_uppercase().contains('V'))
            .unwrap_or(false);
        let history_off = hkcu
            .open_subkey("Software\\Microsoft\\Clipboard")
            .ok()
            .and_then(|key| key.get_value::<u32, _>("EnableClipboardHistory").ok())
            .map(|value| value == 0)
            .unwrap_or(false);
        Ok(v_disabled && history_off)
    }

    /// 重启资源管理器让热键改动生效：先结束进程，等待系统自动拉起；
    /// 未自动恢复时显式启动，避免任务栏与桌面一直缺失。
    pub fn restart_explorer() -> Result<(), String> {
        let status = Command::new("taskkill")
            .args(["/F", "/IM", "explorer.exe"])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| format!("重启资源管理器失败: {e}"))?;
        if !status.success() {
            log::warn!("结束资源管理器失败，若其已退出将尝试直接启动");
        }
        // 给 Windows 自动拉起留出时间；仍未恢复则手动启动
        std::thread::sleep(Duration::from_millis(800));
        if !explorer_running() {
            Command::new("explorer.exe")
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|e| format!("启动资源管理器失败: {e}"))?;
            log::info!("资源管理器未自动恢复，已手动启动");
        }
        Ok(())
    }

    /// 资源管理器进程是否在运行
    fn explorer_running() -> bool {
        Command::new("tasklist")
            .args(["/FI", "IMAGENAME eq explorer.exe", "/NH"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map(|output| {
                String::from_utf8_lossy(&output.stdout)
                    .to_lowercase()
                    .contains("explorer.exe")
            })
            .unwrap_or(false)
    }

    fn current_user() -> String {
        let name = std::env::var("USERNAME").unwrap_or_default();
        match std::env::var("USERDOMAIN") {
            Ok(domain) if !domain.is_empty() => format!("{domain}\\{name}"),
            _ => name,
        }
    }

    fn xml_escape(value: &str) -> String {
        value
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    }

    /// 计划任务 XML 模板：登录时以最高权限启动，关闭电池/时限默认限制。
    /// 独立成资源文件，编译期嵌入，运行时仅替换 exe/user 占位符。
    const TASK_XML_TEMPLATE: &str = include_str!("../../resources/elevated-autostart.xml");

    /// 生成计划任务定义：转义后填入模板占位符。
    fn task_xml(exe: &str, user: &str) -> String {
        TASK_XML_TEMPLATE
            .replace("{exe}", &xml_escape(exe))
            .replace("{user}", &xml_escape(user))
            .replace("{args}", &format!("{MINIMIZED_ARG} {TASK_ARG}"))
    }

    pub fn is_elevated_autostart_installed() -> bool {
        Command::new("schtasks")
            .args(["/Query", "/TN", TASK_NAME])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map(|output| output.status.success())
            .unwrap_or(false)
    }

    /// 安装提权自启任务（需管理员权限，通常由 helper 提权后执行）；成功后清注册表 Run 键。
    pub fn install_elevated_autostart() -> Result<(), String> {
        let xml = task_xml(&exe_path()?, &current_user());
        let mut bytes = vec![0xFF, 0xFE];
        bytes.extend(xml.encode_utf16().flat_map(u16::to_le_bytes));
        let path = std::env::temp_dir().join(format!("raindrops-autostart-{}.xml", std::process::id()));
        std::fs::write(&path, bytes).map_err(|e| format!("写入任务定义失败: {e}"))?;
        let status = Command::new("schtasks")
            .args(["/Create", "/TN", TASK_NAME, "/XML"])
            .arg(&path)
            .arg("/F")
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        let _ = std::fs::remove_file(&path);
        let status = status.map_err(|e| format!("创建计划任务失败: {e}"))?;
        if !status.success() {
            return Err("创建提权自启任务失败，需要管理员权限".to_owned());
        }
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(key) = hkcu.open_subkey_with_flags(
            "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
            KEY_WRITE | KEY_READ,
        ) {
            let _ = key.delete_value("raindrops");
        }
        Ok(())
    }

    pub fn uninstall_elevated_autostart() -> Result<(), String> {
        if !is_elevated_autostart_installed() {
            return Ok(());
        }
        let status = Command::new("schtasks")
            .args(["/Delete", "/TN", TASK_NAME, "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| format!("删除计划任务失败: {e}"))?;
        if !status.success() {
            return Err("删除提权自启任务失败".to_owned());
        }
        Ok(())
    }

    /// 用提权 helper（同一 exe 带参数）安装/卸载任务：只弹一次 UAC，
    /// 提权子进程完成后退出，不开第二个 UI。
    pub fn run_elevated_helper(install: bool) -> Result<(), String> {
        let exe = to_wide(&exe_path()?);
        let arg = to_wide(if install {
            INSTALL_HELPER_ARG
        } else {
            UNINSTALL_HELPER_ARG
        });
        let verb = to_wide("runas");
        unsafe {
            let mut info = SHELLEXECUTEINFOW {
                cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
                fMask: SEE_MASK_NOCLOSEPROCESS,
                lpVerb: PCWSTR::from_raw(verb.as_ptr()),
                lpFile: PCWSTR::from_raw(exe.as_ptr()),
                lpParameters: PCWSTR::from_raw(arg.as_ptr()),
                nShow: SW_HIDE.0,
                ..Default::default()
            };
            if ShellExecuteExW(&mut info).is_err() || info.hProcess.is_invalid() {
                return Err("提权失败或已取消 UAC 授权".to_owned());
            }
            let wait = WaitForSingleObject(info.hProcess, 60_000);
            let _ = CloseHandle(info.hProcess);
            if wait == WAIT_TIMEOUT {
                return Err("等待提权助手超时".to_owned());
            }
            if wait != WAIT_OBJECT_0 {
                return Err("提权助手执行失败".to_owned());
            }
        }
        for _ in 0..20 {
            if is_elevated_autostart_installed() == install {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Err(if install {
            "提权自启任务未成功创建".to_owned()
        } else {
            "提权自启任务未成功删除".to_owned()
        })
    }

    /// 管理员用户以普通令牌运行且提权任务已安装时，让任务启动提权实例。
    /// 仅处理最小化启动路径，避免打断手动打开的实例。
    fn hand_off_to_task(args: &[String]) -> bool {
        if args.iter().any(|arg| arg == TASK_ARG) || !args.iter().any(|arg| arg == MINIMIZED_ARG) {
            return false;
        }
        if !is_split_token_admin() || !is_elevated_autostart_installed() {
            return false;
        }
        Command::new("schtasks")
            .args(["/Run", "/TN", TASK_NAME])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map(|status| status.success())
            .unwrap_or(false)
    }

    /// 当前用户是管理员但运行在 UAC 分离的限制令牌下
    fn is_split_token_admin() -> bool {
        use windows::Win32::Security::{TOKEN_ELEVATION_TYPE, TokenElevationType, TokenElevationTypeLimited};
        unsafe {
            let mut token = HANDLE::default();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
                return false;
            }
            let mut elevation_type = TOKEN_ELEVATION_TYPE::default();
            let mut length = 0u32;
            let ok = GetTokenInformation(
                token,
                TokenElevationType,
                Some(&mut elevation_type as *mut _ as *mut c_void),
                std::mem::size_of::<TOKEN_ELEVATION_TYPE>() as u32,
                &mut length,
            )
            .is_ok();
            let _ = CloseHandle(token);
            ok && elevation_type == TokenElevationTypeLimited
        }
    }

    /// 启动时 helper 分支：只做系统操作后退出。返回 true 表示进程应立即退出。
    pub fn handle_startup_args(args: &[String]) -> bool {
        if args.iter().any(|arg| arg == INSTALL_HELPER_ARG) {
            match install_elevated_autostart() {
                Ok(()) => std::process::exit(0),
                Err(e) => {
                    eprintln!("[raindrops] 安装提权自启任务失败: {e}");
                    std::process::exit(1);
                }
            }
        }
        if args.iter().any(|arg| arg == UNINSTALL_HELPER_ARG) {
            match uninstall_elevated_autostart() {
                Ok(()) => std::process::exit(0),
                Err(e) => {
                    eprintln!("[raindrops] 卸载提权自启任务失败: {e}");
                    std::process::exit(1);
                }
            }
        }
        hand_off_to_task(args)
    }
}

#[cfg(not(target_os = "windows"))]
mod platform {
    /// 非 Windows 平台全部为空实现
    pub const TASK_ARG: &str = "--elevated-autostart";
    pub const INSTALL_HELPER_ARG: &str = "--install-elevated-autostart";
    pub const UNINSTALL_HELPER_ARG: &str = "--uninstall-elevated-autostart";
    pub const MINIMIZED_ARG: &str = "--minimized";
    pub const ELEVATED_RESTART_ARG: &str = "--elevated-restart";

    pub fn is_elevated() -> bool {
        false
    }
    pub fn restart_as_admin() -> Result<(), String> {
        Err("以管理员重启仅支持 Windows".to_owned())
    }
    pub fn release_single_instance(_app: &tauri::AppHandle) {}
    pub fn disable_win_v(_enable: bool) -> Result<bool, String> {
        Ok(false)
    }
    pub fn is_win_v_disabled() -> Result<bool, String> {
        Ok(false)
    }
    pub fn restart_explorer() -> Result<(), String> {
        Ok(())
    }
    pub fn is_elevated_autostart_installed() -> bool {
        false
    }
    pub fn install_elevated_autostart() -> Result<(), String> {
        Err("提权自启仅支持 Windows".to_owned())
    }
    pub fn uninstall_elevated_autostart() -> Result<(), String> {
        Ok(())
    }
    pub fn run_elevated_helper(_install: bool) -> Result<(), String> {
        Err("提权自启仅支持 Windows".to_owned())
    }
    pub fn handle_startup_args(_args: &[String]) -> bool {
        false
    }
}

pub use platform::*;

/// 系统集成端口实现：把平台函数桥接到 application 层契约。
pub struct TauriSystemIntegration;

impl crate::application::port::SystemPort for TauriSystemIntegration {
    fn is_elevated(&self) -> bool {
        is_elevated()
    }
    fn restart_as_admin(&self) -> Result<(), String> {
        restart_as_admin()
    }
    fn is_win_v_optimized(&self) -> Result<bool, String> {
        is_win_v_disabled()
    }
    fn set_win_v_optimized(&self, enable: bool) -> Result<bool, String> {
        disable_win_v(enable)
    }
    fn restart_explorer(&self) -> Result<(), String> {
        restart_explorer()
    }
    fn is_elevated_autostart_enabled(&self) -> bool {
        is_elevated_autostart_installed()
    }
    fn set_elevated_autostart(&self, enable: bool) -> Result<(), String> {
        if is_elevated() {
            if enable {
                install_elevated_autostart()
            } else {
                uninstall_elevated_autostart()
            }
        } else {
            run_elevated_helper(enable)
        }
    }
}
