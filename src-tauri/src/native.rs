//! Sends recognized text to the field that was focused when recording started.
//! Reads only focused-control metadata: never field text or passwords. Never logs
//! transcript or clipboard text.
use windows::{
    core::{w, Result as WinResult, BOOL, PCWSTR},
    Win32::{
        Foundation::*,
        Security::*,
        System::{
            Com::*, DataExchange::*, Memory::*, Ole::*, StationsAndDesktops::*, Threading::*,
        },
        UI::{Accessibility::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

use std::{
    hash::{DefaultHasher, Hash, Hasher},
    mem::size_of,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    thread::sleep,
    time::{Duration, Instant},
};

const MAX_UNITS: usize = 10_000;
const PARTIAL: &str = "Text may be partially inserted; review the target before copying.";
/// How long to wait for a page to expose its text box, or for the user to let go of the shortcut
/// keys. The caller looks up the target beside the microphone, so this delays no recording.
const READY_WAIT: Duration = Duration::from_millis(1500);
/// How long the pasted text stays on the clipboard. Chromium passes Ctrl+V to its page process,
/// which then asks the browser process for the clipboard; a busy page can take several hundred
/// milliseconds. Restoring too early would paste the user's old clipboard into the chat, so this
/// errs on the long side. The pasted text is already visible while SONIQ waits.
const PASTE_READ_WAIT: Duration = Duration::from_millis(800);
const TYPING_PAUSE: Duration = Duration::from_millis(20);

pub fn single_instance() -> Result<Option<OwnedHandle>, String> {
    unsafe {
        let handle =
            CreateMutexW(None, false, w!("Local\\SONIQ.Desktop")).map_err(|e| e.to_string())?;
        let existed = GetLastError() == ERROR_ALREADY_EXISTS;
        let owned = OwnedHandle::from_raw_handle(handle.0);
        if existed {
            if let Ok(window) = FindWindowW(None, w!("SONIQ")) {
                let _ = ShowWindow(window, SW_RESTORE);
                let _ = SetForegroundWindow(window);
            }
            return Ok(None);
        }
        Ok(Some(owned))
    }
}

/// Where recording started. `field` is empty when the app had not exposed its controls yet;
/// insertion then requires an editable field in the same window.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    window: isize,
    process: u32,
    field: Option<Field>,
}

#[derive(Clone, Debug, PartialEq)]
struct Field {
    /// Process that provides the control. A WebView2 page lives outside its window's process.
    process: i32,
    kind: Kind,
    chromium: bool,
    runtime_id: Vec<i32>,
    /// Hash of a text box's label. Only a hash, because chat apps can put a contact name there.
    label: Option<u64>,
    /// Position inside the window, so moving the window does not change it.
    area: Area,
    rich_edit: Option<isize>,
    /// A terminal drawn by a web page, such as the one in VS Code.
    terminal: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Area {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Edit,
    Document,
    /// Control types a web editor can have when it does not declare itself a text box.
    Container,
    /// A window or pane: what an app reports before its real controls are available.
    Shell,
    Other,
}

/// Why text cannot be sent now. `Wait` can clear up by itself within a moment.
#[derive(Debug, PartialEq)]
enum Refusal {
    Wait(String),
    Stop(String),
}

impl Refusal {
    fn stop<T>(message: &str) -> Result<T, Self> {
        Err(Self::Stop(message.into()))
    }
    fn message(self) -> String {
        match self {
            Self::Wait(message) | Self::Stop(message) => message,
        }
    }
}

struct Com;
impl Com {
    fn initialize() -> Result<Self, String> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED)
                .ok()
                .map_err(|e| e.to_string())?;
        }
        Ok(Self)
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}

pub fn focused_target() -> Result<Target, String> {
    let (window, process) = wait_for(foreground).map_err(Refusal::message)?;
    let window = window.0 as isize;
    let field = std::thread::spawn(move || {
        let _com = Com::initialize().map_err(Refusal::Stop)?;
        wait_for(|| unsafe { focused_field(HWND(window as *mut _)) })
    })
    .join()
    .map_err(|_| "Focused-field check failed".to_string())?;
    let field = match field {
        Ok(field) => Some(field),
        // A large page can take longer. insert() identifies and checks the field then.
        Err(Refusal::Wait(_)) => None,
        Err(Refusal::Stop(message)) => return Err(message),
    };
    Ok(Target {
        window,
        process,
        field,
    })
}

/// True on the lock screen and behind an administrator prompt.
pub fn screen_locked() -> bool {
    unsafe {
        match OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) {
            Ok(desktop) => {
                let _ = CloseDesktop(desktop);
                false
            }
            Err(error) => error.code() == ERROR_ACCESS_DENIED.to_hresult(),
        }
    }
}

/// The window in front and its process, refused when it cannot take text from SONIQ.
fn foreground() -> Result<(HWND, u32), Refusal> {
    let mut process = 0;
    let window = unsafe {
        let window = GetForegroundWindow();
        GetWindowThreadProcessId(window, Some(&mut process));
        window
    };
    if window.is_invalid() {
        return Refusal::stop("No app window is in front.");
    }
    if process == std::process::id() {
        // A click on the bar can take the focus for a moment; bar.rs gives it back.
        return Err(Refusal::Wait(
            "SONIQ is focused; use transcript preview.".into(),
        ));
    }
    if outranks_soniq(process) {
        return Refusal::stop("This app runs as administrator, so Windows blocks text from SONIQ. Copy the transcript and paste it yourself.");
    }
    Ok((window, process))
}

