//! Window placement of the floating bar. What the bar shows is in src/Bar.tsx.
use std::sync::{
    atomic::{AtomicIsize, Ordering::Relaxed},
    Mutex, Once,
};
use windows::Win32::{
    Foundation::{HWND, RECT},
    UI::{
        Accessibility::{SetWinEventHook, HWINEVENTHOOK},
        WindowsAndMessaging::*,
    },
};

/// Logical pixels. Every state except an error fits one size, so the window does not
/// resize on hover or during a dictation. Windows refuses windows below about 136 x 39.
const SIZE: (f64, f64) = (248., 44.);
const ERROR_SIZE: (f64, f64) = (340., 44.);
/// Between the window and the edge of the work area. The pill itself sits 6 higher.
const GAP: f64 = 4.;

/// Physical pixels of the virtual desktop; left and top are negative on a monitor that
/// is left of or above the primary one.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Area {
    left: i32,
    top: i32,
    width: i32,
    height: i32,
}

impl Area {
    fn contains(&self, (x, y): (i32, i32)) -> bool {
        (self.left..self.left + self.width).contains(&x)
            && (self.top..self.top + self.height).contains(&y)
    }
}

struct Screen {
    bounds: Area,
    /// Without the taskbar, whichever side it is on.
    work: Area,
    scale: f64,
}

/// The screen that holds the point, else the primary one, which always starts at 0, 0.
fn pick(screens: &[Screen], point: (i32, i32)) -> Option<&Screen> {
    let holding = |point| screens.iter().find(|screen| screen.bounds.contains(point));
    holding(point).or_else(|| holding((0, 0)))
}

fn place(phase: &str, screen: &Screen) -> Area {
    let (width, height) = if phase == "error" { ERROR_SIZE } else { SIZE };
    let pixels = |logical: f64| (logical * screen.scale).round() as i32;
    let (width, height) = (pixels(width), pixels(height));
    let work = screen.work;
    Area {
        left: work.left + (work.width - width) / 2,
        top: work.top + work.height - height - pixels(GAP),
        width,
        height,
    }
}

/// Call on the main thread after every state change. Returns at once unless the bar has
/// to appear, disappear or change size.
pub fn show(window: &tauri::WebviewWindow, phase: &str, enabled: bool) {
    static CURRENT: Mutex<String> = Mutex::new(String::new());
    let wanted = match phase {
        // One dictation: the bar must not jump to another monitor halfway.
        "recording" | "transcribing" => "dictation",
        _ if !enabled => "hidden",
        other => other,
    };
    {
        let mut current = CURRENT.lock().unwrap();
        if *current == wanted {
            return;
        }
        *current = wanted.into();
    }
    if update(window, wanted).is_none() {
        // Try again at the next state change.
        CURRENT.lock().unwrap().clear();
    }
}

fn update(window: &tauri::WebviewWindow, phase: &str) -> Option<()> {
    let bar = HWND(window.hwnd().ok()?.0);
    if phase == "hidden" {
        let _ = unsafe { ShowWindow(bar, SW_HIDE) };
        return Some(());
    }
    let screens: Vec<Screen> = window
        .available_monitors()
        .ok()?
        .iter()
        .map(|monitor| {
            let work = monitor.work_area();
            Screen {
                bounds: Area {
                    left: monitor.position().x,
                    top: monitor.position().y,
                    width: monitor.size().width as i32,
                    height: monitor.size().height as i32,
                },
                work: Area {
                    left: work.position.x,
                    top: work.position.y,
                    width: work.size.width as i32,
                    height: work.size.height as i32,
                },
                scale: monitor.scale_factor(),
            }
        })
        .collect();
    let wanted = place(phase, pick(&screens, foreground_center())?);
    prepare(bar);
    // Moving to a monitor with another scale makes Windows resize the window once more.
    for _ in 0..2 {
        if area(bar) != Some(wanted) || !unsafe { IsWindowVisible(bar) }.as_bool() {
            // Tauri's own show() may activate the window; this cannot.
            unsafe {
                SetWindowPos(
                    bar,
                    Some(HWND_TOPMOST),
                    wanted.left,
                    wanted.top,
                    wanted.width,
                    wanted.height,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                )
            }
            .ok()?;
        }
    }
    Some(())
}

