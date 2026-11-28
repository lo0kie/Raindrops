//! Windows 前台窗口焦点记录与粘贴按键模拟。
//!
//! 展示本应用窗口前记下用户原本所在的窗口，粘贴时写回剪贴板、隐藏窗口、恢复那个窗口，
//! 再发送 Ctrl+V。非 Windows 平台保留空实现，保证其他平台仍可编译。

use crate::application::port::WindowControlPort;

#[cfg(windows)]
use std::ffi::c_void;
#[cfg(windows)]
use std::time::Duration;
#[cfg(windows)]
use windows::Win32::Foundation::{HWND, POINT};
#[cfg(windows)]
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
#[cfg(windows)]
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VK_CONTROL, VK_V,
};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsWindow, SW_RESTORE, SetForegroundWindow,
    ShowWindow,
};

/// 显示本应用窗口前的前台窗口句柄（原始值，避免跨线程持有 Win32 句柄类型）
static LAST_FOREGROUND: std::sync::Mutex<Option<isize>> = std::sync::Mutex::new(None);

/// 粘贴流程进行中：此时窗口隐藏/失焦是程序主动触发的，不能用它覆盖前台记录
static PASTE_IN_PROGRESS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// 窗口失焦时调用：把用户新切到的前台窗口更新为粘贴目标。
/// 粘贴流程自身引发的失焦要跳过，否则会把记录污染成桌面或刚恢复的目标窗口。
///
/// # 返回
/// 无返回值；仅在非粘贴流程中刷新全局前台窗口记录。
pub fn remember_foreground_on_blur() {
    if PASTE_IN_PROGRESS.load(std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    remember_foreground();
}

/// 标记粘贴流程开始/结束，供失焦回调辨别是否为用户主动切换应用。
///
/// # 参数
/// - `value`: `true` 表示粘贴流程开始（此间失焦应被忽略），`false` 表示流程结束。
///
/// # 返回
/// 无返回值；更新全局 `PASTE_IN_PROGRESS` 原子标志。
pub fn set_paste_in_progress(value: bool) {
    PASTE_IN_PROGRESS.store(value, std::sync::atomic::Ordering::SeqCst);
}

/// 在显示本应用窗口之前调用：记下用户此前所在的窗口。
/// 通过 `GetForegroundWindow` 读取句柄并排除本进程窗口，只保存原始句柄值以跨线程持有。
///
/// # 返回
/// 无返回值；句柄保存在全局 `LAST_FOREGROUND` 中，供粘贴时恢复。
#[cfg(windows)]
pub fn remember_foreground() {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return;
        }
        // 已经是本应用的窗口时不覆盖，避免把「上一次打开前的应用」记成自己
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == std::process::id() {
            return;
        }
        if let Ok(mut saved) = LAST_FOREGROUND.lock() {
            *saved = Some(hwnd.0 as isize);
        }
    }
}

/// 非 Windows 平台没有等价的前台窗口概念，空实现让调用方无需分支。
///
/// # 返回
/// 无返回值；不记录任何窗口，后续粘贴直接投递给当前前台窗口（若平台支持）。
#[cfg(not(windows))]
pub fn remember_foreground() {}

/// 当前鼠标的物理屏幕坐标，用于「在鼠标位置显示」。
/// Windows 下通过 `GetCursorPos` 读取，失败时返回 `None`。
///
/// # 返回
/// `Some((x, y))` 为屏幕像素坐标；获取失败时为 `None`。
#[cfg(windows)]
pub fn cursor_position() -> Option<(i32, i32)> {
    let mut point = POINT { x: 0, y: 0 };
    unsafe {
        GetCursorPos(&mut point).ok()?;
    }
    Some((point.x, point.y))
}

/// 非 Windows 平台暂不提供光标定位，返回 None 让窗口退回默认位置。
///
/// # 返回
/// 恒为 `None`。
#[cfg(not(windows))]
pub fn cursor_position() -> Option<(i32, i32)> {
    None
}

/// 恢复此前窗口并发送 Ctrl+V；没有记录时直接向当前前台窗口发送。
/// 依次恢复最小化窗口、调用 `force_foreground` 激活、短暂等待激活完成后投递按键。
///
/// # 返回
/// 无返回值；失败均静默降级（句柄失效则跳过恢复，仅尝试按键注入）。
#[cfg(windows)]
pub fn restore_foreground_and_paste() {
    let saved = LAST_FOREGROUND.lock().ok().and_then(|guard| *guard);
    unsafe {
        if let Some(raw) = saved {
            let hwnd = HWND(raw as *mut c_void);
            if IsWindow(Some(hwnd)).as_bool() {
                if IsIconic(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                }
                force_foreground(hwnd);
                // 给目标窗口一点时间完成激活，再投递按键
                std::thread::sleep(Duration::from_millis(60));
            }
        }
        send_ctrl_v();
    }
}