/// Windows silently drops input sent to a process of higher integrity.
fn outranks_soniq(process: u32) -> bool {
    let theirs = unsafe {
        OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).and_then(|handle| {
            let handle = OwnedHandle::from_raw_handle(handle.0);
            integrity(HANDLE(handle.as_raw_handle()))
        })
    };
    let ours = unsafe { integrity(GetCurrentProcess()) };
    ours.is_ok_and(|ours| blocks_input(theirs.map_err(|e| e.code()), ours))
}

fn blocks_input(theirs: Result<u32, windows::core::HRESULT>, ours: u32) -> bool {
    match theirs {
        Ok(level) => level > ours,
        // An elevated process does not let a normal one read its token.
        Err(code) => code == ERROR_ACCESS_DENIED.to_hresult(),
    }
}

unsafe fn integrity(process: HANDLE) -> WinResult<u32> {
    let mut token = HANDLE::default();
    OpenProcessToken(process, TOKEN_QUERY, &mut token)?;
    let token = OwnedHandle::from_raw_handle(token.0);
    // Aligned room for TOKEN_MANDATORY_LABEL followed by its SID.
    let mut label = [0u64; 16];
    let mut size = 0;
    GetTokenInformation(
        HANDLE(token.as_raw_handle()),
        TokenIntegrityLevel,
        Some(label.as_mut_ptr().cast()),
        size_of_val(&label) as u32,
        &mut size,
    )?;
    let sid = (*label.as_ptr().cast::<TOKEN_MANDATORY_LABEL>()).Label.Sid;
    let last = u32::from(*GetSidSubAuthorityCount(sid)).saturating_sub(1);
    Ok(*GetSidSubAuthority(sid, last))
}

fn window_class(window: HWND) -> String {
    let mut name = [0u16; 256];
    let length = unsafe { GetClassNameW(window, &mut name) };
    String::from_utf16_lossy(&name[..length.max(0) as usize])
}

/// A failed query usually means the app replaced the control meanwhile, so it is worth a retry.
fn inspect<T>(result: WinResult<T>, property: &str) -> Result<T, Refusal> {
    result
        .map_err(|error| Refusal::Wait(format!("Windows could not check the {property}: {error}")))
}

fn wait_for<T>(mut check: impl FnMut() -> Result<T, Refusal>) -> Result<T, Refusal> {
    let deadline = Instant::now() + READY_WAIT;
    loop {
        match check() {
            Err(Refusal::Wait(_)) if Instant::now() < deadline => {
                sleep(Duration::from_millis(50));
            }
            result => return result,
        }
    }
}

unsafe fn focused_field(window: HWND) -> Result<Field, Refusal> {
    let automation: IUIAutomation = inspect(
        CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER),
        "focused app",
    )?;
    let field = inspect(automation.GetFocusedElement(), "focused element")
        .and_then(|element| describe(&element, window));
    if matches!(field, Err(Refusal::Wait(_))) {
        wake_web_pages(&automation, window);
    }
    if GetForegroundWindow() != window {
        return Refusal::stop("Focus changed while checking the field.");
    }
    field
}

/// Chromium builds a page's accessibility tree only after a client asks for it. The page can sit
/// several windows below the app window, so ask each page window directly.
unsafe fn wake_web_pages(automation: &IUIAutomation, window: HWND) {
    unsafe extern "system" fn collect(child: HWND, pages: LPARAM) -> BOOL {
        if window_class(child) == "Chrome_RenderWidgetHostHWND" {
            (*(pages.0 as *mut Vec<HWND>)).push(child);
        }
        true.into()
    }
    let mut pages: Vec<HWND> = Vec::new();
    let _ = EnumChildWindows(Some(window), Some(collect), LPARAM(&raw mut pages as isize));
    for page in pages {
        let _ = automation.ElementFromHandle(page);
    }
}

