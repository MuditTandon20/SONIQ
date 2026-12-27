from io import BytesIO, StringIO
import json
from pathlib import Path
import re

import pytest

from soniq import text as text_module, worker
from soniq.text import clean_text, everyday_spelling


def test_worker_reuses_model_and_recovers_after_bad_commands(monkeypatch):
    instances = []

    class Engine:
        load_seconds = 0.2

        def __init__(self, *args):
            instances.append(args)

        def transcribe(self, path, language, **kwargs):
            return {"text": "  Hello  world. Next thought.  ", "inference_seconds": 0.1}

    monkeypatch.setattr(worker, "Transcriber", Engine)
    requests = [
        {"id": 1, "command": "load", "model": "tiny"},
        {"id": 2, "command": "load", "model": "tiny"},
        {"id": 3, "command": "transcribe", "audio": "x.wav", "mode": "paragraphs"},
        {"id": 4, "command": "invalid"},
        {"id": 5, "command": "preview", "audio": "x.wav"},
        {"command": "shutdown"},
        {"command": "load", "model": "base"},
    ]
    output = StringIO()
    worker.serve(StringIO("\n".join(json.dumps(r) for r in requests)), output)
    rows = [json.loads(line) for line in output.getvalue().splitlines()]
    assert len(instances) == 1
    assert len(rows) == 5
    assert rows[2]["raw_text"] == "  Hello  world. Next thought.  "
    assert rows[2]["text"] == "Hello world.\n\nNext thought."
    assert rows[3]["event"] == "error"
    assert rows[3]["id"] == 4
    assert rows[4]["event"] == "partial"


def test_worker_protocol_validation_and_unloaded_engine():
    output = StringIO()
    worker.serve(StringIO('[]\n{\n{"command":"transcribe","audio":"x"}\n'), output)
    rows = [json.loads(line) for line in output.getvalue().splitlines()]
    assert all(row["event"] == "error" for row in rows)
    assert "Load a model" in rows[2]["message"]


@pytest.mark.parametrize("text", ["use foo_bar", "git --help", "return x/y", "At 12:30 on 2026-11-19",
                                   "https://example.com", "`a  b`", "$HOME", "x = 5"])
def test_cleanup_preserves_technical_and_numeric_transcripts(text):
    assert clean_text(text, "paragraphs", True) == text


def test_cleanup_opt_in_and_preserves_hindi_and_original():
    assert clean_text(" um, Hello  world. ") == " um, Hello  world. "
    assert clean_text("um, Hello  world.", "clean", True) == "Hello world."
    assert clean_text("नमस्ते दुनिया। अगला वाक्य।", "paragraphs") == "नमस्ते दुनिया।\n\nअगला वाक्य।"
    assert clean_text("umbrella hum yummy", "clean", True) == "umbrella hum yummy"


def test_unknown_cleanup_mode_rejected():
    with pytest.raises(ValueError):
        clean_text("hello", "unknown")


def test_everyday_spelling_keeps_capitals_punctuation_and_english_words():
    assert everyday_spelling("Mainne kaha, vah kal nahin aaenge!") == "Maine kaha, woh kal nahi aayenge!"
    assert everyday_spelling("Saare log jaana chaahte hain, bhaarat ki sarkaar ko bataaya.") == \
        "Saare log jaana chahte hain, bharat ki sarkar ko bataya."
    english = "Please check the router at 12:30, https://example.com"
    assert everyday_spelling(english) == english
    assert everyday_spelling("नमस्ते") == "नमस्ते"


@pytest.mark.parametrize("text", [
    "I will not lie to you about the ham sandwich.", "Isaac went to the bazaar.", "Call AAA about IaaS.",
])
def test_everyday_spelling_leaves_english_sentences_alone(text):
    assert everyday_spelling(text) == text


def test_everyday_spelling_respells_only_hindi_words_in_a_mixed_sentence():
    assert everyday_spelling("Ham IaaS ke lie https://x.com/lie dekhenge.") == \
        "Hum IaaS ke liye https://x.com/lie dekhenge."


def test_spelling_list_matches_the_browser_demo():
    source = (Path(__file__).parents[1] / "web" / "speech.ts").read_text(encoding="utf-8")
    words = re.search(r"everyday = Object\.fromEntries\(`(.*?)`", source, re.S).group(1)
    assert text_module._EVERYDAY == dict(pair.split() for pair in words.split(","))
    hindi = set(re.search(r"hindi = new Set\(\[\.\.\.`(.*?)`", source, re.S).group(1).split())
    assert text_module._HINDI == hindi | (text_module._EVERYDAY.keys() - text_module._ALSO_ENGLISH)


