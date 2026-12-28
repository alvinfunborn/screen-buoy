use std::sync::Mutex;

use log::{debug, error, info};
use once_cell::sync::Lazy;
use windows::Win32::{
    Foundation::{LPARAM, LRESULT, WPARAM},
    UI::{
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, GetKeyboardState, ToUnicode, VK_OEM_1, VK_OEM_2, VK_OEM_3, VK_OEM_4, VK_OEM_5, VK_OEM_6, VK_OEM_7, VK_OEM_COMMA, VK_OEM_MINUS, VK_OEM_PERIOD, VK_OEM_PLUS
        },
        WindowsAndMessaging::{
            CallNextHookEx, SetWindowsHookExW, UnhookWindowsHookEx, HHOOK, KBDLLHOOKSTRUCT, MSLLHOOKSTRUCT,
            WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_SYSKEYDOWN, WM_LBUTTONUP, WM_RBUTTONUP, WM_MBUTTONUP,
        },
    },
};

use crate::config;

use crate::input::keyboard::handle_keyboard_event;

// 包装 HHOOK
struct HookHandle(HHOOK);
unsafe impl Send for HookHandle {}

// 设置全局键盘钩子
pub unsafe extern "system" fn keyboard_hook_proc(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code < 0 {
        return CallNextHookEx(None, code, wparam, lparam);
    }

    let key_info = *(lparam.0 as *const KBDLLHOOKSTRUCT);
    let is_down = matches!(wparam.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
    let vk_code = key_info.vkCode as u16;

    // The low-level hook runs before Windows updates the asynchronous state:
    // an already-down origin key is repeating, a newly-down key is reusable.
    let repeat = is_down && GetAsyncKeyState(vk_code as i32) < 0;
    // Windows may not update GetAsyncKeyState for suppressed downs. Drain a
    // cancellation key through its low-level up, including any repeats.
    if crate::input::keyboard::consume_exit_key(vk_code.into(), is_down, is_down) {
        return LRESULT(1);
    }
    if crate::input::keyboard::consume_handoff_key(vk_code as u32, is_down, repeat) {
        // Let BH drain its own key state when this hook precedes BH's hook.
        return if is_down { LRESULT(1) } else { CallNextHookEx(None, code, wparam, lparam) };
    }

    let key: String;
    if let Some(key_config) = config::keyboard::VIRTUAL_KEY_MAP.lock().unwrap().get(&vk_code) {
        debug!("[keyboard_hook_proc] read keyboard config key: {}, vk_code: {}", key_config, vk_code);
        key = key_config.to_string();
    } else {
        // 转换虚拟键码到字符串
        key = match vk_code {
            // 数字键 (0-9)
            0x30..=0x39 => {
                let mut key_state = [0u8; 256];
                let _ = GetKeyboardState(&mut key_state);
                let mut result = [0u16; 2];
                let chars = ToUnicode(
                    vk_code as u32,
                    key_info.scanCode as u32,
                    Some(&key_state),
                    &mut result,
                    0,
                );
                if chars > 0 {
                    if let Some(c) = char::from_u32(result[0] as u32) {
                        c.to_string()
                    } else {
                        return CallNextHookEx(None, code, wparam, lparam);
                    }
                } else {
                    return CallNextHookEx(None, code, wparam, lparam);
                }
            }
            // 字母键 (A-Z)
            0x41..=0x5A => {
                let mut key_state = [0u8; 256];
                let _ = GetKeyboardState(&mut key_state);
                let mut result = [0u16; 2];
                let chars = ToUnicode(
                    vk_code as u32,
                    key_info.scanCode as u32,
                    Some(&key_state),
                    &mut result,
                    0,
                );
                if chars > 0 {
                    if let Some(c) = char::from_u32(result[0] as u32) {
                        c.to_string().to_uppercase()
                    } else {
                        return CallNextHookEx(None, code, wparam, lparam);
                    }
                } else {
                    return CallNextHookEx(None, code, wparam, lparam);
                }
            }
            x if x == VK_OEM_PLUS.0 => "=".to_string(),
            x if x == VK_OEM_MINUS.0 => "-".to_string(),
            x if x == VK_OEM_COMMA.0 => ",".to_string(),
            x if x == VK_OEM_PERIOD.0 => ".".to_string(),
            x if x == VK_OEM_1.0 => ";".to_string(),
            x if x == VK_OEM_2.0 => "/".to_string(),
            x if x == VK_OEM_3.0 => "`".to_string(),
            x if x == VK_OEM_4.0 => "[".to_string(),
            x if x == VK_OEM_5.0 => "\\".to_string(),
            x if x == VK_OEM_6.0 => "]".to_string(),
            x if x == VK_OEM_7.0 => "'".to_string(),
            0x10..=0x12 | 0x5B..=0x5C | 0xA0..=0xA5 => return CallNextHookEx(None, code, wparam, lparam),
            _ => format!("KeyCode{vk_code}"),
        };
    }
    if let Ok(app_handle_lock) = APP_HANDLE.lock() {
        if let Some(app_handle) = app_handle_lock.as_ref() {
            if handle_keyboard_event(app_handle, &key, is_down, vk_code.into(), repeat) {
                return LRESULT(1);
            }
        } else {
            error!("[keyboard_hook_proc] APP_HANDLE is None");
        }
    } else {
        error!("[keyboard_hook_proc] failed to get APP_HANDLE lock");
    }

    CallNextHookEx(None, code, wparam, lparam)
}

unsafe extern "system" fn mouse_hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && matches!(wparam.0 as u32, WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP) {
        let point = (*(lparam.0 as *const MSLLHOOKSTRUCT)).pt;
        crate::element::request_refresh_at(point.x, point.y);
    }
    CallNextHookEx(None, code, wparam, lparam)
}

static MOUSE_HOOK_ID: Lazy<Mutex<Option<HookHandle>>> = Lazy::new(|| Mutex::new(None));

// 全局钩子ID
static HOOK_ID: Lazy<Mutex<Option<HookHandle>>> = Lazy::new(|| Mutex::new(None));
static APP_HANDLE: Lazy<Mutex<Option<tauri::AppHandle>>> = Lazy::new(|| Mutex::new(None));

pub fn init(app_handle: tauri::AppHandle) {
    *APP_HANDLE.lock().unwrap() = Some(app_handle);

    unsafe {
        match SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook_proc), None, 0) {
            Ok(hook) => *MOUSE_HOOK_ID.lock().unwrap() = Some(HookHandle(hook)),
            Err(error) => error!("[init] mouse observation failed: {error}"),
        }
        if let Ok(hook) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook_proc), None, 0) {
            *HOOK_ID.lock().unwrap() = Some(HookHandle(hook));
        } else {
            error!("[init] keyboard hook set failed");
        }
    }
}

pub fn cleanup() {
    if let Some(hook) = MOUSE_HOOK_ID.lock().unwrap().take() {
        unsafe { let _ = UnhookWindowsHookEx(hook.0); }
    }
    if let Ok(mut hook_id) = HOOK_ID.lock() {
        if let Some(hook) = hook_id.take() {
            unsafe {
                if let Ok(_) = UnhookWindowsHookEx(hook.0) {
                } else {
                    error!("[cleanup] keyboard hook cleanup failed");
                }
            }
        } else {
            error!("[cleanup] keyboard hook not found");
        }
    }
}
