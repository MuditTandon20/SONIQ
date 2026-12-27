"""Supervised local NDJSON worker. stdout is reserved for protocol messages."""

import argparse
import json
from pathlib import Path
import sys

from .asr import Transcriber
from .models import MODELS
from .text import MODES, clean_text, everyday_spelling


MAX_COMMAND_BYTES = 65536


def flag(request, name):
    value = request.get(name, False)
    if type(value) is not bool:
        raise ValueError(f"{name} must be true or false.")
    return value


def optional_text(request, name):
    value = request.get(name)
    if value is not None and not isinstance(value, str):
        raise ValueError(f"{name} must be a string.")
    return value


def serve(source, destination, *, allow_download=False):
    engine = None
    configuration = None
    while line := source.readline(MAX_COMMAND_BYTES + 1):
        request = {}
        try:
            if len(line) > MAX_COMMAND_BYTES:
                # Discard the entire frame before reading the next command.
                newline = b"\n" if isinstance(line, bytes) else "\n"
                while line and not line.endswith(newline):
                    line = source.readline(MAX_COMMAND_BYTES + 1)
                raise ValueError("Command exceeds 64 KiB.")
            # utf-8-sig: Windows PowerShell pipes can prefix the first line with a BOM.
            request = json.loads(line.decode("utf-8-sig") if isinstance(line, bytes) else line)
            if not isinstance(request, dict):
                raise ValueError("Command must be an object.")
            command = request.get("command")
            if command == "shutdown":
                break
            if command == "load":
                model = request.get("model", "base")
                compute = request.get("compute_type", "int8")
                download = flag(request, "download")
                if download and not allow_download:
                    raise ValueError("Start the worker with --download to fetch weights.")
                # Only pinned, hash-verified models: never a path or an arbitrary repository.
                if model not in MODELS or compute not in ("int8", "float32"):
                    raise ValueError("Invalid model configuration.")
                key = (model, compute)
                if key != configuration:
                    engine = None
                    configuration = None
                    engine = Transcriber(model, compute, download)
                    configuration = key
                result = {"event": "ready", "model": model, "load_seconds": engine.load_seconds}
            elif command in ("transcribe", "preview"):
                if engine is None:
                    raise ValueError("Load a model before transcription.")
                if not isinstance(request.get("audio"), str):
                    raise ValueError("Audio path must be a string.")
                # Validate every field before decoding, so bad requests cost no inference.
                language = optional_text(request, "language")
                hotwords = optional_text(request, "hotwords")
                mode = optional_text(request, "mode") or "verbatim"
                if mode not in MODES:
                    raise ValueError("Unknown writing mode.")
                vad = flag(request, "vad")
                remove_fillers = flag(request, "remove_fillers")
                result = engine.transcribe(Path(request["audio"]), language, vad=vad,
                                           hotwords=hotwords,
                                           beam_size=1 if command == "preview" else 5)
                result["raw_text"] = result["text"]
                text = result["raw_text"]
                if MODELS[configuration[0]].get("everyday_spelling"):
                    text = everyday_spelling(text)
                result["text"] = clean_text(text, mode, remove_fillers)
                result["event"] = "partial" if command == "preview" else "transcript"
            else:
                raise ValueError("Unknown speech worker command.")
            result["id"] = request.get("id")
        except Exception as exc:
            result = {"event": "error", "id": request.get("id") if isinstance(request, dict) else None,
                      "message": str(exc)}
        destination.write(json.dumps(result, ensure_ascii=False) + "\n")
        destination.flush()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--download", action="store_true", help="Allow an explicit model download request")
    args = parser.parse_args()
    sys.stdout.reconfigure(encoding="utf-8")
    serve(sys.stdin.buffer, sys.stdout, allow_download=args.download)


if __name__ == "__main__":
    main()
