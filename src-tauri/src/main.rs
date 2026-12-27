#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bar;
mod capture;
mod hotkey;
mod native;
mod settings;
mod worker;

use serde::Serialize;
use serde_json::{json, Value};
use settings::{Settings, CAPS_LOCK};
use std::{
    sync::{mpsc, Arc, Mutex},
    time::{Duration, Instant},
};
use tauri::{Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

#[derive(Clone, Serialize)]
struct View {
    phase: String,
    message: String,
    text: String,
    raw_text: String,
    partial: String,
    seconds: f64,
    inference_seconds: Option<f64>,
    /// Stop/release to transcript ready: WAV write, IPC, decoding and recognition.
    latency_seconds: Option<f64>,
    model_load_seconds: Option<f64>,
    inserted: bool,
    /// Typing into the other app was tried and failed; the text waits for a copy.
    not_typed: bool,
    /// Measured microphone loudness while recording, 0 to 1.
    level: f32,
}

impl Default for View {
    fn default() -> Self {
        Self {
            phase: "loading".into(),
            message: "Starting local speech engine…".into(),
            text: String::new(),
            raw_text: String::new(),
            partial: String::new(),
            seconds: 0.,
            inference_seconds: None,
            latency_seconds: None,
            model_load_seconds: None,
            inserted: false,
            not_typed: false,
            level: 0.,
        }
    }
}

impl View {
    /// Per-dictation numbers; the model load time belongs to the worker and stays.
    fn clear_measurements(&mut self) {
        self.inference_seconds = None;
        self.latency_seconds = None;
    }

    /// The view from before a tap, without announcing its outcome a second time.
    fn after_tap(mut self) -> Self {
        self.inserted = false;
        if self.text.is_empty() {
            self.clear_measurements();
        }
        self
    }
}

struct Runtime {
    settings: Settings,
    view: View,
    worker: Option<worker::Worker>,
    recording: Option<mpsc::Sender<bool>>,
    session: u64,
    /// The field that had focus when recording started. Looking it up can take a moment
    /// in web-based apps, so it runs beside the microphone instead of delaying it.
    target: Option<mpsc::Receiver<Result<native::Target, String>>>,
    talk_key: Option<hotkey::Listener>,
    /// The session opened by the talk key and what was shown before it: a tap ends only its
    /// own recording and must not cost the user the previous transcript.
    key_press: Option<(u64, View)>,
    key_down: bool,
    /// The talk key went down while the last dictation was still being written.
    key_waiting: bool,
    /// The model is loaded and its process runs; a failed recording does not change that.
    engine_ready: bool,
    session_dir: Option<Arc<tempfile::TempDir>>,
    preview_pending: bool,
    worker_generation: u64,
    stopped_at: Option<Instant>,
}

impl Runtime {
    /// After a microphone or typing error the next key press may simply try again.
    fn can_record(&self) -> bool {
        self.engine_ready && ["ready", "error"].contains(&self.view.phase.as_str())
    }
}

type Shared = Arc<Mutex<Runtime>>;

/// Held while text goes to another app, so that quitting can wait for the clipboard.
static INSERTING: Mutex<()> = Mutex::new(());

fn emit(app: &tauri::AppHandle, state: &Runtime) {
    let _ = app.emit("state", &state.view);
    let phase = state.view.phase.clone();
    let enabled = state.settings.show_bar;
    let handle = app.clone();
    // Window operations must not wait for the UI thread while state is locked.
    let _ = app.run_on_main_thread(move || {
        if let Some(indicator) = handle.get_webview_window("indicator") {
            bar::show(&indicator, &phase, enabled);
        }
    });
}

fn fail(app: &tauri::AppHandle, message: String) {
    let shared = app.state::<Shared>();
    let mut state = shared.lock().unwrap();
    state.view.phase = "error".into();
    state.view.message = message;
    emit(app, &state);
}

fn worker_failed(app: &tauri::AppHandle, generation: u64, error: String) {
    let shared = app.state::<Shared>();
    let mut state = shared.lock().unwrap();
    if generation != state.worker_generation {
        return;
    }
    if let Some(stop) = state.recording.take() {
        let _ = stop.send(true);
    }
    state.engine_ready = false;
    state.view.phase = "error".into();
    state.view.message = error;
    state.target = None;
    state.session_dir = None;
    emit(app, &state);
}

fn receive(app: &tauri::AppHandle, value: Value, generation: u64) {
    let shared = app.state::<Shared>();
    let mut state = shared.lock().unwrap();
    let mut insertion = None;
    if generation != state.worker_generation {
        return;
    }
    if value["event"] == "ready" {
        state.engine_ready = true;
        state.view.phase = "ready".into();
        state.view.message = "Ready. Your microphone is off.".into();
        state.view.model_load_seconds = value["load_seconds"].as_f64();
    } else {
        if value["id"].as_u64() != Some(state.session) {
            return;
        }
        if value["event"] == "partial" {
            state.preview_pending = false;
            if state.view.phase == "recording" {
                state.view.partial = value["text"].as_str().unwrap_or("").into();
            }
        } else if value["event"] == "transcript" {
            state.view.text = value["text"].as_str().unwrap_or("").into();
            state.view.raw_text = value["raw_text"].as_str().unwrap_or("").into();
            state.view.inference_seconds = value["inference_seconds"].as_f64();
            state.view.latency_seconds = state
                .stopped_at
                .take()
                .map(|stopped| stopped.elapsed().as_secs_f64());
            state.view.phase = "ready".into();
            state.view.partial.clear();
            state.session_dir = None;
            state.view.message = if state.view.text.is_empty() {
                "No speech recognized."
            } else {
                "Transcript ready. Copy it, or dictate into a supported field."
            }
            .into();
            let target = state.target.take();
            if let Some(target) = target.filter(|_| !state.view.text.is_empty()) {
                insertion = Some((target, state.view.text.clone(), state.session));
                state.view.phase = "transcribing".into();
                state.view.message = "Typing into the original field…".into();
            }
        } else if value["event"] == "error" {
            state.view.phase = "error".into();
            state.view.message = value["message"]
                .as_str()
                .unwrap_or("Speech engine failed.")
                .into();
            if let Some(stop) = state.recording.take() {
                let _ = stop.send(true);
            }
            state.target = None;
            state.session_dir = None;
        }
    }
    emit(app, &state);
    drop(state);
    // UI Automation can call a window provider: do not hold state across it.
    if let Some((target, text, session)) = insertion {
        insert(app, target, &text, session);
    }
    resume_talk(app);
}

fn insert(
    app: &tauri::AppHandle,
    target: mpsc::Receiver<Result<native::Target, String>>,
    text: &str,
    session: u64,
) {
    let shared = app.state::<Shared>();
    let _inserting = INSERTING.lock();
    let show = |change: &dyn Fn(&mut View)| {
        let mut state = shared.lock().unwrap();
        if state.session == session {
            state.view.phase = "ready".into();
            change(&mut state.view);
            emit(app, &state);
        }
    };
    const SENT: &str = "Text sent to the original field. Review it there.";
    let result = target
        .recv_timeout(Duration::from_secs(2))
        .unwrap_or_else(|_| Err("The original field did not respond.".into()))
        .and_then(|target| {
            native::insert(
                &target,
                text,
                || shared.lock().unwrap().session == session,
                || {
                    // The text is visible; only the clipboard still has to be returned.
                    show(&|view| {
                        view.inserted = true;
                        view.message = SENT.into();
                    });
                    resume_talk(app);
                },
            )
        });
    match result {
        Ok(None) => {}
        Ok(Some(note)) => show(&|view| view.message = format!("{SENT} {note}")),
        Err(error) => show(&|view| {
            view.not_typed = true;
            view.message = format!("Text kept here for manual copy. {error}");
        }),
    }
}

/// Starts the recording for a talk key that has been held since before SONIQ was ready.
fn resume_talk(app: &tauri::AppHandle) {
    let waiting = {
        let mut state = app.state::<Shared>().inner().lock().unwrap();
        state.can_record() && std::mem::take(&mut state.key_waiting)
    };
    if !waiting {
        return;
    }
    if let Err(error) = press(app) {
        fail(app, error);
    }
    // Released on the key's own thread just now: do not leave the microphone open.
    if !app.state::<Shared>().inner().lock().unwrap().key_down {
        talk(app, hotkey::Event::Tapped);
    }
}

fn launch_worker(app: &tauri::AppHandle, download: bool) -> Result<(), String> {
    let shared = app.state::<Shared>();
    let mut state = shared.lock().unwrap();
    if state.recording.is_some() {
        return Err("Stop recording before reloading the engine.".into());
    }
    state.worker_generation += 1;
    state.engine_ready = false;
    if let Some(mut old) = state.worker.take() {
        old.stop();
    }
    state.session += 1;
    state.target = None;
    state.session_dir = None;
    state.preview_pending = false;
    state.view.phase = "loading".into();
    state.view.message = if download {
        "Downloading selected model from Hugging Face…"
    } else {
        "Loading cached model locally…"
    }
    .into();
    emit(app, &state);
    let mut process = worker::Worker::start(app.clone(), state.worker_generation, download)?;
    process.send(
        json!({"command":"load", "id": state.session, "model":state.settings.model,
        "compute_type":state.settings.compute_type,"download":download}),
    )?;
    state.worker = Some(process);
    Ok(())
}

fn start_recording(app: &tauri::AppHandle, external: bool) -> Result<(), String> {
    let shared = app.state::<Shared>();
    let mut state = shared.lock().unwrap();
    if !state.can_record() {
        return Err("Wait until the speech engine is ready.".into());
    }
    state.target = (external && state.settings.auto_insert).then(|| {
        let (found, target) = mpsc::channel();
        std::thread::spawn(move || found.send(native::focused_target()));
        target
    });
    state.session += 1;
    state.view.clear_measurements();
    let session = state.session;
    let capture_root = app
        .path()
        .app_local_data_dir()
        .map_err(|e| e.to_string())?
        .join("captures");
    std::fs::create_dir_all(&capture_root).map_err(|e| e.to_string())?;
    let directory = tempfile::Builder::new()
        .prefix("session-")
        .tempdir_in(capture_root)
        .map_err(|e| e.to_string())?;
    let directory = Arc::new(directory);
    state.session_dir = Some(directory.clone());
    state.preview_pending = false;
    state.view = View {
        phase: "recording".into(),
        message: "Opening your microphone…".into(),
        model_load_seconds: state.view.model_load_seconds,
        ..View::default()
    };
    let (stop, commands) = mpsc::channel();
    state.recording = Some(stop);
    let microphone = state.settings.microphone.clone();
    let live = state.settings.live_preview;
    emit(app, &state);
    let app = app.clone();
    std::thread::spawn(move || {
        // A cancellation during a WAV write must close that file before deleting its directory.
        let path = directory.path().join("capture.wav");
        let result = (|| -> Result<(), String> {
            let (stream, audio, input_name) = capture::start(&microphone)?;
            {
                let shared = app.state::<Shared>();
                let mut state = shared.lock().unwrap();
                if state.session != session || state.view.phase != "recording" {
                    return Ok(());
                }
                state.view.message = format!(
                    "Recording with {input_name}. Stop or release the shortcut to transcribe."
                );
                emit(&app, &state);
            }
            let started = Instant::now();
            let mut last_preview = Instant::now();
            loop {
                // Nobody sees the bar on the lock screen, and the key release never arrives there.
                let locked = native::screen_locked();
                match commands.recv_timeout(Duration::from_millis(100)) {
                    Ok(true) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                        drop(stream);
                        return Ok(());
                    }
                    Ok(false) => break,
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
                let shared = app.state::<Shared>();
                let mut state = shared.lock().unwrap();
                if state.session != session {
                    return Ok(());
                }
                let audio = audio.lock().unwrap();
                if let Some(error) = &audio.error {
                    return Err(error.clone());
                }
                let full = locked
                    || audio.samples.len() >= audio.rate as usize * capture::MAX_SECONDS
                    || started.elapsed() >= Duration::from_secs(capture::MAX_SECONDS as u64);
                let should_preview = live
                    && last_preview.elapsed() >= Duration::from_secs(4)
                    && !state.preview_pending;
                let preview_data = if should_preview {
                    let offset = audio.samples.len().saturating_sub(audio.rate as usize * 12);
                    Some((audio.rate, audio.samples[offset..].to_vec()))
                } else {
                    None
                };
                state.view.level = capture::level(&audio.samples, audio.rate);
                drop(audio);
                state.view.seconds = started.elapsed().as_secs_f64();
                emit(&app, &state);
                if full {
                    break;
                }
                if let Some((rate, samples)) = preview_data {
                    // One in-flight preview at most; snapshots use the last 12 seconds.
                    // Write outside the shared lock so Cancel and the UI stay responsive.
                    drop(state);
                    let preview = path.with_file_name("preview.wav");
                    capture::save(&preview, rate, &samples)?;
                    let mut state = shared.lock().unwrap();
                    if state.session != session {
                        return Ok(());
                    }
                    let request = json!({"command":"preview","id":session,"audio":preview,
                        "language":state.settings.requested_language(),
                        "vad":state.settings.vad,"hotwords":state.settings.terminology});
                    state
                        .worker
                        .as_mut()
                        .ok_or("Speech engine is unavailable")?
                        .send(request)?;
                    state.preview_pending = true;
                    last_preview = Instant::now();
                }
            }
            // Stop/release or the time limit: the user is now waiting for text.
            let stopped_at = Instant::now();
            drop(stream);
            let audio = audio.lock().unwrap();
            if let Some(error) = &audio.error {
                return Err(error.clone());
            }
            if capture::is_silent(&audio.samples, audio.rate) {
                return Err(format!(
                    "No sound from your microphone. Is it muted? In Windows sound settings, check \
                     the volume of {input_name}."
                ));
            }
            capture::save(&path, audio.rate, &audio.samples)?;
            let shared = app.state::<Shared>();
            let mut state = shared.lock().unwrap();
            if state.session != session {
                return Ok(());
            }
            state.recording = None;
            state.view.level = 0.;
            state.stopped_at = Some(stopped_at);
            state.view.phase = "transcribing".into();
            state.view.message = "Transcribing on your computer…".into();
            state.view.seconds = audio.samples.len() as f64 / audio.rate as f64;
            let settings = &state.settings;
            let request = json!({
                "command":"transcribe","id":session,"audio":path,
                "language":settings.requested_language(),
                "vad":settings.vad,"mode":settings.mode,"remove_fillers":settings.remove_fillers,
                "hotwords":settings.terminology});
            state
                .worker
                .as_mut()
                .ok_or("Speech engine unavailable")?
                .send(request)?;
            emit(&app, &state);
            Ok(())
        })();
        if let Err(error) = result {
            let shared = app.state::<Shared>();
            let mut state = shared.lock().unwrap();
            if state.session == session {
                state.recording = None;
                state.session_dir = None;
                state.view.phase = "error".into();
                state.view.message = error;
                emit(&app, &state);
            }
        }
    });
    Ok(())
}

fn stop_recording(app: &tauri::AppHandle) -> Result<(), String> {
    let shared = app.state::<Shared>();
    let state = shared.lock().unwrap();
    if let Some(stop) = &state.recording {
        stop.send(false).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn snapshot(state: tauri::State<Shared>) -> Value {
    let state = state.lock().unwrap();
    json!({"view":state.view,"settings":state.settings})
}

#[tauri::command]
fn microphones() -> Result<Vec<String>, String> {
    capture::devices()
}

// Commands that change the state run off the main thread. There they would reach the windows
// ahead of updates already queued by other threads, and an old "recording" could stay on screen.
#[tauri::command(async)]
fn recording(app: tauri::AppHandle, active: bool, external: Option<bool>) -> Result<(), String> {
    if active {
        // The bar never takes focus, so the app the user was in still has it.
        start_recording(&app, external.unwrap_or(false))
    } else {
        stop_recording(&app)
    }
}

#[tauri::command]
fn open_window(app: tauri::AppHandle) -> Result<(), String> {
    let window = app.get_webview_window("main").ok_or("Window is missing")?;
    window
        .show()
        .and_then(|_| window.unminimize())
        .and_then(|_| window.set_focus())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn quit(app: tauri::AppHandle) {
    app.exit(0);
}

#[tauri::command(async)]
fn cancel(app: tauri::AppHandle) -> Result<(), String> {
    let shared = app.state::<Shared>();
    let mut state = shared.lock().unwrap();
    if !matches!(state.view.phase.as_str(), "recording" | "transcribing") {
        return Ok(());
    }
    if let Some(stop) = state.recording.take() {
        let _ = stop.send(true);
    }
    // The session directory lives until the transcript arrives. A "transcribing"
    // phase without it means native insertion is running: no worker reload needed.
    let inserting = state.view.phase == "transcribing" && state.session_dir.is_none();
    let restart = state.preview_pending || (state.view.phase == "transcribing" && !inserting);
    state.session += 1;
    state.target = None;
    state.view.text.clear();
    state.view.raw_text.clear();
    state.view.partial.clear();
    state.view.clear_measurements();
    state.view.phase = if restart { "loading" } else { "ready" }.into();
    state.view.message = if inserting {
        "Insertion cancelled. Characters already sent stay in the target field; review it."
    } else {
        "Cancelled. Audio and transcript discarded."
    }
    .into();
    let directory = state.session_dir.take();
    emit(&app, &state);
    drop(state);
    if restart {
        launch_worker(&app, false)?;
    }
    drop(directory);
    Ok(())
}

#[tauri::command(async)]
fn reload(app: tauri::AppHandle, download: bool) -> Result<(), String> {
    launch_worker(&app, download)
}

#[tauri::command(async)]
fn save_settings(app: tauri::AppHandle, settings: Settings) -> Result<(), String> {
    settings.validate()?;
    let path = app
        .path()
        .app_config_dir()
        .map_err(|e| e.to_string())?
        .join("settings.json");
    let shared = app.state::<Shared>();
    // Changing the talk key must not happen under the lock: its callback takes it too.
    let (old_shortcut, caps_lock_active) = {
        let state = shared.lock().unwrap();
        if !["ready", "error"].contains(&state.view.phase.as_str()) {
            return Err(
                "Finish the current recording or model load before changing settings.".into(),
            );
        }
        (state.settings.shortcut.clone(), state.talk_key.is_some())
    };
    let active = if settings.shortcut == CAPS_LOCK {
        caps_lock_active
    } else {
        app.global_shortcut()
            .is_registered(settings.shortcut.as_str())
    };
    if !active {
        register_shortcut(&app, &settings.shortcut)?;
    }
    if let Err(error) = settings.save(&path) {
        if !active {
            unregister_shortcut(&app, &settings.shortcut);
        }
        return Err(error);
    }
    // When the new spelling was already active, both name the same key.
    if !active && old_shortcut != settings.shortcut {
        unregister_shortcut(&app, &old_shortcut);
    }
    let mut state = shared.lock().unwrap();
    let reload = settings.model != state.settings.model
        || settings.compute_type != state.settings.compute_type
        || state.worker.is_none();
    state.settings = settings;
    // The bar may have been switched on or off.
    emit(&app, &state);
    drop(state);
    if reload {
        launch_worker(&app, false)?;
    }
    Ok(())
}

#[tauri::command(async)]
fn copy_text(app: tauri::AppHandle, original: bool) -> Result<(), String> {
    let text = {
        let state = app.state::<Shared>().inner().lock().unwrap();
        if original {
            state.view.raw_text.clone()
        } else {
            state.view.text.clone()
        }
    };
    native::copy(&text)
}

fn press(app: &tauri::AppHandle) -> Result<(), String> {
    let shared = app.state::<Shared>();
    let before = {
        let mut state = shared.lock().unwrap();
        if !state.can_record() {
            state.key_waiting = state.view.phase == "transcribing";
            return Ok(());
        }
        state.view.clone()
    };
    start_recording(app, true)?;
    let mut state = shared.lock().unwrap();
    state.key_press = Some((state.session, before));
    Ok(())
}

fn talk(app: &tauri::AppHandle, event: hotkey::Event) {
    let shared = app.state::<Shared>();
    let result = match event {
        hotkey::Event::Pressed => {
            shared.lock().unwrap().key_down = true;
            press(app)
        }
        hotkey::Event::Released => {
            {
                let mut state = shared.lock().unwrap();
                state.key_down = false;
                state.key_waiting = false;
            }
            stop_recording(app)
        }
        hotkey::Event::Tapped => {
            // An ordinary Caps Lock tap: drop the recording this press opened, no other.
            let mut state = shared.lock().unwrap();
            state.key_down = false;
            state.key_waiting = false;
            let Some((session, before)) = state.key_press.take() else {
                return;
            };
            // "error": the microphone may have failed already, which a tap need not report.
            let recording = ["recording", "error"].contains(&state.view.phase.as_str());
            if session != state.session || !recording || !state.engine_ready {
                return;
            }
            if let Some(stop) = state.recording.take() {
                let _ = stop.send(true);
            }
            state.session += 1;
            state.target = None;
            state.view = before.after_tap();
            let directory = state.session_dir.take();
            emit(app, &state);
            drop(state);
            drop(directory);
            Ok(())
        }
    };
    if let Err(error) = result {
        fail(app, error);
    }
}

fn register_shortcut(app: &tauri::AppHandle, shortcut: &str) -> Result<(), String> {
    if shortcut == CAPS_LOCK {
        let handle = app.clone();
        let listener = hotkey::listen(move |event| talk(&handle, event))?;
        app.state::<Shared>().lock().unwrap().talk_key = Some(listener);
        return Ok(());
    }
    app.global_shortcut()
        .on_shortcut(shortcut, |app, _, event| {
            talk(
                app,
                if event.state == ShortcutState::Pressed {
                    hotkey::Event::Pressed
                } else {
                    hotkey::Event::Released
                },
            );
        })
        .map_err(|e| format!("Shortcut could not be registered: {e}"))
}

fn unregister_shortcut(app: &tauri::AppHandle, shortcut: &str) {
    if shortcut == CAPS_LOCK {
        let listener = app.state::<Shared>().lock().unwrap().talk_key.take();
        drop(listener);
    } else {
        let _ = app.global_shortcut().unregister(shortcut);
    }
}

fn main() {
    let _instance = match native::single_instance() {
        Ok(Some(handle)) => handle,
        Ok(None) => return,
        Err(error) => {
            eprintln!("Cannot initialize desktop instance: {error}");
            return;
        }
    };
    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .on_window_event(|window, event| {
            let tauri::WindowEvent::CloseRequested { api, .. } = event else {
                return;
            };
            if window.label() != "main" {
                return;
            }
            // With the bar on screen SONIQ keeps working; Quit in the window ends it.
            // Without the bar nothing visible would be left, so closing quits.
            let app = window.app_handle();
            if app.state::<Shared>().lock().unwrap().settings.show_bar {
                api.prevent_close();
                // A second start shows the window without Tauri knowing; hide() alone would
                // then do nothing.
                let _ = window.show().and_then(|()| window.hide());
            } else {
                app.exit(0);
            }
        })
        .setup(|app| {
            // The named mutex prevents deleting another live instance's audio.
            let root = app.path().app_local_data_dir()?.join("captures");
            std::fs::create_dir_all(&root)?;
            let root = root.canonicalize()?;
            for entry in std::fs::read_dir(&root)?.flatten() {
                if entry.file_name().to_string_lossy().starts_with("session-")
                    && entry
                        .file_type()
                        .map(|kind| kind.is_dir() && !kind.is_symlink())
                        .unwrap_or(false)
                {
                    if let Ok(path) = entry.path().canonicalize() {
                        if path.parent() == Some(root.as_path()) {
                            let _ = std::fs::remove_dir_all(path);
                        }
                    }
                }
            }
            let path = app.path().app_config_dir()?.join("settings.json");
            let (settings, error) = match Settings::read(&path) {
                Ok(settings) => (settings, None),
                Err(error) => (Settings::default(), Some(error)),
            };
            let shared: Shared = Arc::new(Mutex::new(Runtime {
                settings: settings.clone(),
                view: View::default(),
                worker: None,
                recording: None,
                session: 0,
                target: None,
                talk_key: None,
                key_press: None,
                key_down: false,
                key_waiting: false,
                engine_ready: false,
                session_dir: None,
                preview_pending: false,
                worker_generation: 0,
                stopped_at: None,
            }));
            app.manage(shared);
            // Configured WebViews can execute IPC while they are being created.
            // Register the complete runtime first so their initial snapshot is valid.
            for config in &app.config().app.windows {
                tauri::WebviewWindowBuilder::from_config(app.handle(), config)?.build()?;
            }
            let handle = app.handle().clone();
            let shortcut_error = register_shortcut(&handle, &settings.shortcut).err();
            if let Some(error) = error.or(shortcut_error) {
                fail(&handle, error);
            } else {
                let handle = handle.clone();
                std::thread::spawn(move || {
                    if let Err(error) = launch_worker(&handle, false) {
                        fail(&handle, error);
                    }
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            snapshot,
            microphones,
            recording,
            cancel,
            reload,
            save_settings,
            copy_text,
            open_window,
            quit
        ])
        .build(tauri::generate_context!())
        .expect("Could not initialize SONIQ")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                let shared = app.state::<Shared>();
                let mut state = shared.lock().unwrap();
                // The process may end without destructors; a held Caps Lock must not stick.
                drop(state.talk_key.take());
                if let Some(stop) = state.recording.take() {
                    let _ = stop.send(true);
                }
                if let Some(mut worker) = state.worker.take() {
                    worker.stop();
                }
                state.session += 1; // Stops an insertion that has not sent its text yet.
                drop(state);
                let deadline = Instant::now() + Duration::from_secs(2);
                while INSERTING.try_lock().is_err() && Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tap_keeps_the_previous_transcript_but_not_its_announcement() {
        let typed = View {
            phase: "ready".into(),
            text: "kal milte hain".into(),
            inserted: true,
            inference_seconds: Some(0.8),
            ..View::default()
        };
        let after = typed.after_tap();
        assert_eq!(after.text, "kal milte hain");
        assert_eq!(after.inference_seconds, Some(0.8));
        assert!(!after.inserted);
        // Without text, a measured time would announce "No speech heard" again.
        let silent = View {
            inference_seconds: Some(0.2),
            ..View::default()
        };
        assert_eq!(silent.after_tap().inference_seconds, None);
    }
}