unsafe fn describe(element: &IUIAutomationElement, window: HWND) -> Result<Field, Refusal> {
    let kind = kind_of(inspect(element.CurrentControlType(), "control type")?);
    let chromium = element
        .CurrentFrameworkId()
        .is_ok_and(|framework| framework == "Chrome");
    let mut facts = Facts {
        kind,
        chromium,
        password: inspect(element.CurrentIsPassword(), "password status")?.as_bool(),
        enabled: inspect(element.CurrentIsEnabled(), "enabled status")?.as_bool(),
        focused: inspect(element.CurrentHasKeyboardFocus(), "keyboard focus")?.as_bool(),
        value_read_only: None,
        state_read_only: None,
        edits_text: false,
    };
    if let Ok(value) = element.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
    {
        facts.value_read_only =
            Some(inspect(value.CurrentIsReadOnly(), "read-only status")?.as_bool());
    }
    if matches!(kind, Kind::Document | Kind::Container) {
        facts.edits_text = element
            .GetCurrentPatternAs::<IUIAutomationTextEditPattern>(UIA_TextEditPatternId)
            .is_ok();
        facts.state_read_only = element
            .GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(
                UIA_LegacyIAccessiblePatternId,
            )
            .and_then(|pattern| pattern.CurrentState())
            .ok()
            .map(|state| state & STATE_SYSTEM_READONLY != 0);
    }
    judge(&facts)?;

    let process = inspect(element.CurrentProcessId(), "field process")?;
    if process == std::process::id() as i32 {
        return Refusal::stop("SONIQ is focused; use transcript preview.");
    }
    let class = inspect(element.CurrentClassName(), "control class")?.to_string();
    let rich_edit = if class == "RichEditD2DPT" {
        let handle = inspect(element.CurrentNativeWindowHandle(), "editor window")?;
        let mut native_process = 0;
        GetWindowThreadProcessId(handle, Some(&mut native_process));
        if handle.is_invalid()
            || !IsWindowUnicode(handle).as_bool()
            || native_process != process as u32
        {
            return Refusal::stop("Cannot verify the Unicode editor window.");
        }
        Some(handle.0 as isize)
    } else {
        None
    };
    // Other control types may build their name from their contents, which SONIQ must not read.
    let label = (kind == Kind::Edit)
        .then(|| element.CurrentName().ok())
        .flatten()
        .map(|name| {
            let mut hasher = DefaultHasher::new();
            name.hash(&mut hasher);
            hasher.finish()
        });
    let mut origin = RECT::default();
    let _ = GetWindowRect(window, &mut origin);
    let area = inspect(element.CurrentBoundingRectangle(), "field position")?;
    Ok(Field {
        process,
        kind,
        chromium,
        runtime_id: inspect(runtime_id(element), "field identity")?,
        label,
        area: Area {
            left: area.left - origin.left,
            top: area.top - origin.top,
            right: area.right - origin.left,
            bottom: area.bottom - origin.top,
        },
        rich_edit,
        terminal: class.contains("xterm"),
    })
}

unsafe fn runtime_id(element: &IUIAutomationElement) -> WinResult<Vec<i32>> {
    let array = element.GetRuntimeId()?;
    let values = (|| {
        let lower = SafeArrayGetLBound(array, 1)?;
        let upper = SafeArrayGetUBound(array, 1)?;
        if upper < lower || upper - lower > 64 {
            return Err(E_UNEXPECTED.into());
        }
        (lower..=upper)
            .map(|index| {
                let mut value = 0i32;
                SafeArrayGetElement(array, &index, (&raw mut value).cast())?;
                Ok(value)
            })
            .collect()
    })();
    let _ = SafeArrayDestroy(array);
    values
}

#[allow(non_upper_case_globals)]
fn kind_of(control: UIA_CONTROLTYPE_ID) -> Kind {
    match control {
        UIA_EditControlTypeId => Kind::Edit,
        UIA_DocumentControlTypeId => Kind::Document,
        UIA_GroupControlTypeId | UIA_CustomControlTypeId | UIA_ComboBoxControlTypeId => {
            Kind::Container
        }
        UIA_PaneControlTypeId | UIA_WindowControlTypeId => Kind::Shell,
        _ => Kind::Other,
    }
}

struct Facts {
    kind: Kind,
    chromium: bool,
    password: bool,
    enabled: bool,
    focused: bool,
    /// Read-only status from the Value pattern; `None` when the control has none.
    value_read_only: Option<bool>,
    /// Read-only bit of the legacy accessibility state.
    state_read_only: Option<bool>,
    /// The control offers the TextEdit pattern.
    edits_text: bool,
}

/// Decides whether the focused control takes text.
///
/// Chromium reports `role=textbox` editors as Edit, but a plain contenteditable as Group, the same
/// type as any other `<div>`. It offers the TextEdit pattern only on text fields and on the page
/// itself, so the pattern proves a Group editable. A page (Document) has it either way; there the
/// read-only state tells an editable page from an ordinary one.
fn judge(facts: &Facts) -> Result<(), Refusal> {
    if facts.password {
        return Refusal::stop("Password fields require manual handling.");
    }
    // Before a page has built its tree, Chromium shows a pane or an empty document, and an app
    // that embeds a page shows only its own host control.
    let unbuilt = match facts.kind {
        Kind::Shell => true,
        Kind::Document => facts.chromium && !facts.edits_text,
        Kind::Container => !facts.chromium && !facts.edits_text,
        Kind::Edit | Kind::Other => false,
    };
    if unbuilt {
        return Err(Refusal::Wait(
            "No text box is focused. Click in the message box and try again.".into(),
        ));
    }
    if !facts.enabled {
        return Refusal::stop("The focused field is disabled.");
    }
    if !facts.focused {
        return Refusal::stop("The field no longer has keyboard focus.");
    }
    if facts.value_read_only == Some(true) {
        return Refusal::stop("The focused field is read-only.");
    }
    let editable = match facts.kind {
        Kind::Edit => true,
        Kind::Document if facts.chromium => facts.state_read_only == Some(false),
        Kind::Document => facts.state_read_only != Some(true),
        Kind::Container => facts.edits_text && facts.state_read_only != Some(true),
        Kind::Shell | Kind::Other => false,
    };
    if editable {
        Ok(())
    } else {
        Refusal::stop("The focused control is not a text box.")
    }
}

