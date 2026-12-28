use crate::config;
use crate::hint::filter_hints;
use crate::input::{executor, mouse};
use log::{debug, info};
use once_cell::sync::Lazy;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

// 键盘状态
#[derive(Debug, Default)]
pub struct KeyboardState {
    pub handoff_keys: PendingReleases,
    // Unlike BH handoff keys these stay swallowed after the overlay closes.
    exit_keys: PendingReleases,
    pub cursor_hold_key: Option<String>,
    pub pressed_hint_keys: Option<String>,
    pub final_hint_key: Option<String>,
    pub hint_starts_with_extra: bool,
    pub hint_length: usize,
    pub final_hint_key_hold: bool,
    pub final_hint_key_hold_start: u64,
    pub exit_pending: bool,
    pub in_ctrl_session: bool,
    pub is_dragging: bool,
    pub hold_keys: HashMap<String, bool>,
    pub double_click_key_hold: bool,
}

impl KeyboardState {
    pub fn new() -> Self {
        Self {
            handoff_keys: PendingReleases::default(),
            exit_keys: PendingReleases::default(),
            cursor_hold_key: None,
            pressed_hint_keys: Some("".to_string()),
            final_hint_key: Some("".to_string()),
            hint_starts_with_extra: false,
            hint_length: 0,
            final_hint_key_hold: false,
            final_hint_key_hold_start: 0,
            exit_pending: false,
            in_ctrl_session: false,
            is_dragging: false,
            hold_keys: HashMap::<String, bool>::new(),
            double_click_key_hold: false,
        }
    }

    pub fn can_quick_click(&self, now: u64) -> bool {
        !self.exit_pending && now.saturating_sub(self.final_hint_key_hold_start) < 300
    }
}

/// Ignore repeats and releases belonging to a previous gesture or cancellation.
/// A fresh down rearms a key whose release BH already consumed (or which was
/// released during cold startup). Never turn that old release into a click.
#[derive(Debug, Default)]
pub struct PendingReleases(HashSet<u32>);

impl PendingReleases {
    pub fn contains(&self, code: u32) -> bool { self.0.contains(&code) }

    pub fn consume(&mut self, code: u32, down: bool, repeat: bool) -> bool {
        if !self.0.contains(&code) { return false; }
        if !down || !repeat { self.0.remove(&code); }
        !down || repeat
    }
}

pub fn begin_handoff_input(keys: &[u32]) {
    #[cfg(target_os = "macos")]
    mouse::cancel_pending_clicks();
    let mut state = KEYBOARD_STATE.lock().unwrap();
    state.handoff_keys = PendingReleases(keys.iter().copied().collect());
    state.hold_keys.clear();
    state.in_ctrl_session = true;
}

pub fn consume_handoff_key(code: u32, down: bool, repeat: bool) -> bool {
    let mut state = KEYBOARD_STATE.lock().unwrap();
    state.in_ctrl_session && state.handoff_keys.consume(code, down, repeat)
}

pub fn consume_exit_key(code: u32, down: bool, repeat: bool) -> bool {
    KEYBOARD_STATE.lock().unwrap().exit_keys.consume(code, down, repeat)
}

#[cfg(target_os = "macos")]
pub(crate) fn dismiss_hints(app: &tauri::AppHandle) {
    let mut state = KEYBOARD_STATE.lock().unwrap();
    if state.in_ctrl_session && !state.exit_pending {
        if let Some(config) = config::get_config() {
            executor::Executor::new(app, &config, &mut state).execute(Some(config::keybinding::EXIT_CMD));
        }
    }
}

// 全局键盘状态
pub static KEYBOARD_STATE: Lazy<Mutex<KeyboardState>> =
    Lazy::new(|| Mutex::new(KeyboardState::new()));