@pytest.mark.parametrize("model,shown", [
    ("hinglish-swift", "Mujhe yeh chahiye"), ("hinglish-prime", "Mujhe yeh chahiye"),
    ("small", "Mujhe yah chaahie"),
])
def test_only_hinglish_models_get_everyday_spelling_and_original_is_kept(monkeypatch, model, shown):
    class Engine:
        load_seconds = 0.1

        def __init__(self, *args):
            pass

        def transcribe(self, path, language, **kwargs):
            return {"text": "Mujhe yah chaahie", "inference_seconds": 0.1}

    monkeypatch.setattr(worker, "Transcriber", Engine)
    output = StringIO()
    worker.serve(StringIO(json.dumps({"command": "load", "model": model}) + "\n"
                          + json.dumps({"command": "transcribe", "audio": "x.wav"}) + "\n"), output)
    result = json.loads(output.getvalue().splitlines()[1])
    assert result["text"] == shown and result["raw_text"] == "Mujhe yah chaahie"


@pytest.mark.parametrize("model", ["C:/Users/Public/model", "someone/unpinned", "large-v3", 7])
def test_worker_loads_only_pinned_model_names(monkeypatch, model):
    monkeypatch.setattr(worker, "Transcriber", lambda *args: pytest.fail("Unexpected model load"))
    output = StringIO()
    worker.serve(StringIO(json.dumps({"id": 9, "command": "load", "model": model}) + "\n"), output)
    assert json.loads(output.getvalue()) == {
        "event": "error", "id": 9, "message": "Invalid model configuration."
    }


def test_worker_rejects_nonboolean_download_before_loading(monkeypatch):
    monkeypatch.setattr(worker, "Transcriber", lambda *args: pytest.fail("Unexpected model load"))
    output = StringIO()
    worker.serve(BytesIO(b'{"id":3,"command":"load","download":"false"}\n'), output)
    assert json.loads(output.getvalue()) == {
        "event": "error", "id": 3, "message": "download must be true or false."
    }


def test_worker_accepts_utf8_bom_from_windows_powershell(monkeypatch):
    monkeypatch.setattr(worker, "Transcriber", lambda *args: pytest.fail("Unexpected model load"))
    output = StringIO()
    worker.serve(BytesIO(b'\xef\xbb\xbf{"id":5,"command":"load","download":"no"}\n'), output)
    assert json.loads(output.getvalue())["id"] == 5


def test_worker_discards_oversized_frame_then_reads_next_command():
    stream = BytesIO(b"x" * (worker.MAX_COMMAND_BYTES * 3) + b'\n{"id":4,"command":"bad"}\n')
    output = StringIO()
    worker.serve(stream, output)
    first, second = map(json.loads, output.getvalue().splitlines())
    assert first["message"] == "Command exceeds 64 KiB."
    assert second["id"] == 4 and second["event"] == "error"


@pytest.mark.parametrize("field,value,message", [
    ("language", ["en"], "language must be a string."),
    ("hotwords", 5, "hotwords must be a string."),
    ("mode", "shout", "Unknown writing mode."),
    ("remove_fillers", "yes", "remove_fillers must be true or false."),
])
def test_worker_rejects_bad_transcription_fields_before_inference(monkeypatch, field, value, message):
    class Engine:
        load_seconds = 0

        def __init__(self, *args):
            pass

        def transcribe(self, *args, **kwargs):
            pytest.fail("Invalid requests must not reach inference")

    monkeypatch.setattr(worker, "Transcriber", Engine)
    requests = [{"command": "load"}, {"id": 7, "command": "transcribe", "audio": "x.wav", field: value}]
    output = StringIO()
    worker.serve(StringIO("\n".join(json.dumps(r) for r in requests)), output)
    assert json.loads(output.getvalue().splitlines()[1]) == {"event": "error", "id": 7, "message": message}


def test_worker_download_needs_both_startup_flag_and_request(monkeypatch):
    calls = []

    class Engine:
        load_seconds = 0

        def __init__(self, model, compute, download):
            calls.append(download)

    monkeypatch.setattr(worker, "Transcriber", Engine)
    request = b'{"command":"load","download":true}\n'
    denied = StringIO()
    worker.serve(BytesIO(request), denied)
    assert json.loads(denied.getvalue())["event"] == "error"
    assert calls == []
    worker.serve(BytesIO(request), StringIO(), allow_download=True)
    worker.serve(BytesIO(b'{"command":"load"}\n'), StringIO(), allow_download=True)
    assert calls == [True, False]
