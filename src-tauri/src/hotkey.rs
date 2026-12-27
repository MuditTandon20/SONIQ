//! Caps Lock as the push-to-talk key.
//!
//! Privacy: Windows shows a low-level keyboard hook every key press. This one looks at the
//! virtual key first and hands everything except Caps Lock straight on. No other key is ever
//! swallowed, recorded, logged or forwarded.
use std::{
    cell::{Cell, OnceCell},
    sync::mpsc::{self, Sender},
    thread::{self, JoinHandle},
};
use windows::Win32::{
    Foundation::*,
    System::Threading::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

/// A shorter press is an ordinary Caps Lock tap.
const HOLD_MS: u32 = 300;
/// Windows repeats a held key at least once a second. After a longer gap, the release went to
/// the lock screen or an administrator window, which hide keys from SONIQ.
const LOST_RELEASE_MS: u32 = 1500;
/// Marks our own injected Caps Lock ("SONQ") so that the hook lets it through.
const OWN_INPUT: usize = 0x534F_4E51;
const TOGGLE_CAPS_LOCK: u32 = WM_APP;
const DOWN: KEYBD_EVENT_FLAGS = KEYBD_EVENT_FLAGS(0);
const UP: KEYBD_EVENT_FLAGS = KEYEVENTF_KEYUP;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// Caps Lock went down. `Released` or `Tapped` follows, unless the listener is dropped first.
    Pressed,
    /// It came up after a hold.
    Released,
    /// It came up at once: a normal Caps Lock tap, which has toggled Caps Lock as usual.
    Tapped,
}

/// Removes the hook when dropped. A callback that is already running may still finish.
pub struct Listener {
    hook_thread: Option<JoinHandle<()>>,
    hook_thread_id: u32,
}