pub fn switch_keyboard_ctrl(visible: bool) {
    #[cfg(target_os = "macos")]
    if visible { mouse::cancel_pending_clicks(); }
    if let Ok(mut state) = KEYBOARD_STATE.lock() {
        let old_visible = state.in_ctrl_session;
        state.in_ctrl_session = visible;

        // 如果状态发生变化
        if old_visible != visible {
            if !visible {
                // 重置状态
                debug!("[switch_keyboard_ctrl] reset state");
                state.pressed_hint_keys = Some("".to_string());
                state.final_hint_key = Some("".to_string());
                state.final_hint_key_hold = false;
                state.final_hint_key_hold_start = 0;
                state.exit_pending = false;
                state.cursor_hold_key = None;
                state.handoff_keys = PendingReleases::default();
                state.is_dragging = false;
            }
        }
    }
}

// Enter the same current-pointer hold used by the configured hold key (Space
// by default). Its release follows the configured cursor-hold key's bindings.
#[cfg(target_os = "macos")]
pub(crate) fn hold_at_cursor(app: &tauri::AppHandle, key: String) -> bool {
    let mut state = KEYBOARD_STATE.lock().unwrap();
    if !state.in_ctrl_session || state.final_hint_key_hold || state.exit_pending
        || !state.pressed_hint_keys.as_deref().unwrap_or("").is_empty() { return false; }
    let Some(config) = config::get_config() else { return false; };
    state.cursor_hold_key = Some(key);
    executor::Executor::new(app, &config, &mut state).execute(Some(config::keybinding::HOLD_AT_HINT_CMD))
}

// 检查字符是否在指定的字符集中
fn char_in_charset(c: char, charset: &[char]) -> bool {
    charset.contains(&c)
}

fn key_in_keys(key: &str, keys: &Vec<String>) -> bool {
    keys.contains(&key.to_string())
}

fn filter_hints_by_state(state: &mut KeyboardState, app_handle: &tauri::AppHandle) {
    let prefix = state.pressed_hint_keys.clone().unwrap();
    debug!("[filter_hints_by_state] prefix: {}", prefix);
    filter_hints(app_handle, prefix);
}

fn hide_hints_when_session_end(state: &mut KeyboardState, app_handle: &tauri::AppHandle) {
    let app_handle_clone = app_handle.clone();
    let is_dragging = state.is_dragging;
    let activation = crate::hint::current_activation();
    debug!("[hide_hints_when_session_end] is_dragging: {}", is_dragging);
    tauri::async_runtime::spawn(async move {
        if is_dragging {
            mouse::mouse_drag_end().await;
        }
        crate::hint::hide_hints_for_session(app_handle_clone, activation).await;
    });
}

