import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { keyName, useEngine, type Settings, type View } from "./App";

type Run = (command: string, args?: Record<string, unknown>) => Promise<boolean>;
type Notice = {
  kind: "done" | "copy" | "plain" | "failed";
  text: string;
  milliseconds: number;
};
const TYPED: Notice = { kind: "done", text: "Typed", milliseconds: 1400 };
const COPIED: Notice = { kind: "done", text: "Copied", milliseconds: 1400 };
const NOT_TYPED: Notice = { kind: "copy", text: "Not typed. Click to copy", milliseconds: 6000 };
const SILENT: Notice = { kind: "plain", text: "No speech heard", milliseconds: 2500 };

function outcome(view: View): Notice | null {
  if (view.inserted) return TYPED;
  if (view.not_typed) return NOT_TYPED;
  // A cancelled dictation has no recognition time; one without speech does.
  if (!view.text && view.inference_seconds !== null) return SILENT;
  return null;
}

const glyphs = {
  mic: <><rect x="8" y="2" width="8" height="12" rx="4" /><path d="M5 11a7 7 0 0 0 14 0M12 18v4" /></>,
  cross: <path d="M6 6l12 12M18 6L6 18" />,
  tick: <path d="M5 13l5 5L19 7" />,
  copy: <><rect x="9" y="9" width="11" height="11" rx="2.5" /><path d="M5 15V6.5A2.5 2.5 0 0 1 7.5 4H15" /></>,
  open: <><rect x="3" y="4" width="18" height="16" rx="3" /><path d="M3 9h18" /></>,
  alert: <><circle cx="12" cy="12" r="9" /><path d="M12 7.5v5M12 16.2v.1" /></>,
};
function Glyph({ name }: { name: keyof typeof glyphs }) {
  return (
    <svg
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2.2"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {glyphs[name]}
    </svg>
  );
}

const BARS = 25;

// The last BARS measured levels, newest on the right. Without measurements it stays flat.
function Waveform({ view }: { view: View }) {
  const [levels, setLevels] = useState(() => Array<number>(BARS).fill(0));
  useEffect(() => {
    setLevels((old) => [...old.slice(1), view.level ?? 0]);
  }, [view]);
  return (
    <span className="bar-wave" aria-hidden="true">
      {levels.map((level, i) => (
        <i key={i} style={{ transform: `scaleY(${Math.max(0.12, level).toFixed(3)})` }} />
      ))}
    </span>
  );
}

function Cancel({ run }: { run: Run }) {
  return (
    <button className="bar-cancel" aria-label="Cancel" title="Cancel" onClick={() => void run("cancel")}>
      <Glyph name="cross" />
    </button>
  );
}

function Recording({ view, run }: { view: View; run: Run }) {
  const seconds = Math.floor(view.seconds);
  return (
    <div className="bar-pill bar-wide">
      <Cancel run={run} />
      <button
        className="bar-stop"
        aria-label="Stop and type"
        title="Stop and type"
        onClick={() => void run("recording", { active: false, external: true })}
      >
        <Waveform view={view} />
        <span className="bar-time">
          {Math.floor(seconds / 60)}:{String(seconds % 60).padStart(2, "0")}
        </span>
        <span className="bar-square" />
      </button>
    </div>
  );
}

function Working({ label, run }: { label: string; run: Run }) {
  return (
    <div className="bar-pill bar-wide">
      <Cancel run={run} />
      <span className="bar-working">
        <span className="bar-spinner" />
        {label}
      </span>
    </div>
  );
}

function Failure({ message, run }: { message: string; run: Run }) {
  return (
    <button
      className="bar-pill bar-failure"
      title={`${message} Click to open SONIQ.`}
      onClick={() => void run("open_window")}
    >
      <Glyph name="alert" />
      <span className="bar-text">{message}</span>
    </button>
  );
}

