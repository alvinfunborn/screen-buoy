//! Caps Lock's flagsChanged reports the latched state, not physical key edges.
//! Use the per-keyboard UserKeyMapping API (Apple TN2450) before the lock or
//! input-source switch can happen. Only claim F20 after verifying the mapping.
use core_foundation::{
    array::{CFArray, CFArrayRef},
    base::{CFType, CFTypeRef, TCFType},
    dictionary::CFDictionary,
    number::CFNumber,
    string::{CFString, CFStringRef},
};
use std::{
    collections::HashMap,
    io::{self, Read, Write},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Mutex,
    },
    thread::{self, JoinHandle},
    time::Duration,
};

pub(super) const F20: u16 = 0x5a;
const CAPS_USAGE: i64 = 0x700000039;
const F20_USAGE: i64 = 0x70000006f;
const USER_MAP: &str = "UserKeyMapping";
const SRC: &str = "HIDKeyboardModifierMappingSrc";
const DST: &str = "HIDKeyboardModifierMappingDst";

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOHIDEventSystemClientCreateSimpleClient(allocator: CFTypeRef) -> CFTypeRef;
    fn IOHIDEventSystemClientCopyServices(client: CFTypeRef) -> CFArrayRef;
    fn IOHIDServiceClientConformsTo(service: CFTypeRef, page: u32, usage: u32) -> u32;
    fn IOHIDServiceClientGetRegistryID(service: CFTypeRef) -> CFTypeRef;
    fn IOHIDServiceClientCopyProperty(service: CFTypeRef, key: CFStringRef) -> CFTypeRef;
    fn IOHIDServiceClientSetProperty(service: CFTypeRef, key: CFStringRef, value: CFTypeRef) -> u8;
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventSourceFlagsState(state: i32) -> u64;
}

struct Keyboard {
    service: CFType,
    // The service calls back into its creating client on every property access.
    _client: CFType,
}

fn keyboards() -> Option<HashMap<i64, Keyboard>> {
    let mut result = HashMap::new();
    unsafe {
        let client = IOHIDEventSystemClientCreateSimpleClient(std::ptr::null());
        if client.is_null() {
            return None;
        }
        let client = CFType::wrap_under_create_rule(client);
        let services = IOHIDEventSystemClientCopyServices(client.as_CFTypeRef());
        if services.is_null() {
            return None;
        }
        let services = CFArray::<CFType>::wrap_under_create_rule(services);
        for service in &services {
            let raw = service.as_CFTypeRef();
            if IOHIDServiceClientConformsTo(raw, 1, 6) == 0 {
                continue;
            }
            let id = IOHIDServiceClientGetRegistryID(raw);
            if id.is_null() {
                return None;
            }
            let id = CFType::wrap_under_get_rule(id)
                .downcast::<CFNumber>()?
                .to_i64()?;
            result.insert(
                id,
                Keyboard {
                    service: service.clone(),
                    _client: client.clone(),
                },
            );
        }
    }
    Some(result)
}

fn mapping() -> CFDictionary {
    CFDictionary::from_CFType_pairs(&[
        (CFString::new(SRC), CFNumber::from(CAPS_USAGE)),
        (CFString::new(DST), CFNumber::from(F20_USAGE)),
    ])
    .into_untyped()
}

fn conflicts(row: &CFDictionary) -> bool {
    // Leave unknown formats and mappings touching either key to their owner.
    [SRC, DST].iter().any(|key| {
        let value = row
            .find(CFString::new(key).as_CFTypeRef())
            .and_then(|value| unsafe { CFType::wrap_under_get_rule(*value) }.downcast::<CFNumber>())
            .and_then(|number| number.to_i64());
        matches!(value, None | Some(CAPS_USAGE | F20_USAGE))
    })
}

impl Keyboard {
    fn read(&self, key: &str) -> Option<Vec<CFDictionary>> {
        let raw = unsafe {
            IOHIDServiceClientCopyProperty(
                self.service.as_CFTypeRef(),
                CFString::new(key).as_concrete_TypeRef(),
            )
        };
        if raw.is_null() {
            return Some(vec![]);
        }
        let rows = unsafe { CFType::wrap_under_create_rule(raw) }.downcast::<CFArray>()?;
        rows.iter()
            .map(|row| unsafe { CFType::wrap_under_get_rule(*row) }.downcast())
            .collect()
    }

    fn write(&self, rows: &[CFDictionary]) -> bool {
        let key = CFString::new(USER_MAP);
        let array = CFArray::from_CFTypes(rows);
        unsafe {
            IOHIDServiceClientSetProperty(
                self.service.as_CFTypeRef(),
                key.as_concrete_TypeRef(),
                array.as_CFTypeRef(),
            ) != 0
        }
    }