fn area(window: HWND) -> Option<Area> {
    let mut rect = RECT::default();
    unsafe { GetWindowRect(window, &mut rect) }.ok()?;
    Some(Area {
        left: rect.left,
        top: rect.top,
        width: rect.right - rect.left,
        height: rect.bottom - rect.top,
    })
}

/// A minimized or missing window gives a point outside every screen or at 0, 0: primary.
fn foreground_center() -> (i32, i32) {
    area(unsafe { GetForegroundWindow() })
        .map(|area| (area.left + area.width / 2, area.top + area.height / 2))
        .unwrap_or_default()
}

static BAR: AtomicIsize = AtomicIsize::new(0);
static LAST_FOREGROUND: AtomicIsize = AtomicIsize::new(0);

/// Once, before the window is first shown.
fn prepare(bar: HWND) {
    static PREPARED: Once = Once::new();
    PREPARED.call_once(|| unsafe {
        // Tauri marks every window as an app window, which would list the bar in Alt+Tab.
        let style = GetWindowLongPtrW(bar, GWL_EXSTYLE);
        let style = (style & !(WS_EX_APPWINDOW.0 as isize)) | WS_EX_TOOLWINDOW.0 as isize;
        SetWindowLongPtrW(bar, GWL_EXSTYLE, style);
        BAR.store(bar.0 as isize, Relaxed);
        LAST_FOREGROUND.store(GetForegroundWindow().0 as isize, Relaxed);
        // Lives as long as the app.
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(return_focus),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );
    });
}

/// `focusable: false` stops Windows from activating the bar on a click, but the browser
/// inside belongs to another process and answers clicks itself. If it does take the
/// foreground, the app that will receive the text gets it back.
unsafe extern "system" fn return_focus(
    _: HWINEVENTHOOK,
    _: u32,
    window: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    if window.0 as isize == BAR.load(Relaxed) {
        let _ = SetForegroundWindow(HWND(LAST_FOREGROUND.load(Relaxed) as *mut _));
    } else {
        LAST_FOREGROUND.store(window.0 as isize, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn area(left: i32, top: i32, width: i32, height: i32) -> Area {
        Area {
            left,
            top,
            width,
            height,
        }
    }

    fn screen(bounds: Area, work: Area, scale: f64) -> Screen {
        Screen {
            bounds,
            work,
            scale,
        }
    }

    #[test]
    fn sits_centred_above_a_bottom_taskbar() {
        let screen = screen(area(0, 0, 1920, 1080), area(0, 0, 1920, 1032), 1.);
        assert_eq!(place("ready", &screen), area(836, 984, 248, 44));
        assert_eq!(place("error", &screen), area(790, 984, 340, 44));
    }

    #[test]
    fn grows_with_the_display_scale() {
        let screen = screen(area(0, 0, 1920, 1080), area(0, 0, 1920, 1008), 1.5);
        assert_eq!(place("ready", &screen), area(774, 936, 372, 66));
    }

    #[test]
    fn centres_beside_a_left_taskbar() {
        let screen = screen(area(0, 0, 1920, 1080), area(62, 0, 1858, 1080), 1.);
        assert_eq!(place("dictation", &screen), area(867, 1032, 248, 44));
    }

    #[test]
    fn follows_the_point_to_a_monitor_with_negative_coordinates() {
        let screens = [
            screen(area(0, 0, 1920, 1080), area(0, 0, 1920, 1032), 1.),
            screen(
                area(-2560, -200, 2560, 1440),
                area(-2560, -200, 2560, 1368),
                1.5,
            ),
        ];
        let chosen = pick(&screens, (-1280, 500)).unwrap();
        assert_eq!(place("ready", chosen), area(-1466, 1096, 372, 66));
        // Shared edge: x 0 belongs to the primary monitor, x -1 to the other one.
        assert_eq!(pick(&screens, (0, 0)).unwrap().scale, 1.);
        assert_eq!(pick(&screens, (-1, 0)).unwrap().scale, 1.5);
    }

    #[test]
    fn a_point_on_no_screen_means_the_primary_monitor() {
        let screens = [
            screen(area(1920, 0, 1920, 1080), area(1920, 0, 1920, 1032), 1.),
            screen(area(0, 0, 1920, 1080), area(0, 0, 1920, 1032), 1.25),
        ];
        // Where Windows parks minimized windows.
        assert_eq!(pick(&screens, (-32000, -32000)).unwrap().scale, 1.25);
        assert!(pick(&[], (0, 0)).is_none());
    }
}