impl Drop for Listener {
    fn drop(&mut self) {
        let stopping =
            unsafe { PostThreadMessageW(self.hook_thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        // Do not wait for the callback thread: it may need a lock that our caller holds.
        if let (Ok(()), Some(thread)) = (stopping, self.hook_thread.take()) {
            let _ = thread.join();
        }
    }
}

/// Calls `on_event` on its own thread, so it may block without slowing the keyboard.
pub fn listen(on_event: impl Fn(Event) + Send + 'static) -> Result<Listener, String> {
    let (events, received) = mpsc::channel();
    let (started, start) = mpsc::channel();
    let spawn_error = |error| format!("Cannot start the Caps Lock listener: {error}");
    // Ends by itself when the hook thread drops its sender.
    thread::Builder::new()
        .name("hotkey-events".into())
        .spawn(move || received.iter().for_each(on_event))
        .map_err(spawn_error)?;
    let hook_thread = thread::Builder::new()
        .name("hotkey-hook".into())
        .spawn(move || run_hook(events, started))
        .map_err(spawn_error)?;
    let hook_thread_id = start
        .recv()
        .map_err(|_| "The Caps Lock listener stopped unexpectedly.".to_string())??;
    Ok(Listener {
        hook_thread: Some(hook_thread),
        hook_thread_id,
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Press {
    None,
    /// Swallowed, so Windows does not know that the key is down.
    Talking {
        since: u32,
        last: u32,
    },
    /// Left to Windows until the key comes up.
    Passing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Decision {
    swallow: bool,
    event: Option<Event>,
    toggle_caps_lock: bool,
}

const PASS: Decision = Decision {
    swallow: false,
    event: None,
    toggle_caps_lock: false,
};
const SWALLOW: Decision = Decision {
    swallow: true,
    ..PASS
};

impl Press {
    fn on_key(&mut self, key: &KBDLLHOOKSTRUCT, modifier_held: impl Fn() -> bool) -> Decision {
        if key.vkCode != u32::from(VK_CAPITAL.0) || key.dwExtraInfo == OWN_INPUT {
            return PASS;
        }
        let up = key.flags.contains(LLKHF_UP);
        match *self {
            Press::None if up => PASS,
            Press::None if modifier_held() => {
                *self = Press::Passing;
                PASS
            }
            Press::None => {
                *self = Press::Talking {
                    since: key.time,
                    last: key.time,
                };
                Decision {
                    event: Some(Event::Pressed),
                    ..SWALLOW
                }
            }
            Press::Passing => {
                if up {
                    *self = Press::None;
                }
                PASS
            }
            Press::Talking { last, .. } if !up && key.time.wrapping_sub(last) > LOST_RELEASE_MS => {
                *self = Press::None;
                self.on_key(key, modifier_held)
            }
            Press::Talking { since, .. } if !up => {
                *self = Press::Talking {
                    since,
                    last: key.time,
                };
                SWALLOW
            }
            Press::Talking { since, .. } => {
                *self = Press::None;
                // The millisecond clock wraps every 49.7 days.
                let tap = key.time.wrapping_sub(since) < HOLD_MS;
                Decision {
                    event: Some(if tap { Event::Tapped } else { Event::Released }),
                    toggle_caps_lock: tap,
                    ..SWALLOW
                }
            }
        }
    }
}

// Windows calls the hook on the thread that installed it, so its state needs no lock.
thread_local! {
    static PRESS: Cell<Press> = const { Cell::new(Press::None) };
    static EVENTS: OnceCell<Sender<Event>> = const { OnceCell::new() };
}

unsafe extern "system" fn keyboard_hook(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let mut press = PRESS.get();
        let decision = press.on_key(&*(data.0 as *const KBDLLHOOKSTRUCT), modifier_held);
        PRESS.set(press);
        if let Some(event) = decision.event {
            EVENTS.with(|events| events.get().map(|events| events.send(event)));
        }
        if decision.toggle_caps_lock {
            // Injecting here would call this hook again before it returns.
            let _ =
                PostThreadMessageW(GetCurrentThreadId(), TOGGLE_CAPS_LOCK, WPARAM(0), LPARAM(0));
        }
        if decision.swallow {
            return LRESULT(1);
        }
    }
    CallNextHookEx(None, code, message, data)
}

fn modifier_held() -> bool {
    [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN]
        .iter()
        .any(|key| is_down(*key))
}

fn is_down(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(i32::from(key.0)) < 0 }
}

fn run_hook(events: Sender<Event>, started: Sender<Result<u32, String>>) {
    extern "C" {
        /// Start of this module, provided by the linker: the handle Windows wants for a hook.
        static __ImageBase: u8;
    }
    EVENTS.with(|cell| {
        let _ = cell.set(events);
    });
    let mut message = MSG::default();
    unsafe {
        // Every key press on the PC waits for this thread, also while transcription loads the CPU.
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        // Creates the message queue, so that a listener dropped at once can reach this thread.
        let _ = PeekMessageW(&mut message, None, WM_USER, WM_USER, PM_NOREMOVE);
        let module = HINSTANCE(&raw const __ImageBase as *mut _);
        let hook = match SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook), Some(module), 0) {
            Ok(hook) => hook,
            Err(error) => {
                let _ = started.send(Err(format!("Cannot listen for Caps Lock: {error}")));
                return;
            }
        };
        // Windows has already seen this press, so it must see the release too.
        if is_down(VK_CAPITAL) {
            PRESS.set(Press::Passing);
        }
        let _ = started.send(Ok(GetCurrentThreadId()));
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            if message.message == TOGGLE_CAPS_LOCK {
                inject_caps_lock(&[DOWN, UP]);
            }
        }
        if let Press::Talking { .. } = PRESS.replace(Press::Passing) {
            // Without the hook, the next auto-repeat would look like a new press and toggle
            // Caps Lock. Two toggles cancel out and leave the key down, as it really is.
            inject_caps_lock(&[DOWN, UP, DOWN]);
        }
        let _ = UnhookWindowsHookEx(hook);
    }
}

fn inject_caps_lock(strokes: &[KEYBD_EVENT_FLAGS]) {
    let inputs: Vec<INPUT> = strokes
        .iter()
        .map(|&flags| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_CAPITAL,
                    // Remote desktop and virtual machine windows read the scan code.
                    wScan: 0x3A,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: OWN_INPUT,
                },
            },
        })
        .collect();
    unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
}

#[cfg(test)]
mod tests {
    use super::*;

    const TALK: Decision = Decision {
        event: Some(Event::Pressed),
        ..SWALLOW
    };
    const RELEASE: Decision = Decision {
        event: Some(Event::Released),
        ..SWALLOW
    };
    const TAP: Decision = Decision {
        event: Some(Event::Tapped),
        toggle_caps_lock: true,
        ..SWALLOW
    };

    fn down(time: u32) -> KBDLLHOOKSTRUCT {
        KBDLLHOOKSTRUCT {
            vkCode: u32::from(VK_CAPITAL.0),
            time,
            ..Default::default()
        }
    }