/// Is `now` the field where recording started?
///
/// Web editors such as ProseMirror and Lexical can replace their node while the user speaks, which
/// gives the same message box a new runtime id. Refusing that would lose good dictations, so in
/// Chromium a new id is accepted when type, label and place still match. Window, process and
/// "editable, not a password" are always checked. Native controls keep their id for life, so there
/// a new id means another field, for example another Notepad tab.
fn same_field(then: &Field, now: &Field) -> bool {
    then.process == now.process
        && (then.runtime_id == now.runtime_id
            || (then.chromium
                && now.chromium
                && then.kind == now.kind
                && then.label == now.label
                && same_place(then.area, now.area)))
}

/// A message box grows with its text, so the areas need not be equal: one must cover the other's
/// centre. Fields next to each other never do.
fn same_place(first: Area, second: Area) -> bool {
    let covers = |outer: Area, inner: Area| {
        let x = (inner.left + inner.right) / 2;
        let y = (inner.top + inner.bottom) / 2;
        (outer.left..outer.right).contains(&x) && (outer.top..outer.bottom).contains(&y)
    };
    covers(first, second) || covers(second, first)
}

#[derive(Debug, PartialEq)]
enum Route {
    Paste,
    Type,
}

/// Typing cannot carry a line break: it would need Enter, which sends a chat message.
fn choose_route(text: &str, in_terminal: bool, clipboard_lent: bool) -> Result<Route, String> {
    if clipboard_lent && !in_terminal {
        Ok(Route::Paste)
    } else if text.contains('\n') {
        Err("This text has line breaks and the clipboard is busy or holds something SONIQ cannot put back. Copy the transcript and paste it yourself.".into())
    } else {
        Ok(Route::Type)
    }
}

fn is_terminal(window_class: &str) -> bool {
    ["ConsoleWindowClass", "CASCADIA_HOSTING_WINDOW_CLASS"].contains(&window_class)
}

fn check_text(text: &str, in_terminal: bool) -> Result<(), String> {
    if text.chars().any(|c| c.is_control() && c != '\n') {
        return Err("Use manual copy for text with tabs or other control characters.".into());
    }
    if in_terminal && text.contains('\n') {
        return Err("A terminal could run text with line breaks as commands. Copy the transcript and check it before pasting.".into());
    }
    if text.encode_utf16().count() > MAX_UNITS {
        return Err("Transcript is too long for automatic insertion.".into());
    }
    Ok(())
}

/// `Ok` means the text was sent. It can carry a note about something else that went wrong.
/// `on_sent` runs as soon as the text is in the field; returning the clipboard takes longer.
pub fn insert(
    target: &Target,
    text: &str,
    is_current: impl Fn() -> bool,
    on_sent: impl Fn(),
) -> Result<Option<&'static str>, String> {
    let in_terminal = is_terminal(&window_class(HWND(target.window as *mut _)));
    check_text(text, in_terminal)?;
    let _com = Com::initialize()?;
    let field = wait_for(|| verify(target, &is_current)).map_err(Refusal::message)?;
    let rich_edit = field.rich_edit;
    let in_terminal = in_terminal || field.terminal;
    check_text(text, in_terminal)?;
    // From here on only this field will do, even if it was unknown when recording started.
    let target = Target {
        field: Some(field),
        ..target.clone()
    };
    let check = || {
        verify(&target, &is_current)
            .map(|_| ())
            .map_err(Refusal::message)
    };
    // A console program can treat Ctrl+V as a command of its own, so terminals get typed text.
    let clipboard = if in_terminal {
        None
    } else {
        LentClipboard::with_text(text)
    };
    match (
        choose_route(text, in_terminal, clipboard.is_some())?,
        clipboard,
    ) {
        (Route::Paste, Some(clipboard)) => paste(clipboard, check, on_sent),
        _ => {
            type_text(rich_edit, text, check)?;
            on_sent();
            Ok(None)
        }
    }
}

/// Checks everything that must hold right before text is sent.
fn verify(target: &Target, is_current: &impl Fn() -> bool) -> Result<Field, Refusal> {
    if !is_current() {
        return Refusal::stop("Insertion cancelled.");
    }
    for key in [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN] {
        if unsafe { GetAsyncKeyState(key.0 as i32) } < 0 {
            return Err(Refusal::Wait(
                "Release modifier keys, then copy the transcript manually.".into(),
            ));
        }
    }
    let (window, process) = foreground()?;
    let moved = "Focus changed since recording started.";
    if (window.0 as isize, process) != (target.window, target.process) {
        return Refusal::stop(moved);
    }
    let field = unsafe { focused_field(window) }?;
    if target
        .field
        .as_ref()
        .is_some_and(|then| !same_field(then, &field))
    {
        return Refusal::stop(moved);
    }
    if !is_current() {
        return Refusal::stop("Insertion cancelled.");
    }
    Ok(field)
}

