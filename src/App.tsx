import { useEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { weightsFor } from "../web/models";

export type Settings = {
  model: string;
  compute_type: string;
  language: string;
  microphone: string;
  shortcut: string;
  mode: string;
  remove_fillers: boolean;
  auto_insert: boolean;
  show_bar: boolean;
  vad: boolean;
  live_preview: boolean;
  terminology: string;
};
// True only in the browser demo build (vite.web.config.ts), which offers the
// parts of the app that a web page can really do.
const web = import.meta.env.MODE === "web";
const languages: Record<string, string> = web
  ? { en: "English", hi: "Hindi", hinglish: "Hinglish" }
  : {
      hinglish: "English, Hindi and Hinglish",
      en: "English only",
      hi: "Hindi",
      auto: "Other languages · auto-detect",
    };
const models: Record<string, string> = web
  ? { fast: "Fast", accurate: "Accurate" }
  : {
      tiny: "Tiny · lighter",
      base: "Base · balanced",
      small: "Small · larger",
      "hinglish-swift": "Swift · fast",
      "hinglish-apex": "Apex · more accurate, slower",
      "hinglish-prime": "Prime · 3.1 GB",
    };
// Windows app: general Whisper writes Hindi in its own script, so Hindi and Hinglish
// offer only the models that write English letters. The Rust settings enforce the same.
const fits = (model: string, language: string) =>
  web || model.startsWith("hinglish-") === (language === "hi" || language === "hinglish");
export type View = {
  phase: "loading" | "ready" | "recording" | "transcribing" | "error";
  message: string;
  text: string;
  raw_text: string;
  partial: string;
  seconds: number;
  inference_seconds: number | null;
  latency_seconds: number | null;
  model_load_seconds: number | null;
  inserted: boolean;
  // Windows app only: typing into the other app was tried and failed.
  not_typed?: boolean;
  // Windows app only: measured microphone loudness while recording, 0 to 1.
  level?: number;
  // Browser demo only: share of the model downloaded so far, 0 to 1.
  progress?: number;
};

// Measured by the engine for this transcript; nothing is estimated here.
function transcriptMetrics(view: View, text: string): string[] {
  if (view.inference_seconds === null) return [];
  const words = text.split(/\s+/).filter(Boolean).length;
  return [
    `${view.seconds.toFixed(1)} s audio`,
    view.latency_seconds === null
      ? null
      : `ready ${view.latency_seconds.toFixed(1)} s after stop`,
    `${view.inference_seconds.toFixed(2)} s recognition`,
    view.inference_seconds > 0
      ? `${(view.seconds / view.inference_seconds).toFixed(1)}× real time`
      : null,
    `${words} ${words === 1 ? "word" : "words"}`,
  ].filter((item): item is string => item !== null);
}

const initialView: View = {
  phase: "loading",
  message: "Connecting to the local speech engine…",
  text: "",
  raw_text: "",
  partial: "",
  seconds: 0,
  inference_seconds: null,
  latency_seconds: null,
  model_load_seconds: null,
  inserted: false,
};

export function useEngine() {
  const [view, setView] = useState(initialView);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    if (!isTauri()) {
      setError(
        "Open SONIQ in its Windows desktop app to use the microphone and local speech engine.",
      );
      return;
    }
    let disposed = false;
    let receivedEvent = false;
    let unsubscribe: (() => void) | undefined;
    // Subscribe before taking a snapshot so startup events are not missed.
    void (async () => {
      try {
        unsubscribe = await listen<View>("state", (event) => {
          if (!disposed) {
            receivedEvent = true;
            setView(event.payload);
          }
        });
        if (disposed) {
          unsubscribe();
          return;
        }
        const result = await invoke<{ view: View; settings: Settings }>(
          "snapshot",
        );
        if (!disposed) {
          if (!receivedEvent) setView(result.view);
          setSettings(result.settings);
        }
      } catch (cause) {
        if (!disposed)
          setError(`Could not connect to the desktop engine: ${String(cause)}`);
      }
    })();
    return () => {
      disposed = true;
      unsubscribe?.();
    };
  }, []);
  return { view, settings, setSettings, error, setError };
}

function Mic({ size = 22 }: { size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.7"
      aria-hidden="true"
    >
      <rect x="8" y="2" width="8" height="13" rx="4" />
      <path d="M5 10v2a7 7 0 0 0 14 0v-2M12 19v3m-4 0h8" />
    </svg>
  );
}

const BARS = 72;

