"""Small command-line entry point. No microphone activation on import/startup."""

import argparse
from importlib.metadata import version
import json
import os
from pathlib import Path
import platform
import sys

from .audio import microphones, record
from .asr import Transcriber
from .evaluation import evaluate, read_manifest
from .experiments import compare_chunks, peak_memory_bytes


def write_report(path: Path, result: dict) -> None:
    """Never overwrite: mode "x" also guards against a file created during the run."""
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("x", encoding="utf-8") as output:
        json.dump(result, output, ensure_ascii=False, indent=2)


def main(argv=None) -> int:
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8")
    parser = argparse.ArgumentParser(description="SONIQ - local speech recognition")
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("devices", help="List microphones without recording")
    capture = commands.add_parser("record", help="Explicit timed microphone capture")
    capture.add_argument("output", type=Path)
    capture.add_argument("--seconds", type=float, default=5)
    capture.add_argument("--device", type=int)
    transcription = commands.add_parser("transcribe", help="Transcribe one or more local audio files")
    transcription.add_argument("audio", type=Path, nargs="+")
    benchmark = commands.add_parser("evaluate", help="Compare configurations on reference JSONL")
    benchmark.add_argument("manifest", type=Path)
    benchmark.add_argument("--repeats", type=int, default=1)
    benchmark.add_argument("--summary-only", action="store_true", help="Omit paths and text from results")
    benchmark.add_argument("--report", type=Path,
                           help="Save results; use --summary-only to omit sample paths and text")
    experiment = commands.add_parser("experiment", help="Measure chunk-size accuracy and latency")
    experiment.add_argument("manifest", type=Path)
    experiment.add_argument("--model", default="tiny")
    experiment.add_argument("--chunks", type=float, nargs="+", default=[4, 8, 12])
    experiment.add_argument("--language")
    experiment.add_argument("--vad", action="store_true")
    experiment.add_argument("--report", type=Path)
    for command in (transcription, benchmark):
        command.add_argument("--model", nargs="+" if command is benchmark else None,
                             default=["base"] if command is benchmark else "base")
        command.add_argument("--compute-type", choices=["int8", "float32"], default="int8")
        command.add_argument("--language", help="en, hi, hinglish or a Whisper language code; default auto-detect")
        command.add_argument("--vad", action="store_true", help="Filter silence before recognition")
        command.add_argument("--beam-size", type=int, default=5)
        command.add_argument("--download", action="store_true", help="Allow model download from Hugging Face")
    args = parser.parse_args(argv)
    try:
        # Fail before a long evaluation rather than discarding its results afterwards.
        if getattr(args, "report", None) and args.report.exists():
            raise ValueError(f"Refusing to overwrite report {args.report}.")
        if args.command == "devices":
            devices = microphones()
            if not devices:
                raise RuntimeError("No microphone devices found. Check Windows microphone permissions and connection.")
            result = devices
        elif args.command == "record":
            input("Press Enter to start microphone recording (Ctrl+C cancels): ")
            result = record(args.output, args.seconds, args.device)
            print("Recording stopped.", flush=True)
        elif args.command == "experiment":
            result = compare_chunks(read_manifest(args.manifest), args.model, args.chunks,
                                    args.language, args.vad)
            if args.report:
                write_report(args.report, result)
        else:
            if args.beam_size < 1:
                raise ValueError("Beam size must be positive.")
            if args.command == "transcribe":
                for path in args.audio:
                    if not path.is_file():
                        raise ValueError(f"Audio file does not exist: {path}")
                engine = Transcriber(args.model, args.compute_type, args.download)
                result = {"model_load_seconds": engine.load_seconds,
                          "results": [engine.transcribe(path, args.language, args.beam_size, args.vad)
                                      for path in args.audio]}
            else:
                if args.repeats < 1:
                    raise ValueError("Repeats must be positive.")
                entries = read_manifest(args.manifest)
                result = {"environment": {"platform": platform.platform(),
                          "python": platform.python_version(), "processor": platform.processor(),
                          "logical_cpus": os.cpu_count(),
                          "packages": {name: version(name) for name in
                                       ("faster-whisper", "ctranslate2", "av", "filelock",
                                        "sounddevice", "jiwer", "numpy")}},
                          "configurations": [evaluate(entries, model, args.compute_type,
                              args.language, args.repeats, args.beam_size, args.download,
                              args.vad, args.summary_only)
                              for model in args.model]}
                # Whole-process peak: run one model per command for per-model memory.
                result["peak_process_memory_bytes"] = peak_memory_bytes()
                if args.report:
                    write_report(args.report, result)
        print(json.dumps(result, ensure_ascii=False, indent=2))
        return 0
    except (KeyboardInterrupt, EOFError):
        print("Cancelled.", file=sys.stderr)
        return 130
    except Exception as exc:
        # Last CLI boundary: native PortAudio, PyAV, CT2 and download errors have
        # unrelated exception hierarchies. Lower layers preserve their exceptions.
        print(f"Error: {exc}", file=sys.stderr)
        return 1