fn paste(
    mut clipboard: LentClipboard,
    check: impl Fn() -> Result<(), String>,
    on_sent: impl Fn(),
) -> Result<Option<&'static str>, String> {
    // On any early return, dropping `clipboard` puts the user's contents back.
    check()?;
    let sent = press_paste();
    let read_by = Instant::now() + PASTE_READ_WAIT;
    if sent.is_ok() {
        on_sent();
    }
    sleep(read_by.saturating_duration_since(Instant::now()));
    let returned = clipboard.give_back();
    sent?;
    Ok(returned
        .is_err()
        .then_some("What you had copied before could not be put back on the clipboard."))
}

fn press_paste() -> Result<(), String> {
    let key = |key: VIRTUAL_KEY, flags| {
        // Some apps read the scan code instead of the key code.
        let scan = unsafe { MapVirtualKeyW(u32::from(key.0), MAPVK_VK_TO_VSC) } as u16;
        key_event(key, scan, flags)
    };
    let inputs = [
        key(VK_CONTROL, KEYBD_EVENT_FLAGS(0)),
        key(VK_V, KEYBD_EVENT_FLAGS(0)),
        key(VK_V, KEYEVENTF_KEYUP),
        key(VK_CONTROL, KEYEVENTF_KEYUP),
    ];
    match send(&inputs) {
        4 => Ok(()),
        0 => Err("Windows blocked the paste.".into()),
        _ => {
            // Never leave Ctrl held down.
            send(&inputs[2..]);
            Err(format!("Windows blocked some input. {PARTIAL}"))
        }
    }
}

/// Sends one character at a time: whole-string input was corrupted or dropped by real editors.
fn type_text(
    rich_edit: Option<isize>,
    text: &str,
    check: impl Fn() -> Result<(), String>,
) -> Result<(), String> {
    let mut started = false;
    for character in text.chars() {
        let sent = check().and_then(|()| {
            started = true;
            match rich_edit {
                Some(editor) => type_into_rich_edit(editor, character),
                None => type_character(character),
            }
        });
        if let Err(error) = sent {
            return Err(if started {
                format!("{error} {PARTIAL}")
            } else {
                error
            });
        }
    }
    Ok(())
}

fn type_character(character: char) -> Result<(), String> {
    let mut inputs = Vec::with_capacity(4);
    for &unit in character.encode_utf16(&mut [0; 2]).iter() {
        for flags in [KEYEVENTF_UNICODE, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP] {
            inputs.push(key_event(VIRTUAL_KEY(0), unit, flags));
        }
    }
    if send(&inputs) != inputs.len() {
        return Err("Windows blocked some input.".into());
    }
    sleep(TYPING_PAUSE);
    Ok(())
}

/// Modern Notepad corrupted queued Unicode input. Its verified RichEdit window accepts
/// synchronous WM_CHAR instead.
fn type_into_rich_edit(editor: isize, character: char) -> Result<(), String> {
    for &unit in character.encode_utf16(&mut [0; 2]).iter() {
        let sent = unsafe {
            SendMessageTimeoutW(
                HWND(editor as *mut _),
                WM_CHAR,
                WPARAM(unit as usize),
                LPARAM(1),
                SMTO_ABORTIFHUNG | SMTO_ERRORONEXIT,
                1000,
                None,
            )
        };
        if sent.0 == 0 {
            return Err("The editor blocked input or did not respond.".into());
        }
    }
    Ok(())
}