// The ring around the microphone. The browser demo sends real input levels while
// recording; the desktop engine does not, so there the ring only shows the state.
function VoiceRing({ live }: { live: boolean }) {
  const ring = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!web) return;
    let stop: (() => void) | undefined;
    let gone = false;
    void listen<number[]>("levels", ({ payload }) => {
      const bars = ring.current?.children;
      if (!bars) return;
      for (let i = 0; i < bars.length; i++) {
        // Mirror the spectrum so the ring is symmetrical.
        const half = Math.min(i, BARS - i) / (BARS / 2);
        const level = payload[Math.floor(half * (payload.length - 1))] ?? 0;
        (bars[i] as HTMLElement).style.setProperty("--level", level.toFixed(3));
      }
    }).then((unlisten) => {
      if (gone) unlisten();
      else stop = unlisten;
    });
    return () => {
      gone = true;
      stop?.();
    };
  }, []);
  return (
    <div className={`voice-ring ${web && live ? "measured" : ""}`} ref={ring} aria-hidden="true">
      {Array.from({ length: BARS }, (_, i) => (
        <i key={i} style={{ "--i": i } as React.CSSProperties} />
      ))}
    </div>
  );
}

// Two drifting waves form the lower edge of the stage.
function Waves() {
  const wave = "M0 40 Q150 0 300 40 T600 40 T900 40 T1200 40 T1500 40 T1800 40 T2100 40 T2400 40 V90 H0Z";
  return (
    <svg className="waves" viewBox="0 0 1200 80" preserveAspectRatio="none" aria-hidden="true">
      <path className="wave-back" d={wave} />
      <path className="wave-front" d={wave} />
    </svg>
  );
}

/** The talk key as printed on a keyboard. */
export const keyName = (shortcut = "CapsLock") =>
  shortcut === "CapsLock" ? "Caps Lock" : shortcut;