/// 非 Windows 平台无法注入按键，空实现降级为仅复制剪贴板内容。
///
/// # 返回
/// 无返回值；不恢复窗口也不发送按键。
#[cfg(not(windows))]
pub fn restore_foreground_and_paste() {}

/// 当前平台是否能真正模拟粘贴（只有 Windows 实现了按键注入）
///
/// # 返回
/// 恒为 `true`。
#[cfg(windows)]
pub fn paste_supported() -> bool {
    true
}

/// 非 Windows 平台未实现粘贴按键注入，向上层声明不支持。
///
/// # 返回
/// 恒为 `false`。
#[cfg(not(windows))]
pub fn paste_supported() -> bool {
    false
}

/// 用 AttachThreadInput 绕过 Windows 的前台锁定限制，把目标窗口切到前台。
/// 必要时临时把当前线程附加到前台线程与目标线程，`SetForegroundWindow` 后按对称性解除附加。
///
/// # 参数
/// - `hwnd`: 要激活的目标窗口句柄，调用前需确保其仍然有效。
///
/// # 返回
/// 无返回值；前台切换失败被静默忽略，附加/解除附加总是成对执行。
#[cfg(windows)]
unsafe fn force_foreground(hwnd: HWND) {
    unsafe {
        let foreground = GetForegroundWindow();
        let current_thread = GetCurrentThreadId();
        let foreground_thread = GetWindowThreadProcessId(foreground, None);
        let target_thread = GetWindowThreadProcessId(hwnd, None);

        let attach_foreground = foreground_thread != 0
            && foreground_thread != current_thread
            && foreground_thread != target_thread
            && AttachThreadInput(current_thread, foreground_thread, true).as_bool();
        let attach_target = target_thread != 0
            && target_thread != current_thread
            && AttachThreadInput(current_thread, target_thread, true).as_bool();

        let _ = SetForegroundWindow(hwnd);

        if attach_target {
            let _ = AttachThreadInput(current_thread, target_thread, false);
        }
        if attach_foreground {
            let _ = AttachThreadInput(current_thread, foreground_thread, false);
        }
    }
}

/// 按 Ctrl+V：先按 Ctrl 再按 V，最后逆序释放。
///
/// # 返回
/// 无返回值；通过 `SendInput` 一次性投递四个键盘事件，投递结果被忽略。
#[cfg(windows)]
unsafe fn send_ctrl_v() {
    /// 构造一次键盘 `INPUT` 事件。
    ///
    /// # 参数
    /// - `vk`: 虚拟键码，如 `VK_CONTROL`、`VK_V`。
    /// - `up`: `true` 表示抬起（设置 `KEYEVENTF_KEYUP`），`false` 表示按下。
    ///
    /// # 返回
    /// 对应按下/抬起语义的 `INPUT` 结构，供 `SendInput` 批量投递。
    fn key(vk: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY, up: bool) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: 0,
                    dwFlags: if up {
                        KEYEVENTF_KEYUP
                    } else {
                        windows::Win32::UI::Input::KeyboardAndMouse::KEYBD_EVENT_FLAGS::default()
                    },
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    let inputs = [
        key(VK_CONTROL, false),
        key(VK_V, false),
        key(VK_V, true),
        key(VK_CONTROL, true),
    ];
    unsafe {
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

/// `WindowControlPort` 的系统实现：把平台相关的焦点/按键能力聚合为端口对象。
pub struct SystemWindowControl;

impl WindowControlPort for SystemWindowControl {
    /// 委托自由函数记录当前前台窗口。
    ///
    /// # 返回
    /// 无返回值。
    fn remember_foreground(&self) {
        remember_foreground();
    }

    /// 委托自由函数在失焦时更新粘贴目标窗口。
    ///
    /// # 返回
    /// 无返回值。
    fn remember_foreground_on_blur(&self) {
        remember_foreground_on_blur();
    }

    /// 委托自由函数切换粘贴流程标记。
    ///
    /// # 参数
    /// - `value`: `true` 表示粘贴开始，`false` 表示粘贴结束。
    ///
    /// # 返回
    /// 无返回值。
    fn set_paste_in_progress(&self, value: bool) {
        set_paste_in_progress(value);
    }

    /// 委托自由函数读取鼠标屏幕坐标。
    ///
    /// # 返回
    /// `Some((x, y))` 为物理屏幕坐标；平台不支持或读取失败时为 `None`。
    fn cursor_position(&self) -> Option<(i32, i32)> {
        cursor_position()
    }

    /// 委托自由函数恢复前台窗口并模拟粘贴。
    ///
    /// # 返回
    /// 无返回值。
    fn restore_foreground_and_paste(&self) {
        restore_foreground_and_paste();
    }

    /// 委托自由函数查询平台是否支持按键注入。
    ///
    /// # 返回
    /// `true` 表示支持模拟粘贴，否则上层应只写剪贴板。
    fn paste_supported(&self) -> bool {
        paste_supported()
    }
}