fn key_event(key: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn send(inputs: &[INPUT]) -> usize {
    unsafe { SendInput(inputs, size_of::<INPUT>() as i32) as usize }
}

/// Clipboard contents: format numbers with their raw bytes, in the order the app offered them.
type Contents = Vec<(u32, Vec<u8>)>;

/// The clipboard while it holds dictated text; gives the user's own contents back.
struct LentClipboard {
    previous: Option<Contents>,
    sequence: u32,
}

impl LentClipboard {
    /// Puts `text` on the clipboard, or returns `None` and leaves the clipboard as it was when it
    /// is busy or holds something that cannot be put back.
    fn with_text(text: &str) -> Option<Self> {
        let marks = privacy_marks().ok()?;
        let dictated = text_contents(text);
        let previous = with_clipboard(|| unsafe {
            let previous = read_clipboard(&marks)?;
            if let Err(error) = write_clipboard(&dictated, &marks) {
                let _ = restore(&previous, &marks);
                return Err(error);
            }
            Ok(previous)
        })
        .ok()?;
        Some(Self {
            previous: Some(previous),
            sequence: unsafe { GetClipboardSequenceNumber() },
        })
    }

    fn give_back(&mut self) -> Result<(), String> {
        let Some(previous) = self.previous.take() else {
            return Ok(());
        };
        let marks = privacy_marks()?;
        with_clipboard(|| unsafe {
            // A different number means the user copied something newer. Keep that.
            if GetClipboardSequenceNumber() != self.sequence {
                return Ok(());
            }
            restore(&previous, &marks)
        })
    }
}

impl Drop for LentClipboard {
    fn drop(&mut self) {
        let _ = self.give_back();
    }
}

/// Formats that make clipboard history, cloud sync and clipboard monitors skip the contents.
/// The restored text carries them too, or history would list it a second time.
fn privacy_marks() -> Result<[u32; 3], String> {
    Ok([
        registered_format(w!("ExcludeClipboardContentFromMonitorProcessing"))?,
        registered_format(w!("CanIncludeInClipboardHistory"))?,
        registered_format(w!("CanUploadToCloudClipboard"))?,
    ])
}

fn registered_format(name: PCWSTR) -> Result<u32, String> {
    match unsafe { RegisterClipboardFormatW(name) } {
        0 => Err("Windows refused a clipboard format.".into()),
        format => Ok(format),
    }
}

const UNICODE_TEXT: u32 = CF_UNICODETEXT.0 as u32;
/// Two screenshots of a 4K screen. Copying more would delay the paste.
const MAX_SAVED_BYTES: usize = 64 * 1024 * 1024;

/// The formats to save so that putting them back restores what the user had, or `None` when that
/// is not possible. Text, pictures and registered formats such as HTML are plain bytes. Files and
/// drawings are not: they refer to other objects. `companions` carry no content of their own.
fn formats_to_save(formats: &[u32], companions: &[u32]) -> Option<Vec<u32>> {
    let number = |format: CLIPBOARD_FORMAT| u32::from(format.0);
    let pictures = [CF_DIB, CF_DIBV5].map(number);
    let has_text = formats.contains(&UNICODE_TEXT);
    let has_picture = pictures.iter().any(|picture| formats.contains(picture));
    let mut wanted = Vec::new();
    for format in formats {
        // Windows derives these from the text or the picture by itself.
        let derived = (has_text
            && [CF_TEXT, CF_OEMTEXT, CF_LOCALE]
                .map(number)
                .contains(format))
            || (has_picture && [CF_BITMAP, CF_PALETTE].map(number).contains(format));
        if derived || companions.contains(format) {
            continue;
        }
        let registered = (0xC000..=0xFFFF).contains(format);
        if *format != UNICODE_TEXT && !pictures.contains(format) && !registered {
            return None;
        }
        wanted.push(*format);
    }
    // Something was there that this list does not name.
    (formats.is_empty() || !wanted.is_empty()).then_some(wanted)
}

fn text_contents(text: &str) -> Contents {
    let units = clipboard_units(text);
    let bytes = units.iter().chain(&[0]).flat_map(|unit| unit.to_le_bytes());
    vec![(UNICODE_TEXT, bytes.collect())]
}

/// Windows separates clipboard lines with CR LF. Older apps ignore a lone LF.
fn clipboard_units(text: &str) -> Vec<u16> {
    text.replace("\r\n", "\n")
        .replace('\n', "\r\n")
        .encode_utf16()
        .collect()
}

/// Runs `work` with the clipboard open, retrying briefly while another app holds it.
fn with_clipboard<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    unsafe {
        // Setting data needs an owner window. Naming the target's window would make that app
        // think it copied the text itself. This one goes away at once, because an owner without
        // a message loop would block the next app that copies something.
        let owner = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            PCWSTR::null(),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            None,
            None,
        )
        .map_err(|e| e.to_string())?;
        let mut attempts = 25;
        let result = loop {
            if OpenClipboard(Some(owner)).is_ok() {
                let result = work();
                let _ = CloseClipboard();
                break result;
            }
            attempts -= 1;
            if attempts == 0 {
                break Err("Another app is using the clipboard. Try again.".into());
            }
            sleep(Duration::from_millis(20));
        };
        let _ = DestroyWindow(owner);
        result
    }
}

/// Reads the open clipboard. Fails when `restore` could not bring its contents back.
unsafe fn read_clipboard(marks: &[u32; 3]) -> Result<Contents, String> {
    let mut formats = Vec::new();
    let mut format = 0;
    loop {
        // Zero means both "no more" and "failed"; only the error code tells them apart.
        SetLastError(ERROR_SUCCESS);
        format = EnumClipboardFormats(format);
        if format == 0 {
            break;
        }
        formats.push(format);
    }
    if GetLastError() != ERROR_SUCCESS {
        return Err("Cannot list the clipboard contents.".into());
    }
    let [monitor, history, cloud] = *marks;
    // OLE adds the last two to whatever a .NET or Office app copies, plain text included.
    let companions = [
        monitor,
        history,
        cloud,
        registered_format(w!("DataObject"))?,
        registered_format(w!("Ole Private Data"))?,
    ];
    let formats = formats_to_save(&formats, &companions)
        .ok_or("The clipboard holds something SONIQ cannot put back.")?;
    let mut contents = Contents::new();
    let mut room = MAX_SAVED_BYTES;
    for format in formats {
        let bytes = read_format(format, room)?;
        room -= bytes.len();
        contents.push((format, bytes));
    }
    Ok(contents)
}

/// Fails for data that is not plain memory, which some apps offer under registered names.
unsafe fn read_format(format: u32, room: usize) -> Result<Vec<u8>, String> {
    let memory = HGLOBAL(GetClipboardData(format).map_err(|e| e.to_string())?.0);
    let size = GlobalSize(memory);
    if size == 0 || size > room {
        return Err("The clipboard holds too much, or something SONIQ cannot read.".into());
    }
    let start = GlobalLock(memory).cast::<u8>();
    if start.is_null() {
        return Err("Cannot read the clipboard.".into());
    }
    let bytes = std::slice::from_raw_parts(start, size).to_vec();
    let _ = GlobalUnlock(memory);
    Ok(bytes)
}