// 处理键盘事件
pub fn handle_keyboard_event(
    app_handle: &tauri::AppHandle, key: &str, is_down: bool, code: u32, repeat: bool,
) -> bool {
    let mut state = KEYBOARD_STATE.lock().unwrap();

    // 如果hints不可见，不处理任何按键
    if !state.in_ctrl_session {
        return false;
    }
    // A release during asynchronous hover or cancellation must never click.
    if state.exit_pending {
        return true;
    }
    info!(
        "[handle_keyboard_event] key: {}:{}, is_holding_at_hint:{}",
        key,
        if is_down { "down" } else { "up" },
        state.final_hint_key_hold
    );

    let configs = config::get_config().unwrap();
    let keybindings = &configs.keybinding;
    let modifier_keys = config::keybinding::MODIFIERS.clone();

    let cursor_release = if state.cursor_hold_key.as_deref() == Some(key) {
        if is_down { return true; } // Repeats keep holding, never type a hint.
        state.cursor_hold_key = None;
        if configs.keybinding.global.hold_at_hint.is_empty() {
            executor::Executor::new(app_handle, &configs, &mut state)
                .execute(Some(config::keybinding::HOLD_AT_HINT_CMD));
            return true;
        }
        Some(configs.keybinding.global.hold_at_hint.iter()
            .find(|bound| bound.as_str() != config::keyboard::HINT_KEY)
            .map(String::as_str).unwrap_or(config::keyboard::HINT_KEY))
    } else { None };
    let key = cursor_release.unwrap_or(key);

    // 记录状态
    if modifier_keys.contains(&key.to_string()) {
        state.hold_keys.insert(key.to_string(), is_down);
    } else {
        if !state.final_hint_key_hold {
            if keybindings.global.is_translate_key(key) {
                state.hold_keys.insert(key.to_string(), is_down);
            }
        } else if state.final_hint_key_hold {
            if keybindings.at_hint.is_translate_key(key) {
                state.hold_keys.insert(key.to_string(), is_down);
            } else if keybindings.at_hint.is_scroll_key(key) {
                state.hold_keys.insert(key.to_string(), is_down);
            } else if keybindings.at_hint.is_drag_key(key) {
                state.hold_keys.insert(key.to_string(), is_down);
            }
        }
    }

    // 处理按键按下
    if is_down {
        let propagation_modifier: &Vec<String> = &configs.keyboard.propagation_modifier;
        for modifier_key in propagation_modifier {
            if let Some(pressed) = state.hold_keys.get(modifier_key) {
                if *pressed {
                    // 如果传播修饰键是按住的状态，则不处理
                    debug!("[handle_keyboard_event] propagation_modifier: {} is_down: {}", modifier_key, is_down);
                    return false;
                }
            }
        }

        let hint_config = &configs.hint;
        let charset_count = hint_config.charsets.len();
        if !state.final_hint_key_hold {
            // 非holding状态, 处理全局热键
            let mut current_key = key;
            let mut handled = false;
            if key.len() == 1 {
                let key_char = key.chars().next().unwrap();
                // 可能是字符, 读取为hint charsets
                if state.pressed_hint_keys.clone().unwrap().is_empty() {
                    // 读取首位hint char
                    let start_by_extra = hint_config.charset_extra.contains(&key_char);
                    let mut start_by_charset = false;
                    if start_by_extra {
                        state.hint_starts_with_extra = true;
                        state.hint_length = 1 + charset_count as usize;
                    } else {
                        start_by_charset =
                            hint_config.charsets.first().is_some_and(|set| char_in_charset(key_char, set));
                        if start_by_charset {
                            state.hint_starts_with_extra = false;
                            state.hint_length = charset_count as usize;
                        }
                    }
                    if start_by_extra || start_by_charset {
                        // 读取到首字母
                        debug!("[handle_keyboard_event] read first hint char: {}, start_by_extra: {}, start_by_charset: {}, hint_length: {}",
                            key_char, start_by_extra, start_by_charset, state.hint_length);
                        state.pressed_hint_keys = Some(key.to_string());
                        if state.hint_length == 1 {
                            // hint一共只有一位
                            debug!("[handle_keyboard_event] hint_length == 1");
                            state.final_hint_key = Some(key.to_string());
                            current_key = config::keyboard::HINT_KEY;
                        }
                        filter_hints_by_state(&mut state, app_handle);
                        handled = true;
                    }
                } else {
                    // 读取中间位hint char
                    let pressed_keys = state.pressed_hint_keys.clone().unwrap();
                    let current_length = pressed_keys.len();
                    let charset_index = if state.hint_starts_with_extra {
                        current_length - 1
                    } else {
                        current_length
                    };
                    if hint_config.charsets.get(charset_index).is_some_and(|set| char_in_charset(key_char, set)) {
                        // 读取到中间字母
                        let mut new_prefix = pressed_keys.clone();
                        new_prefix.push_str(key);
                        state.pressed_hint_keys = Some(new_prefix.clone());
                        if new_prefix.len() == state.hint_length {
                            // 达到完整长度
                            debug!("[handle_keyboard_event] reach hint_length: {} with prefix:{}, key:{}", state.hint_length, new_prefix, key);
                            state.final_hint_key = Some(key.to_string());
                            current_key = config::keyboard::HINT_KEY;
                        }
                        filter_hints_by_state(&mut state, app_handle);
                        handled = true;
                    }
                }
            }
            let cmd_key = config::keybinding::GLOBAL_KEY_DOWN_KEYBINDINGS.clone();
            for (cmd, keys) in cmd_key {
                if key_in_keys(current_key, &keys) {
                    info!(
                        "[handle_keyboard_event] global_key_down cmd:{} triggered by key: {}",
                        cmd, key
                    );
                    let mut executor = executor::Executor::new(app_handle, &configs, &mut state);
                    executor.execute(Some(cmd));
                    handled = true;
                    if state.exit_pending {
                        state.exit_keys.0.insert(code);
                        return true;
                    }
                }
            }
            if handled || config::keybinding::GLOBAL_KEY_UP_KEYBINDINGS
                .values().any(|keys| key_in_keys(current_key, keys)) {
                return true;
            }
        }

        if state.final_hint_key_hold {
            // holding状态, 处理按住final_key后的操作
            let cmd_key = config::keybinding::AT_HINT_KEYBINDINGS.clone();
            let mut current_key = key;
            if let Some(last_key) = state.final_hint_key.as_ref() {
                // 先处理动态热键, 动态热键会覆盖配置的静态热键
                if current_key == last_key {
                    // 是当前holding的末尾hint键, 不传递
                    if state.hold_keys.contains_key(key) {
                        state.hold_keys.remove(key);
                    }
                    return true;
                } else if config::keyboard::is_right_key_of(key, last_key) {
                    current_key = config::keyboard::HINT_RIGHT_KEY;
                    debug!("[handle_keyboard_event] current_key: {} is_right_key_of: {}", current_key, last_key);
                    if state.hold_keys.contains_key(key) {
                        state.hold_keys.remove(key);
                    }
                } else if config::keyboard::is_left_key_of(key, last_key) {
                    current_key = config::keyboard::HINT_LEFT_KEY;
                    debug!("[handle_keyboard_event] current_key: {} is_left_key_of: {}", current_key, last_key);
                    if state.hold_keys.contains_key(key) {
                        state.hold_keys.remove(key);
                    }
                }
            }
            let mut matched = false;
            for (cmd, keys) in cmd_key {
                if key_in_keys(current_key, &keys) {
                    matched = true;
                    info!(
                        "[handle_keyboard_event] at_hint cmd:{} triggered by key: {}",
                        cmd, current_key
                    );
                    let mut executor = executor::Executor::new(app_handle, &configs, &mut state);
                    if executor.execute_at_hint(Some(cmd)) {
                        if state.exit_pending {
                            state.exit_keys.0.insert(code);
                        }
                        return true;
                    }
                }
            }
            if matched { return true; }
        }

        // Only fresh, unused presses cancel. A bound action can be a no-op,
        // e.g. opposite directions held together, and still owns its key.
        if !repeat && !modifier_keys.contains(key) && !config::keyboard::MODIFIER_NAMES.contains(&key) {
            state.exit_keys.0.insert(code);
            executor::Executor::new(app_handle, &configs, &mut state)
                .execute(Some(config::keybinding::EXIT_CMD));
        }
    } else {
        // 处理按键释放
        let mut current_key = key;
        let mut end_session = false;
        if let Some(final_key) = state.final_hint_key.as_ref() {
            if key == final_key {
                current_key = config::keyboard::HINT_KEY;
            }
        }

        let cmd_key = config::keybinding::GLOBAL_KEY_UP_KEYBINDINGS.clone();
        // HintKey can bind both hold_at_hint and left_click_exit. On macOS,
        // schedule the short click before hold release can end its session.
        // Long releases still follow the existing hold/drag cleanup below.
        #[cfg(target_os = "macos")]
        if dispatch_macos_quick_release(&current_key, &cmd_key, || {
            executor::Executor::new(app_handle, &configs, &mut state).try_quick_click(true)
        }) {
            return true;
        }
        for (cmd, keys) in cmd_key {
            if key_in_keys(current_key, &keys) {
                info!(
                    "[handle_keyboard_event] global_key_up cmd:{} triggered by key: {}",
                    cmd, current_key
                );
                let mut executor = executor::Executor::new(app_handle, &configs, &mut state);
                end_session = executor.execute(Some(cmd));
            }
        }

        if end_session {
            hide_hints_when_session_end(&mut state, app_handle);
            return true;
        }

        if modifier_keys.contains(&key.to_string()) {
            return false;
        }
        for modifier_key in &configs.keyboard.propagation_modifier {
            if state.hold_keys.get(modifier_key).copied().unwrap_or(false) {
                return false;
            }
        }
    }

    true
}

