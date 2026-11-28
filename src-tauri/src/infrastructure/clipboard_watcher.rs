//! 系统剪贴板事件监听：Windows 走 WM_CLIPBOARDUPDATE，其他平台由上层退回轮询。
//!
//! 事件回调只唤醒串行 worker，不在窗口过程里做读取与落库；
//! worker 忙时的新事件合并为“还有一次待处理”，空闲后捕获最新内容。

#[cfg(windows)]
use std::panic::{AssertUnwindSafe, catch_unwind};
#[cfg(windows)]
use std::sync::{Arc, Condvar, Mutex};

/**
 * 启动平台剪贴板事件监听。
 *
 * # 参数
 * - `callback`: 剪贴板变化后的捕获回调；回调在独立 worker 线程串行执行
 *
 * # 返回
 * Windows 下监听启动成功返回 true；其他平台或启动失败返回 false，调用方应退回轮询。
 */
pub fn spawn_listener(callback: impl Fn() + Send + Sync + 'static) -> bool {
    #[cfg(windows)]
    {
        windows_listener::spawn(Arc::new(callback))
    }
    #[cfg(not(windows))]
    {
        let _ = callback;
        false
    }
}

/**
 * 创建串行捕获 worker：忙时合并事件，只保留一次待处理标记。
 *
 * # 参数
 * - `callback`: 每次剪贴板变化后执行的捕获回调
 *
 * # 返回
 * 唤醒函数；worker 线程启动失败时返回 None，调用方应退回轮询。
 */
#[cfg(windows)]
fn spawn_worker(callback: Arc<dyn Fn() + Send + Sync>) -> Option<Arc<dyn Fn() + Send + Sync>> {
    let pending = Arc::new((Mutex::new(false), Condvar::new()));
    let worker_pending = pending.clone();
    let spawn_result = std::thread::Builder::new()
        .name("raindrops-clipboard-events".to_owned())
        .spawn(move || {
            loop {
                let (lock, ready) = &*worker_pending;
                let mut changed = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                while !*changed {
                    changed = ready.wait(changed).unwrap_or_else(|poisoned| poisoned.into_inner());
                }
                *changed = false;
                drop(changed);
                // 单次捕获 panic 不能让监听线程退出
                if catch_unwind(AssertUnwindSafe(|| callback())).is_err() {
                    log::error!("剪贴板捕获线程 panic，已继续监听");
                }
            }
        });
    if let Err(e) = spawn_result {
        log::error!("剪贴板事件 worker 启动失败: {e}");
        return None;
    }
    Some(Arc::new(move || {
        let (lock, ready) = &*pending;
        *lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = true;
        ready.notify_one();
    }))
}

#[cfg(windows)]
mod windows_listener {
    use std::sync::Arc;
    use std::sync::mpsc;
    use std::time::Duration;

    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::DataExchange::{AddClipboardFormatListener, RemoveClipboardFormatListener};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWLP_USERDATA, GetMessageW,
        GetWindowLongPtrW, HWND_MESSAGE, MSG, RegisterClassW, SetWindowLongPtrW, WM_CLIPBOARDUPDATE, WNDCLASSW,
    };
    use windows::core::PCWSTR;

    use super::spawn_worker;

    /**
     * 创建消息窗口并注册剪贴板格式监听。
     *
     * # 参数
     * - `callback`: 收到 WM_CLIPBOARDUPDATE 后要唤醒的捕获回调
     *
     * # 返回
     * 消息窗口注册成功返回 true；初始化失败返回 false。
     */
    pub fn spawn(callback: Arc<dyn Fn() + Send + Sync>) -> bool {
        let Some(notify) = spawn_worker(callback) else {
            return false;
        };
        let (ready_tx, ready_rx) = mpsc::channel::<bool>();
        let spawn_result = std::thread::Builder::new()
            .name("raindrops-clipboard-win".to_owned())
            .spawn(move || unsafe {
                let instance = match GetModuleHandleW(None) {
                    Ok(instance) => instance,
                    Err(e) => {
                        log::warn!("获取剪贴板监听窗口模块句柄失败: {e}");
                        let _ = ready_tx.send(false);
                        return;
                    }
                };
                let class_name: Vec<u16> = "RaindropsClipboardListener"
                    .encode_utf16()
                    .chain(std::iter::once(0))
                    .collect();
                let wnd_class = WNDCLASSW {
                    lpfnWndProc: Some(wnd_proc),
                    hInstance: instance.into(),
                    lpszClassName: PCWSTR(class_name.as_ptr()),
                    ..Default::default()
                };
                // 类名只注册一次；重复注册的返回值可忽略
                let _ = RegisterClassW(&wnd_class);
                let hwnd = match CreateWindowExW(
                    Default::default(),
                    PCWSTR(class_name.as_ptr()),
                    PCWSTR::null(),
                    Default::default(),
                    0,
                    0,
                    0,
                    0,
                    Some(HWND_MESSAGE),
                    None,
                    Some(HINSTANCE(instance.0)),
                    None,
                ) {
                    Ok(hwnd) => hwnd,
                    Err(e) => {
                        log::warn!("创建剪贴板监听窗口失败: {e}");
                        let _ = ready_tx.send(false);
                        return;
                    }
                };
                let callback_ptr = Box::into_raw(Box::new(notify));
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, callback_ptr as isize);
                if let Err(e) = AddClipboardFormatListener(hwnd) {
                    log::warn!("注册剪贴板格式监听失败: {e}");
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    drop(Box::from_raw(callback_ptr));
                    let _ = DestroyWindow(hwnd);
                    let _ = ready_tx.send(false);
                    return;
                }
                log::debug!("Windows 剪贴板事件监听已启动");
                let _ = ready_tx.send(true);
                let mut msg = MSG::default();
                loop {
                    let result = GetMessageW(&mut msg, None, 0, 0);
                    if result.0 <= 0 {
                        break;
                    }
                    DispatchMessageW(&msg);
                }
                let _ = RemoveClipboardFormatListener(hwnd);
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(callback_ptr));
                let _ = DestroyWindow(hwnd);
            });
        if let Err(e) = spawn_result {
            log::error!("剪贴板监听线程启动失败: {e}");
            return false;
        }
        ready_rx.recv_timeout(Duration::from_secs(2)).unwrap_or(false)
    }

    /**
     * 消息窗口过程：只处理 WM_CLIPBOARDUPDATE 并唤醒 worker。
     */
    unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        unsafe {
            if msg == WM_CLIPBOARDUPDATE {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Arc<dyn Fn() + Send + Sync>;
                if let Some(notify) = ptr.as_ref() {
                    notify();
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
    }
}