unsafe fn restore(contents: &Contents, marks: &[u32]) -> Result<(), String> {
    // An empty clipboard stays really empty.
    write_clipboard(contents, if contents.is_empty() { &[] } else { marks })
}

/// Replaces the contents of the open clipboard. Each mark is stored as a DWORD of zero.
unsafe fn write_clipboard(contents: &Contents, marks: &[u32]) -> Result<(), String> {
    // Allocate first, so that running out of memory cannot cost the user the old contents.
    let mut items = Vec::new();
    for (format, bytes) in contents {
        items.push((*format, GlobalBytes::new(bytes)?));
    }
    for &mark in marks {
        items.push((mark, GlobalBytes::new(&[0; 4])?));
    }
    EmptyClipboard().map_err(|e| e.to_string())?;
    for (format, memory) in items {
        SetClipboardData(format, Some(HANDLE(memory.0 .0))).map_err(|e| e.to_string())?;
        // Windows owns the memory now.
        std::mem::forget(memory);
    }
    Ok(())
}

/// Movable global memory, the form in which the clipboard takes data.
struct GlobalBytes(HGLOBAL);

impl GlobalBytes {
    unsafe fn new(bytes: &[u8]) -> Result<Self, String> {
        let memory = GlobalAlloc(GMEM_MOVEABLE, bytes.len())
            .map(Self)
            .map_err(|e| e.to_string())?;
        let start = GlobalLock(memory.0).cast::<u8>();
        if start.is_null() {
            return Err("Cannot allocate clipboard memory.".into());
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), start, bytes.len());
        let _ = GlobalUnlock(memory.0);
        Ok(memory)
    }
}

impl Drop for GlobalBytes {
    fn drop(&mut self) {
        let _ = unsafe { GlobalFree(Some(self.0)) };
    }
}