    fn remove(&self, entry: &CFDictionary) -> bool {
        let Some(mut rows) = self.read(USER_MAP) else {
            return false;
        };
        let Some(index) = rows.iter().position(|row| row == entry) else {
            return true;
        };
        rows.remove(index);
        self.write(&rows)
            && self
                .read(USER_MAP)
                .is_some_and(|rows| !rows.contains(entry))
    }
}

#[derive(Default)]
struct Mappings {
    owned: HashMap<i64, Keyboard>,
}

impl Mappings {
    fn refresh(&mut self) -> bool {
        // If already locked, let the user turn it off before reserving the key.
        if unsafe { CGEventSourceFlagsState(0) } & 0x10000 != 0 {
            return false;
        }
        let Some(keyboards) = keyboards() else {
            return false;
        };
        self.owned.retain(|id, _| keyboards.contains_key(id));
        let entry = mapping();
        let mut pending = Vec::new();
        for (id, keyboard) in keyboards {
            let Some(rows) = keyboard.read(USER_MAP) else {
                return false;
            };
            let Some(modifiers) = keyboard.read("HIDKeyboardModifierMappingPairs") else {
                return false;
            };
            let installed = self.owned.contains_key(&id) && rows.contains(&entry);
            if modifiers.iter().any(conflicts)
                || rows
                    .iter()
                    .any(|row| !(installed && row == &entry) && conflicts(row))
            {
                return false;
            }
            if installed {
                continue;
            }
            pending.push((id, keyboard, rows));
        }
        // Check every keyboard for conflicts before making any changes.
        for (id, keyboard, mut rows) in pending {
            if keyboard.read(USER_MAP).as_ref() != Some(&rows) {
                return false;
            }
            rows.push(entry.clone());
            if !keyboard.write(&rows) {
                return false;
            }
            self.owned.insert(id, keyboard);
            if !self.owned[&id]
                .read(USER_MAP)
                .is_some_and(|rows| rows.contains(&entry))
            {
                return false;
            }
        }
        !self.owned.is_empty()
    }

    fn restore(&mut self) {
        let entry = mapping();
        self.owned.retain(|_, keyboard| !keyboard.remove(&entry));
    }
}

impl Drop for Mappings {
    fn drop(&mut self) {
        self.restore();
    }
}

// UserKeyMapping outlives the process that installed it. A copy of this binary
// owns the mappings until the tap owner closes its pipe, including after a crash.
// No window, shortcut, login item or config is initialized in the helper.
const HELPER: &str = "--caps-lock-helper";

pub fn run_caps_lock_helper() -> bool {
    if std::env::args_os().nth(1).as_deref() != Some(HELPER.as_ref()) {
        return false;
    }
    let mut mappings = Mappings::default();
    let mut request = [0];
    while io::stdin().read_exact(&mut request).is_ok() {
        let active = request == [1] && mappings.refresh();
        if !active {
            mappings.restore();
        }
        let mut response = io::stdout().lock();
        if response
            .write_all(&[active as u8])
            .and_then(|_| response.flush())
            .is_err()
        {
            break;
        }
    }
    true
}

static ACTIVE: AtomicBool = AtomicBool::new(false);
static WORKER: Mutex<Option<(mpsc::Sender<()>, JoinHandle<()>)>> = Mutex::new(None);

pub(super) fn active() -> bool {
    ACTIVE.load(Ordering::Acquire)
}

pub(super) fn start() {
    let mut worker = WORKER.lock().unwrap();
    if worker.is_some() || !super::hook_macos::is_ready() {
        return;
    }
    let (stop, requests) = mpsc::channel();
    let handle = thread::spawn(move || {
        if let Err(err) = supervise(requests) {
            log::warn!("[mac tap] Caps Lock remapping unavailable: {err}");
        }
        ACTIVE.store(false, Ordering::Release);
    });
    *worker = Some((stop, handle));
}

fn supervise(stop: mpsc::Receiver<()>) -> io::Result<()> {
    let mut child = Command::new(std::env::current_exe()?)
        .arg(HELPER)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut result = [0];
    // Recheck on wake and keyboard changes without blocking the event tap.
    loop {
        let ready = super::hook_macos::is_ready();
        if child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(&[ready as u8])
            .is_err()
            || child
                .stdout
                .as_mut()
                .unwrap()
                .read_exact(&mut result)
                .is_err()
        {
            break;
        }
        ACTIVE.store(result == [1], Ordering::Release);
        if !matches!(
            stop.recv_timeout(Duration::from_secs(3)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ) {
            break;
        }
    }
    child.wait()?; // closes stdin and waits for restoration before relaunch
    Ok(())
}

pub(super) fn stop() {
    if let Some((stop, handle)) = WORKER.lock().unwrap().take() {
        drop(stop);
        let _ = handle.join();
    }
}