// The callback returns true only after reserving and scheduling the click.
// It owns the duration check, so a release near 300 ms is decided only once.
#[cfg(target_os = "macos")]
fn dispatch_macos_quick_release(
    key: &str,
    bindings: &indexmap::IndexMap<&str, Vec<String>>,
    schedule: impl FnOnce() -> bool,
) -> bool {
    bindings.get(config::keybinding::LEFT_CLICK_EXIT_CMD)
        .map(|keys| keys.iter().any(|bound| bound == key))
        .unwrap_or(false) && schedule()
}

#[cfg(all(test, target_os = "macos"))]
mod macos_release_tests {
    use super::*;

    #[test]
    fn shared_hint_release_schedules_click_before_hold_cleanup() {
        let bindings = indexmap::indexmap! {
            config::keybinding::HOLD_AT_HINT_CMD => vec!["HintKey".into()],
            config::keybinding::LEFT_CLICK_EXIT_CMD => vec!["HintKey".into()],
        };
        let mut scheduled = 0;
        let mut hold_cleanup = 0;
        if !dispatch_macos_quick_release("HintKey", &bindings, || {
            scheduled += 1;
            true
        }) {
            hold_cleanup += 1;
        }
        assert_eq!((scheduled, hold_cleanup), (1, 0));
        // A long release must retain the normal hold/drag cleanup.
        assert!(!dispatch_macos_quick_release("HintKey", &bindings, || false));
        // Releasing another key must not schedule any click.
        assert!(!dispatch_macos_quick_release("Other", &bindings, || panic!("unexpected click")));
    }
}