pub fn copy(text: &str) -> Result<(), String> {
    let contents = text_contents(text);
    with_clipboard(|| unsafe { write_clipboard(&contents, &[]) })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOWHERE: Target = Target {
        window: 0,
        process: 0,
        field: None,
    };

    fn facts(kind: Kind) -> Facts {
        Facts {
            kind,
            chromium: true,
            password: false,
            enabled: true,
            focused: true,
            value_read_only: None,
            state_read_only: Some(false),
            edits_text: false,
        }
    }

    fn message_box() -> Field {
        Field {
            process: 7,
            kind: Kind::Edit,
            chromium: true,
            runtime_id: vec![42, 1],
            label: Some(1),
            area: Area {
                left: 100,
                top: 900,
                right: 700,
                bottom: 940,
            },
            rich_edit: None,
            terminal: false,
        }
    }

    fn not_sent() {
        panic!("Nothing was sent.");
    }

    fn is_stop(result: Result<(), Refusal>) -> bool {
        matches!(result, Err(Refusal::Stop(_)))
    }

    #[test]
    fn stale_target_is_refused_before_typing() {
        assert!(insert(&NOWHERE, "This must never be typed", || true, not_sent).is_err());
    }

    #[test]
    fn control_characters_and_oversized_text_are_refused_before_target_access() {
        let untouched = || panic!("Target must not be accessed");
        for text in ["tab\tkey", "return\rkey", "escape\u{1b}", "null\0"] {
            let error = insert(&NOWHERE, text, untouched, not_sent).unwrap_err();
            assert!(error.contains("control characters"));
        }
        let error = insert(&NOWHERE, &"x".repeat(MAX_UNITS + 1), untouched, not_sent).unwrap_err();
        assert!(error.contains("too long"));
    }

    #[test]
    fn cancelled_session_is_refused_before_target_access() {
        assert_eq!(
            insert(&NOWHERE, "Do not send", || false, not_sent).unwrap_err(),
            "Insertion cancelled."
        );
    }

    #[test]
    fn line_breaks_are_allowed_except_in_terminals() {
        assert!(check_text("first\nsecond", false).is_ok());
        assert!(check_text("one line", true).is_ok());
        assert!(check_text("first\nsecond", true)
            .unwrap_err()
            .contains("terminal"));
        assert!(is_terminal("ConsoleWindowClass"));
        assert!(is_terminal("CASCADIA_HOSTING_WINDOW_CLASS"));
        assert!(!is_terminal("Chrome_WidgetWin_1"));
    }

    #[test]
    fn paste_is_used_whenever_the_clipboard_can_be_lent() {
        assert_eq!(choose_route("a\nb", false, true), Ok(Route::Paste));
        assert_eq!(choose_route("a", false, false), Ok(Route::Type));
        assert_eq!(choose_route("a", true, true), Ok(Route::Type));
        assert!(choose_route("a\nb", false, false).is_err());
        assert!(choose_route("a\nb", true, true).is_err());
    }

    #[test]
    fn the_clipboard_is_lent_only_when_it_can_be_put_back() {
        const MARK: u32 = 0xC100;
        const HTML: u32 = 0xC200;
        let number = |format: CLIPBOARD_FORMAT| u32::from(format.0);
        let [text, oem, locale] = [CF_TEXT, CF_OEMTEXT, CF_LOCALE].map(number);
        let [bitmap, picture] = [CF_BITMAP, CF_DIB].map(number);
        let save = |formats: &[u32]| formats_to_save(formats, &[MARK]);
        assert_eq!(save(&[]), Some(vec![]));
        assert_eq!(
            save(&[HTML, UNICODE_TEXT, locale, text, oem, MARK]),
            Some(vec![HTML, UNICODE_TEXT])
        );
        assert_eq!(save(&[bitmap, HTML, picture]), Some(vec![HTML, picture]));
        // A file list or a drawing refers to other objects.
        for other in [CF_HDROP, CF_ENHMETAFILE, CF_METAFILEPICT].map(number) {
            assert_eq!(save(&[other]), None);
            assert_eq!(save(&[UNICODE_TEXT, HTML, other]), None);
        }
        // Nothing here says what else was on the clipboard.
        assert_eq!(save(&[MARK]), None);
        assert_eq!(save(&[bitmap]), None);
    }

    #[test]
    fn clipboard_text_uses_windows_line_ends() {
        let units = |text: &str| text.encode_utf16().collect::<Vec<_>>();
        assert_eq!(clipboard_units("a\nb\r\nc"), units("a\r\nb\r\nc"));
        assert_eq!(clipboard_units("नमस्ते 😀"), units("नमस्ते 😀"));
    }

    #[test]
    fn editable_controls_are_accepted() {
        let editor = |kind| Facts {
            edits_text: true,
            ..facts(kind)
        };
        assert_eq!(judge(&facts(Kind::Edit)), Ok(()));
        assert_eq!(judge(&editor(Kind::Container)), Ok(()));
        assert_eq!(judge(&editor(Kind::Document)), Ok(()));
        // Native editors such as WordPad are documents without the web-only evidence.
        assert_eq!(
            judge(&Facts {
                chromium: false,
                state_read_only: None,
                ..facts(Kind::Document)
            }),
            Ok(())
        );
    }

    #[test]
    fn controls_that_do_not_take_text_are_refused() {
        assert!(is_stop(judge(&facts(Kind::Other))));
        assert!(is_stop(judge(&facts(Kind::Container))));
        assert!(is_stop(judge(&Facts {
            edits_text: true,
            state_read_only: Some(true),
            ..facts(Kind::Document)
        })));
        for kind in [Kind::Edit, Kind::Document, Kind::Container] {
            let editor = || Facts {
                edits_text: true,
                ..facts(kind)
            };
            assert!(is_stop(judge(&Facts {
                password: true,
                ..editor()
            })));
            assert!(is_stop(judge(&Facts {
                enabled: false,
                ..editor()
            })));
            assert!(is_stop(judge(&Facts {
                focused: false,
                ..editor()
            })));
            assert!(is_stop(judge(&Facts {
                value_read_only: Some(true),
                ..editor()
            })));
        }
    }

    #[test]
    fn an_app_still_building_its_controls_is_worth_a_wait() {
        let host_control = Facts {
            chromium: false,
            ..facts(Kind::Container)
        };
        for facts in [facts(Kind::Shell), facts(Kind::Document), host_control] {
            assert!(matches!(judge(&facts), Err(Refusal::Wait(_))));
        }
        assert!(is_stop(judge(&Facts {
            password: true,
            ..facts(Kind::Shell)
        })));
    }

    #[test]
    fn a_rebuilt_web_editor_is_the_same_field() {
        let then = message_box();
        let grown = Field {
            runtime_id: vec![42, 2],
            area: Area {
                top: 700,
                ..then.area
            },
            ..then.clone()
        };
        assert!(same_field(&then, &grown));
        let native = |field: &Field| Field {
            chromium: false,
            ..field.clone()
        };
        assert!(same_field(&native(&then), &native(&then)));
        assert!(!same_field(&native(&then), &native(&grown)));
    }

    #[test]
    fn another_field_is_not_the_same_field() {
        let then = message_box();
        let rebuilt = Field {
            runtime_id: vec![42, 2],
            ..then.clone()
        };
        let elsewhere = Area {
            top: 100,
            bottom: 140,
            ..then.area
        };
        for other in [
            Field {
                area: elsewhere,
                ..rebuilt.clone()
            },
            Field {
                label: Some(2),
                ..rebuilt.clone()
            },
            Field {
                kind: Kind::Container,
                ..rebuilt.clone()
            },
            Field {
                process: 8,
                ..then.clone()
            },
        ] {
            assert!(!same_field(&then, &other));
        }
    }

    #[test]
    fn only_a_higher_privilege_blocks_input() {
        const MEDIUM: u32 = 0x2000;
        const HIGH: u32 = 0x3000;
        assert!(blocks_input(Ok(HIGH), MEDIUM));
        assert!(blocks_input(Err(ERROR_ACCESS_DENIED.to_hresult()), MEDIUM));
        assert!(!blocks_input(Ok(MEDIUM), MEDIUM));
        assert!(!blocks_input(Ok(MEDIUM), HIGH));
        assert!(!blocks_input(
            Err(ERROR_INVALID_PARAMETER.to_hresult()),
            MEDIUM
        ));
        assert!(!outranks_soniq(std::process::id()));
    }
}
