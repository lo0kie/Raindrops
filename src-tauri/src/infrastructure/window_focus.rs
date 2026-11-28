//! Windows 前台窗口焦点记录与粘贴按键模拟。
//!
//! 展示本应用窗口前记下用户原本所在的窗口，粘贴时写回剪贴板、隐藏窗口、恢复那个窗口，
//! 再发送 Ctrl+V。非 Windows 平台保留空实现，保证其他平台仍可编译。

use crate::application::port::WindowControlPort;
use crate::domain::entity::now_millis;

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
    GetClassNameW, GetCursorPos, GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible,
    SW_RESTORE, SetForegroundWindow, ShowWindow,
};

/// 失焦后延迟采样的等待时间（毫秒）：留给用户切窗动作完成、前台稳定。
#[cfg(windows)]
const DELAY_SAMPLE_MS: u64 = 180;

/// 粘贴流程结束后的保护期（毫秒）：hide 引发的失焦事件可能异步延迟到达，
/// 这段时间内到达的失焦一律视为粘贴副作用，不刷新前台记录。
#[cfg(windows)]
const PASTE_GUARD_MS: i64 = 400;

/// 上次粘贴流程结束的时间戳（毫秒），供延迟采样辨别迟到的失焦事件。
#[cfg(windows)]
static LAST_PASTE_END: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// 显示本应用窗口前的前台窗口句柄（原始值，避免跨线程持有 Win32 句柄类型）
static LAST_FOREGROUND: std::sync::Mutex<Option<isize>> = std::sync::Mutex::new(None);

/// 粘贴流程进行中：此时窗口隐藏/失焦是程序主动触发的，不能用它覆盖前台记录
static PASTE_IN_PROGRESS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// 窗口失焦时调用：把用户新切到的前台窗口更新为粘贴目标。
/// 粘贴流程自身引发的失焦要跳过，否则会把记录污染成桌面或刚恢复的目标窗口。
///
/// 失焦事件触发瞬间，Windows 的前台窗口往往还是桌面或正处于切换中间态，
/// 立刻采样会把这些窗口记成粘贴目标。因此延迟到切换完成后再采样。
///
/// # 返回
/// 无返回值；仅在非粘贴流程中刷新全局前台窗口记录。
pub fn remember_foreground_on_blur() {
    if PASTE_IN_PROGRESS.load(std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    #[cfg(windows)]
    std::thread::spawn(|| {
        // 给 Windows 完成焦点切换留出时间，避免在切换中间态采样到桌面
        std::thread::sleep(Duration::from_millis(DELAY_SAMPLE_MS));
        // 延迟期间可能已进入粘贴流程，此时不能再覆盖前台记录
        if PASTE_IN_PROGRESS.load(std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        // hide 引发的失焦事件可能迟到：若粘贴刚结束不久，这次失焦属于粘贴副作用，跳过
        let last_end = LAST_PASTE_END.load(std::sync::atomic::Ordering::SeqCst) as i64;
        if now_millis().saturating_sub(last_end) < PASTE_GUARD_MS {
            return;
        }
        remember_foreground();
    });
    #[cfg(not(windows))]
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
    #[cfg(windows)]
    if !value {
        // 记录粘贴结束时刻，供延迟采样跳过 hide 引发、迟到到达的失焦事件
        LAST_PASTE_END.store(now_millis() as u64, std::sync::atomic::Ordering::SeqCst);
    }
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
        // 桌面、任务栏等 shell 窗口不是粘贴目标：切到桌面时前台是 Progman/WorkerW，
        // 记成目标会导致下次粘贴「往前找」到这些非输入窗口而不是用户真正的应用
        if !is_text_input_target(hwnd) {
            log::debug!("前台窗口不是输入目标，跳过记录: pid={pid}");
            return;
        }
        if let Ok(mut saved) = LAST_FOREGROUND.lock() {
            *saved = Some(hwnd.0 as isize);
            log::debug!("记录前台窗口 hwnd={:?} pid={pid}", hwnd.0);
        }
    }
}

/// 判断窗口是否是合理的粘贴目标：必须可见，且不属于桌面/任务栏等 shell 窗口类。
/// 这些窗口类没有可粘贴的输入区，把它们记成目标会让粘贴落在错误位置。
///
/// # 参数
/// - `hwnd`: 待判断的窗口句柄，调用前需确认有效。
///
/// # 返回
/// `true` 表示可作为粘贴目标；`false` 表示是桌面/任务栏等应忽略的窗口。
#[cfg(windows)]
unsafe fn is_text_input_target(hwnd: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() {
            return false;
        }
        let mut class = [0u16; 64];
        let len = GetClassNameW(hwnd, &mut class);
        let name = String::from_utf16_lossy(&class[..len as usize]).to_ascii_lowercase();
        !matches!(
            name.as_str(),
            "progman" | "workerw" | "shell_traywnd" | "shell_secondarytraywnd"
        )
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