#[cfg(test)]
mod hover_tests {
    use super::*;

    #[test]
    fn hover_prevents_click_even_when_hint_key_is_released_before_300ms() {
        let mut state = KeyboardState::new();
        state.final_hint_key_hold_start = 1000;
        assert!(state.can_quick_click(1299));
        assert!(!state.can_quick_click(1300));
        state.exit_pending = true;
        for released_at in [1000, 1001, 1299, 1300, 2000] {
            assert!(!state.can_quick_click(released_at));
        }
    }
}

#[cfg(test)]
mod handoff_tests {
    use super::*;

    #[test]
    fn old_gesture_repeats_and_releases_never_enter_the_new_session() {
        let mut keys = PendingReleases([1, 2, 55].into());
        for _ in 0..4 {
            assert!(keys.consume(1, true, true));
            assert!(keys.consume(2, true, true));
        }
        // New input can start while the old gesture is still held.
        assert!(!keys.consume(14, true, false));
        assert!(keys.contains(55));
        for code in [55, 2, 1] {
            assert!(keys.consume(code, false, false));
            assert!(!keys.contains(code));
            assert!(!keys.consume(code, true, false));
        }
    }

    #[test]
    fn key_released_before_cold_start_or_swallowed_by_bh_is_reusable() {
        let mut keys = PendingReleases([1, 2, 55].into());
        for code in [1, 2, 55] {
            assert!(!keys.consume(code, true, false));
            assert!(!keys.consume(code, true, true));
            assert!(!keys.consume(code, false, false));
        }
    }
}