export function App() {
  const { view, settings: saved, setSettings, error, setError } = useEngine();
  const [page, setPage] = useState<"dictation" | "settings">("dictation");
  const [draft, setDraft] = useState<Settings | null>(null);
  const settings = page === "settings" ? draft ?? saved : saved;
  const [devices, setDevices] = useState<string[]>([]);
  const [original, setOriginal] = useState(false);
  const [notice, setNotice] = useState("");
  const [pending, setPending] = useState(false);
  const busy =
    view.phase === "recording" ||
    view.phase === "transcribing" ||
    view.phase === "loading";

  async function action(command: string, args?: Record<string, unknown>) {
    setError("");
    setNotice("");
    setPending(true);
    try {
      await invoke(command, args);
      if (command === "copy_text") setNotice("Copied to clipboard.");
    } catch (cause) {
      setError(String(cause));
    } finally {
      setPending(false);
    }
  }
  useEffect(() => {
    if (!isTauri()) return;
    let disposed = false;
    function refresh() {
      void invoke<string[]>("microphones")
        .then((result) => {
          if (!disposed) setDevices(result);
        })
        .catch((cause) => {
          if (!disposed) setError(String(cause));
        });
    }
    refresh();
    window.addEventListener("focus", refresh);
    return () => {
      disposed = true;
      window.removeEventListener("focus", refresh);
    };
  }, [page]);
  useEffect(() => {
    function cancel(event: KeyboardEvent) {
      if (
        event.key === "Escape" &&
        (view.phase === "recording" || view.phase === "transcribing")
      ) {
        void invoke("cancel").catch((cause) => setError(String(cause)));
      }
    }
    window.addEventListener("keydown", cancel);
    return () => window.removeEventListener("keydown", cancel);
  }, [view.phase, setError]);

  async function save(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!settings) return;
    setPending(true);
    setError("");
    setNotice("");
    try {
      await invoke("save_settings", { settings });
      setSettings(settings);
      setDraft(null);
      setNotice("Preferences saved on this device.");
    } catch (cause) {
      setError(String(cause));
    } finally {
      setPending(false);
    }
  }
  function setting<K extends keyof Settings>(key: K, value: Settings[K]) {
    if (settings) setDraft({ ...settings, [key]: value });
  }
  function chooseLanguage(language: string) {
    if (!settings || !saved) return;
    const model = [settings.model, saved.model, "small", "hinglish-swift"]
      .find((code) => fits(code, language))!;
    setDraft({ ...settings, language, model });
  }
  // Demo only: the home screen switches language and model without opening Preferences.
  async function choose(change: Partial<Settings>) {
    if (!saved) return;
    const next = { ...saved, ...change };
    if (next.language === saved.language && next.model === saved.model) return;
    setSettings(next);
    setDraft(null);
    await action("save_settings", { settings: next });
  }
  const transcript = original ? view.raw_text : view.text;
  const active = view.phase === "recording";
  const metrics = active ? [] : transcriptMetrics(view, transcript);

  return (
    <div className={`app-shell phase-${view.phase}`}>
      <header className="masthead">
        <a
          className="brand"
          href="#"
          onClick={(event) => {
            event.preventDefault();
            setPage("dictation");
          }}
        >
          <span className="brand-mark">
            <Mic size={20} />
          </span>
          SONIQ
        </a>
        <nav className={`on-${page}`} aria-label="Main navigation">
          <button
            className="nav-item"
            aria-current={page === "dictation" ? "page" : undefined}
            onClick={() => setPage("dictation")}
          >
            Dictation
          </button>
          <button
            className="nav-item"
            aria-current={page === "settings" ? "page" : undefined}
            onClick={() => setPage("settings")}
          >
            Preferences
          </button>
        </nav>
        <span className="local-badge">
          <span className="status-dot" />
          {web ? "Runs in this tab" : "Runs on this PC"}
          {web ? null : (
            <button className="quit-button" onClick={() => void action("quit")}>
              Quit SONIQ
            </button>
          )}
        </span>
      </header>
      {web ? (
        <div className="demo-banner">
          <span>
            Live browser demo. In the Windows app, hold Caps Lock and speak into
            WhatsApp, ChatGPT or any other text box.
          </span>
          <span className="demo-links">
            <a href="https://github.com/MuditTandon20/SONIQ/releases/latest">
              Download for Windows
            </a>
            <a href="https://github.com/MuditTandon20/SONIQ">Source code</a>
          </span>
        </div>
      ) : null}
      <main key={page}>
        {error || notice ? (
          <div className="alerts">
            {error ? (
              <div className="alert error" role="alert">
                {error}
              </div>
            ) : null}
            {notice ? (
              <div className="alert" role="status">
                {notice}
              </div>
            ) : null}
          </div>
        ) : null}
        {page === "dictation" ? (
          <>
            <section className="stage" aria-label="Voice recording">
              <div className="stage-inner">
                <div className="stage-copy">
                  {web ? null : (
                    <span className="engine-name">
                      {settings ? models[settings.model] ?? settings.model : "…"}
                    </span>
                  )}
                  <h1 key={view.phase}>
                    {active
                      ? "Listening to you…"
                      : view.phase === "transcribing"
                        ? "Finding your words…"
                        : view.phase === "loading"
                          ? "Getting ready…"
                          : view.phase === "error"
                            ? web ? "Speak. It types. Nothing leaves." : "Let’s reconnect."
                            : transcript
                              ? "Got it. Say more?"
                              : "Ready when you are."}
                  </h1>
                  <p className="engine-message" role="status">
                    {view.message}
                  </p>
                  {web && settings ? (
                    <div className="language-picker" role="group" aria-label="Language you will speak">
                      {Object.entries(languages).map(([code, label]) => (
                        <button
                          key={code}
                          aria-pressed={settings.language === code}
                          disabled={pending || (view.phase !== "ready" && view.phase !== "error")}
                          onClick={() => void choose({ language: code })}
                        >
                          {label}
                        </button>
                      ))}
                    </div>
                  ) : null}
                  {web && settings ? (
                    <div className="language-picker" role="group" aria-label="Speech model">
                      {Object.entries(models).map(([code, label]) => (
                        <button
                          key={code}
                          aria-pressed={settings.model === code}
                          disabled={pending || (view.phase !== "ready" && view.phase !== "error")}
                          onClick={() => void choose({ model: code })}
                        >
                          {label} · {weightsFor(code, settings.language).megabytes} MB
                        </button>
                      ))}
                    </div>
                  ) : null}
                  <div className="stage-actions">
                    {active ? (
                      <>
                        <span className="record-clock">
                          <span className="status-dot active" />
                          {view.seconds.toFixed(1)}s / 120s
                        </span>
                        <button
                          className="text-button"
                          onClick={() => void action("cancel")}
                        >
                          Cancel
                        </button>
                      </>
                    ) : null}
                    {view.phase === "transcribing" ? (
                      <button
                        className="text-button"
                        onClick={() => void action("cancel")}
                      >
                        Cancel transcription
                      </button>
                    ) : null}
                    {web && (view.phase === "error" || view.phase === "ready") ? (
                      <button
                        className="button"
                        disabled={pending}
                        onClick={() =>
                          // The clip is English speech.
                          void choose({ language: "en" }).then(() => action("sample"))
                        }
                      >
                        {settings?.language === "en" ? "Transcribe a sample clip" : "Try the English sample"}
                      </button>
                    ) : null}
                    {view.phase === "error" ? (
                      <>
                        {web ? null : (
                          <button
                            className="button"
                            disabled={pending}
                            onClick={() =>
                              void action("reload", { download: false })
                            }
                          >
                            Reload engine
                          </button>
                        )}
                        <button
                          className="button secondary"
                          disabled={pending}
                          onClick={() =>
                            void action("reload", { download: true })
                          }
                        >
                          {web ? "Load model to use my mic" : "Download selected model"}
                        </button>
                      </>
                    ) : null}
                  </div>
                  <p className="stage-note">
                    {web ? (
                      "Sample: John F. Kennedy’s 1961 inaugural address, 11 seconds, public domain."
                    ) : (
                      <>
                        In any app, click where you want the text, hold{" "}
                        <kbd>{keyName(settings?.shortcut)}</kbd>, speak, and
                        release.
                      </>
                    )}
                  </p>
                </div>
                <div className="orb">
                  <VoiceRing live={active} />
                  <span className="ripple" aria-hidden="true" />
                  <span className="ripple late" aria-hidden="true" />
                  {view.phase === "loading" ? (
                    <svg className={`load-ring ${view.progress ? "" : "unknown"}`} viewBox="0 0 100 100" aria-hidden="true">
                      <circle cx="50" cy="50" r="47" pathLength="1" style={{ strokeDashoffset: 1 - (view.progress || 0.25) }} />
                    </svg>
                  ) : null}
                  <button
                    className={`mic-button ${active ? "recording" : ""}`}
                    aria-label={active ? "Stop recording" : "Start recording"}
                    disabled={pending || (!active && view.phase !== "ready")}
                    onClick={() => void action("recording", { active: !active })}
                  >
                    {active ? <span className="stop-icon" /> : <Mic size={46} />}
                  </button>
                </div>
              </div>
              <Waves />
            </section>
            <div className="content dictation-grid">
              <section className="transcript-card" aria-label="Transcript preview">
                <div className="transcript-header">
                  <h2>Your words</h2>
                  <div className="transcript-tools">
                    <button
                      className={`tab-button ${!original ? "chosen" : ""}`}
                      aria-pressed={!original}
                      onClick={() => setOriginal(false)}
                    >
                      Transcript
                    </button>
                    <button
                      className={`tab-button ${original ? "chosen" : ""}`}
                      aria-pressed={original}
                      onClick={() => setOriginal(true)}
                    >
                      Original
                    </button>
                    <button
                      className="button small secondary"
                      disabled={!transcript || pending}
                      onClick={() => {
                        void action("copy_text", { original });
                      }}
                    >
                      Copy
                    </button>
                  </div>
                </div>
                {view.partial && active ? (
                  <div className="partial">
                    <span>Live preview · may change</span>
                    <p>{view.partial}</p>
                  </div>
                ) : transcript ? (
                  <div className="transcript-text" tabIndex={0} key={transcript}>
                    {transcript.split(/(\s+)/).map((part, i) =>
                      part.trim() ? (
                        <span
                          className="word"
                          key={i}
                          style={{ animationDelay: `${Math.min(i * 28, 1600)}ms` }}
                        >
                          {part}
                        </span>
                      ) : (
                        part
                      ),
                    )}
                  </div>
                ) : active || view.phase === "transcribing" ? (
                  <div className="placeholder-lines" aria-hidden="true">
                    <i /><i /><i />
                  </div>
                ) : (
                  <div className="empty-transcript">
                    <p>Your transcript will appear here.</p>
                    <small>Kept for this session only. No saved history.</small>
                  </div>
                )}
                {metrics.length ? (
                  <ul className="metrics" aria-label="Transcript measurements">
                    {metrics.map((item, i) => (
                      <li key={item} style={{ animationDelay: `${500 + i * 90}ms` }}>{item}</li>
                    ))}
                  </ul>
                ) : null}
                <div className="transcript-footer">
                  <span>
                    {view.inserted
                      ? "✓ Inserted into original field"
                      : "No audio uploads. No account. No transcript history."}
                  </span>
                  {metrics.length || web ? null : (
                    <span>Hindi / Hinglish · experimental</span>
                  )}
                </div>
              </section>
              <aside className="session-panel" aria-label="Current dictation setup">
                <h2>Session settings</h2>
                <dl className="setup-list">
                  <div><dt>Speech model</dt><dd>{settings ? models[settings.model] ?? settings.model : "Connecting…"}</dd></div>
                  <div><dt>Language</dt><dd>{settings ? languages[settings.language] : "—"}</dd></div>
                  <div><dt>Writing mode</dt><dd className="mode">{settings?.mode ?? "—"}</dd></div>
                  <div><dt>{web ? "Download and load" : "Model load"}</dt><dd>{view.model_load_seconds === null ? "—" : `${view.model_load_seconds.toFixed(1)} s`}</dd></div>
                  {web ? null : <div><dt>Auto insertion</dt><dd>{settings ? settings.auto_insert ? "On" : "Off · manual copy" : "—"}</dd></div>}
                  <div><dt>Microphone</dt><dd>{settings ? settings.microphone || (web ? "Browser default" : "Windows default") : "Connecting…"}</dd></div>
                </dl>
                <button className="button secondary setup-button" disabled={!settings} onClick={() => setPage("settings")}>Adjust preferences</button>
              </aside>
            </div>
          </>
        ) : settings ? (
          <div className="content">
            <div className="page-heading">
              <h1>Preferences</h1>
              <p>
                {web
                  ? "Choose the model and language. The Windows app adds microphones, shortcuts, clean-up and automatic typing."
                  : "Choose how this computer listens, transcribes and inserts text."}
              </p>
            </div>
            <form
              className="settings-card"
              onSubmit={(event) => void save(event)}
            >
              <div className="settings-heading">
                <h2>Recognition</h2>
                <p>Choose the balance that works for your laptop.</p>
              </div>
              <div className="settings-grid">
                <label>
                  Speech model
                  <select
                    value={settings.model}
                    onChange={(e) => setting("model", e.target.value)}
                  >
                    {Object.entries(models).filter(([code]) => fits(code, settings.language)).map(([code, label]) => (
                      <option value={code} key={code}>{label}</option>
                    ))}
                  </select>
                  {web ? (
                    <small>Accurate downloads 252 MB for English, or 606 MB for
                      Hindi and Hinglish, which also needs WebGPU graphics.</small>
                  ) : null}
                  {settings.model === "hinglish-swift" ? (
                    <small>An 81 MB download. Fast, but expect to correct some
                      words.</small>
                  ) : null}
                  {settings.model === "hinglish-apex" ? (
                    <small>An 819 MB download. Makes about half as many mistakes
                      in Hindi and Hinglish, but takes several seconds for each
                      sentence.</small>
                  ) : null}
                  {settings.model === "hinglish-prime" ? (
                    <small>A 3.1 GB download that needs about 3.5 GB of free
                      memory, and on a mid-range laptop it takes about as long as
                      you spoke.</small>
                  ) : null}
                </label>
                <label>
                  Language
                  <select
                    value={settings.language}
                    onChange={(e) => chooseLanguage(e.target.value)}
                  >
                    {Object.entries(languages).map(([code, label]) => (
                      <option value={code} key={code}>{label}</option>
                    ))}
                  </select>
                  <small>{settings.language === "auto"
                    ? "Auto-detect writes Hindi in its own script. Choose Hindi or Hinglish for English letters."
                    : settings.language !== "en"
                    ? "Writes what you say in English letters, for example “kal meeting hai”."
                    : "Select a language when you know what you’ll speak."}</small>
                </label>
                {web ? null : <>
                <label>
                  Microphone preference
                  <select
                    value={settings.microphone}
                    onChange={(e) => setting("microphone", e.target.value)}
                  >
                    <option value="">Automatic · Windows input</option>
                    {settings.microphone && !devices.includes(settings.microphone) ? (
                      <option value={settings.microphone}>
                        {settings.microphone} · not listed; automatic fallback
                      </option>
                    ) : null}
                    {[...new Set(devices)].map((name) => (
                      <option key={name} value={name}>
                        {name}
                      </option>
                    ))}
                  </select>
                  <small>
                    Uses your preferred microphone when available, otherwise the
                    Windows input. Each recording checks again automatically.
                  </small>
                </label>
                <label>
                  CPU precision
                  <select
                    value={settings.compute_type}
                    onChange={(e) => setting("compute_type", e.target.value)}
                  >
                    <option value="int8">INT8</option>
                    <option value="float32">Float32</option>
                  </select>
                </label>
                <label>
                  Hold-to-talk key
                  <input
                    list="talk-keys"
                    value={settings.shortcut}
                    maxLength={80}
                    onChange={(e) => setting("shortcut", e.target.value)}
                    spellCheck={false}
                  />
                  <datalist id="talk-keys">
                    <option value="CapsLock" />
                    <option value="Ctrl+Space" />
                  </datalist>
                  <small>Hold it in any app and speak. A quick tap of Caps Lock
                    still switches capitals.</small>
                </label>
                <label>
                  Writing style
                  <select
                    value={settings.mode}
                    onChange={(e) => setting("mode", e.target.value)}
                  >
                    <option value="verbatim">
                      Verbatim · preserve everything
                    </option>
                    <option value="clean">Clean · tidy whitespace</option>
                    <option value="paragraphs">
                      Paragraphs · break at sentences
                    </option>
                  </select>
                </label>
                </>}
              </div>
              {web ? null : <>
              <label className="vocabulary-label">
                Custom terminology
                <textarea
                  value={settings.terminology}
                  maxLength={2000}
                  rows={2}
                  placeholder="Names and technical terms, separated by commas"
                  onChange={(e) => setting("terminology", e.target.value)}
                />
                <small>
                  Hints for recognition, not forced replacements. Always review
                  names and identifiers.
                </small>
              </label>
              <div className="settings-heading divided">
                <h2>Control & privacy</h2>
                <p>Everything below is processed on this device.</p>
              </div>
              <label className="check-row">
                <input
                  type="checkbox"
                  checked={settings.auto_insert}
                  onChange={(e) => setting("auto_insert", e.target.checked)}
                />
                <span>
                  <strong>Type into the app I am using</strong>
                  <small>
                    Puts the text where your cursor was when you started to
                    speak. Password fields are refused, and Enter is never pressed.
                  </small>
                </span>
              </label>
              <label className="check-row">
                <input
                  type="checkbox"
                  checked={settings.show_bar}
                  onChange={(e) => setting("show_bar", e.target.checked)}
                />
                <span>
                  <strong>Keep the small bar on screen</strong>
                  <small>
                    With the bar on, closing this window leaves SONIQ ready in
                    the background. Use Quit SONIQ to stop it.
                  </small>
                </span>
              </label>
              <label className="check-row">
                <input
                  type="checkbox"
                  checked={settings.vad}
                  onChange={(e) => setting("vad", e.target.checked)}
                />
                <span>
                  <strong>Filter silence</strong>
                  <small>
                    Local Silero voice activity detection. Review quiet speech
                    for omissions.
                  </small>
                </span>
              </label>
              <label className="check-row">
                <input
                  type="checkbox"
                  checked={settings.live_preview}
                  onChange={(e) => setting("live_preview", e.target.checked)}
                />
                <span>
                  <strong>Experimental live preview</strong>
                  <small>
                    Refreshes a rolling preview about every 4 seconds. May
                    increase final transcription latency.
                  </small>
                </span>
              </label>
              <label className="check-row">
                <input
                  type="checkbox"
                  checked={settings.remove_fillers}
                  disabled={settings.mode === "verbatim"}
                  onChange={(e) => setting("remove_fillers", e.target.checked)}
                />
                <span>
                  <strong>Remove “um” and “uh”</strong>
                  <small>
                    Only in cleanup modes. Original remains available; technical
                    and digit-bearing text is preserved.
                  </small>
                </span>
              </label>
              </>}
              <div className="settings-actions">
                <button className="button" disabled={pending || busy}>
                  {draft ? "Save changes" : "Save preferences"}
                </button>
                {web ? null : <>
                <button
                  type="button"
                  className="button secondary"
                  disabled={busy || pending || !!draft}
                  onClick={() => void action("reload", { download: true })}
                >
                  Download saved model
                </button>
                <button
                  type="button"
                  className="text-button"
                  disabled={pending}
                  onClick={() =>
                    void invoke<string[]>("microphones")
                      .then(setDevices)
                      .catch((e) => setError(String(e)))
                  }
                >
                  Refresh inputs
                </button>
                </>}
              </div>
              <p className="settings-note">
                Model downloads contact Hugging Face and can be large. Audio and
                transcripts are never sent. {web
                  ? "Preferences last until you close this tab."
                  : "Preferences are stored locally; temporary capture files are deleted after processing."}
              </p>
            </form>
          </div>
        ) : (
          <p className="content">Loading preferences…</p>
        )}
      </main>
    </div>
  );
}