function Ready({ shortcut, run }: { shortcut?: string; run: Run }) {
  const name = keyName(shortcut);
  return (
    <div className="bar-idle">
      <button
        className="bar-pill bar-ready"
        aria-label={`Hold ${name} to speak, or click to start`}
        onClick={() => void run("recording", { active: true, external: true })}
      >
        <Glyph name="mic" />
        <span className="bar-more"><span>Hold {name} to speak</span></span>
      </button>
      <button
        className="bar-pill bar-open"
        aria-label="Open SONIQ"
        title="Open SONIQ"
        onClick={() => void run("open_window")}
      >
        <Glyph name="open" />
      </button>
    </div>
  );
}

export function Bar() {
  const { view, settings, setSettings, error } = useEngine();
  const [notice, setNotice] = useState<Notice | null>(null);
  const lastPhase = useRef(view.phase);

  const run: Run = async (command, args) => {
    try {
      await invoke(command, args);
      return true;
    } catch (cause) {
      setNotice({ kind: "failed", text: String(cause), milliseconds: 6000 });
      return false;
    }
  };

  // Before painting, so that the ready pill does not flash ahead of the outcome.
  useLayoutEffect(() => {
    // From "recording" too: a busy computer can deliver the last states in one go.
    const dictated = ["recording", "transcribing"].includes(lastPhase.current);
    if (lastPhase.current !== view.phase)
      setNotice(dictated && view.phase === "ready" ? outcome(view) : null);
    lastPhase.current = view.phase;
  }, [view]);

  useEffect(() => {
    if (!notice) return;
    const timer = setTimeout(() => setNotice(null), notice.milliseconds);
    return () => clearTimeout(timer);
  }, [notice]);

  // The shortcut can change in the main window; saving it sends a new state.
  useEffect(() => {
    if (view.phase !== "ready" || !isTauri()) return;
    void invoke<{ settings: Settings }>("snapshot")
      .then((result) => setSettings(result.settings))
      .catch(() => {}); // useEngine already reports a lost connection.
  }, [view, setSettings]);

  const failure = error || (view.phase === "error" ? view.message : "");
  let spoken = "";
  let pill: React.ReactNode;
  if (view.phase === "recording") {
    spoken = "Listening";
    pill = <Recording view={view} run={run} />;
  } else if (view.phase === "transcribing") {
    // The text exists as soon as recognition ends; what follows is typing it.
    spoken = view.text ? "Typing" : "Transcribing";
    pill = <Working label={spoken} run={run} />;
  } else if (failure || notice?.kind === "failed") {
    spoken = failure || notice!.text;
    pill = <Failure message={spoken} run={run} />;
  } else if (notice?.kind === "copy") {
    spoken = notice.text;
    pill = (
      <button
        className="bar-pill"
        title={view.message}
        onClick={() =>
          void run("copy_text", { original: false }).then((copied) => {
            if (copied) setNotice(COPIED);
          })
        }
      >
        <Glyph name="copy" />
        <span className="bar-text">{notice.text}</span>
      </button>
    );
  } else if (notice) {
    spoken = notice.text;
    pill = (
      <div className="bar-pill">
        {notice.kind === "done" ? <Glyph name="tick" /> : null}
        <span className="bar-text">{notice.text}</span>
      </div>
    );
  } else if (view.phase === "loading") {
    // A first download can take minutes, so do not call it starting.
    spoken = view.message.startsWith("Downloading") ? "Downloading model" : "Starting";
    pill = (
      <div className="bar-pill" title={view.message}>
        <span className="bar-spinner" />
        <span className="bar-text">{spoken}</span>
      </div>
    );
  } else {
    pill = <Ready shortcut={settings?.shortcut} run={run} />;
  }

  return (
    // The browser's own menu would take the focus away from the app being typed into.
    <div className="bar" onContextMenu={(event) => event.preventDefault()}>
      <span className="bar-spoken" role="status" aria-live="polite">{spoken}</span>
      {pill}
    </div>
  );
}