    fn up(time: u32) -> KBDLLHOOKSTRUCT {
        KBDLLHOOKSTRUCT {
            flags: LLKHF_UP,
            ..down(time)
        }
    }

    #[test]
    fn hold_talks_until_release_and_leaves_caps_lock_alone() {
        let mut press = Press::None;
        assert_eq!(press.on_key(&down(1000), || false), TALK);
        assert_eq!(press.on_key(&up(1300), || false), RELEASE);
        assert_eq!(press, Press::None);
    }

    #[test]
    fn tap_toggles_caps_lock_and_the_next_press_starts_afresh() {
        let mut press = Press::None;
        assert_eq!(press.on_key(&down(1000), || false), TALK);
        assert_eq!(press.on_key(&up(1299), || false), TAP);
        assert_eq!(press.on_key(&down(1400), || false), TALK);
        assert_eq!(press.on_key(&up(5000), || false), RELEASE);
    }

    #[test]
    fn a_press_after_a_lost_release_starts_afresh() {
        let mut press = Press::None;
        press.on_key(&down(1000), || false);
        press.on_key(&down(1500), || false);
        assert_eq!(press.on_key(&down(3000), || false), SWALLOW);
        assert_eq!(press.on_key(&down(9000), || false), TALK);
        assert_eq!(press.on_key(&up(9500), || false), RELEASE);
    }

    #[test]
    fn auto_repeat_is_swallowed_and_does_not_restart_the_hold() {
        let mut press = Press::None;
        press.on_key(&down(1000), || false);
        for time in [1250, 1280, 1310] {
            // A modifier pressed during the hold changes nothing.
            assert_eq!(press.on_key(&down(time), || true), SWALLOW);
        }
        assert_eq!(press.on_key(&up(1320), || true), RELEASE);
    }

    #[test]
    fn hold_is_measured_across_the_clock_wrap() {
        let mut press = Press::None;
        press.on_key(&down(u32::MAX - 99), || false);
        assert_eq!(press.on_key(&up(100), || false), TAP);
        press.on_key(&down(u32::MAX - 99), || false);
        assert_eq!(press.on_key(&up(200), || false), RELEASE);
    }

    #[test]
    fn modifier_at_down_passes_the_whole_press_even_if_released_first() {
        let mut press = Press::None;
        assert_eq!(press.on_key(&down(1000), || true), PASS);
        assert_eq!(press.on_key(&down(1500), || false), PASS);
        assert_eq!(press.on_key(&up(1600), || false), PASS);
        assert_eq!(press.on_key(&down(1700), || false), TALK);
    }

    #[test]
    fn own_input_passes_without_disturbing_a_hold() {
        let own = |key| KBDLLHOOKSTRUCT {
            dwExtraInfo: OWN_INPUT,
            ..key
        };
        for start in [
            Press::None,
            Press::Talking {
                since: 1000,
                last: 1000,
            },
            Press::Passing,
        ] {
            let mut press = start;
            assert_eq!(press.on_key(&own(down(1100)), || false), PASS);
            assert_eq!(press.on_key(&own(up(1100)), || false), PASS);
            assert_eq!(press, start);
        }
    }

    #[test]
    fn caps_lock_injected_by_other_software_works_like_the_real_key() {
        let mut press = Press::None;
        let injected = |key: KBDLLHOOKSTRUCT| KBDLLHOOKSTRUCT {
            flags: key.flags | LLKHF_INJECTED,
            ..key
        };
        assert_eq!(press.on_key(&injected(down(1000)), || false), TALK);
        assert_eq!(press.on_key(&injected(up(2000)), || false), RELEASE);
    }

    #[test]
    fn other_keys_pass_without_even_a_modifier_check() {
        for start in [
            Press::None,
            Press::Talking {
                since: 1000,
                last: 1000,
            },
            Press::Passing,
        ] {
            for code in (0..=0xFF).filter(|code| *code != u32::from(VK_CAPITAL.0)) {
                for key in [down(1100), up(1100)] {
                    let mut press = start;
                    let key = KBDLLHOOKSTRUCT {
                        vkCode: code,
                        ..key
                    };
                    let decision = press.on_key(&key, || panic!("Must not look at the keyboard"));
                    assert_eq!((decision, press), (PASS, start));
                }
            }
        }
    }

    #[test]
    fn up_without_down_passes() {
        let mut press = Press::None;
        assert_eq!(press.on_key(&up(1000), || false), PASS);
        assert_eq!(press, Press::None);
    }
}
