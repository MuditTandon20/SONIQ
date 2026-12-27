import json
from pathlib import Path
from types import SimpleNamespace
import wave

import jiwer
import numpy as np
import pytest

from soniq import audio, asr, evaluation, models
from soniq.cli import main


def wav(path, rate=16000, channels=1, seconds=0.25, silent=False):
    signal = np.zeros(round(rate * seconds)) if silent else (
        np.sin(np.arange(round(rate * seconds)) * 2 * np.pi * 440 / rate) * 10000)
    samples = np.repeat(signal[:, None], channels, axis=1).astype("<i2")
    with wave.open(str(path), "wb") as output:
        output.setparams((channels, 2, rate, 0, "NONE", "not compressed"))
        output.writeframes(samples.tobytes())
    return path


@pytest.mark.parametrize("rate", [8000, 16000, 44100, 48000])
def test_own_recordings_match_pyav(tmp_path, rate):
    from faster_whisper.audio import decode_audio

    path = wav(tmp_path / "signal.wav", rate)
    ours, theirs = audio.read_recording(path), decode_audio(str(path), sampling_rate=16000)
    size = min(ours.size, theirs.size) - 400
    assert abs(ours.size - theirs.size) <= 32
    # The resampler in FFmpeg may shift the signal by a fraction of a sample.
    assert np.corrcoef(ours[400:size], theirs[400:size])[0, 1] > 0.99


@pytest.mark.parametrize("rate", [8000, 44100, 48000])
def test_resample_keeps_speech_and_removes_what_16_khz_cannot_carry(rate):
    time = np.arange(rate) / rate
    kept = audio.resample(np.sin(2 * np.pi * 1000 * time).astype(np.float32), rate)
    expected = np.sin(2 * np.pi * 1000 * np.arange(16000) / 16000)
    assert kept.size == 16000 and np.abs(kept[800:-800] - expected[800:-800]).max() < 0.01
    if rate > 24000:
        removed = audio.resample(np.sin(2 * np.pi * 12000 * time).astype(np.float32), rate)
        assert np.abs(removed[800:-800]).max() < 0.01


@pytest.mark.parametrize("rate,channels", [(16000, 1), (48000, 2), (44100, 1)])
def test_real_decode_resample(tmp_path, rate, channels):
    data = audio.load_audio(wav(tmp_path / "signal.wav", rate, channels))
    assert data.dtype == np.float32
    assert data.ndim == 1
    assert abs(len(data) - 4000) <= 1
    assert np.max(np.abs(data)) > 0.1


@pytest.mark.parametrize("content", [None, b"", b"not audio"])
def test_invalid_audio(tmp_path, content):
    path = tmp_path / "invalid.wav"
    if content is not None:
        path.write_bytes(content)
    with pytest.raises(ValueError):
        audio.load_audio(path)


def test_empty_valid_wav(tmp_path):
    with pytest.raises(ValueError):
        audio.load_audio(wav(tmp_path / "empty.wav", seconds=0))


def test_model_reuse_and_lazy_segments(tmp_path, monkeypatch):
    calls = []

    class Model:
        def __init__(self, *args, **kwargs):
            calls.append(kwargs)

        def transcribe(self, data, **kwargs):
            def segments():
                yield SimpleNamespace(text=" hello")
                yield SimpleNamespace(text=" world")
            return segments(), SimpleNamespace(language="en")

    monkeypatch.setattr("faster_whisper.WhisperModel", Model)
    (tmp_path / "tokenizer.json").write_text("{}")
    monkeypatch.setattr(asr.models, "resolve", lambda *args: tmp_path)
    engine = asr.Transcriber()
    path = wav(tmp_path / "signal.wav")
    for _ in range(2):
        result = engine.transcribe(path)
        assert result["text"] == "hello world"
        assert result["audio_seconds"] == 0.25
        assert result["real_time_factor"] == result["inference_seconds"] / 0.25
    assert len(calls) == 1
    assert calls[0]["local_files_only"] is True


def test_incomplete_local_model_never_fetches_tokenizer(tmp_path):
    with pytest.raises(ValueError, match="tokenizer.json"):
        asr.Transcriber(str(tmp_path))


def pinned_folder(tmp_path):
    files = {"config.json": b"{}", "model.bin": b"weights", "tokenizer.json": b"{}"}
    for name, content in files.items():
        (tmp_path / name).write_bytes(content)
    return {name: models.file_sha256(tmp_path / name) for name in files}


def test_pinned_model_download_uses_fixed_revision_and_verifies(tmp_path, monkeypatch):
    expected = pinned_folder(tmp_path)
    calls = []

    def download(repo, **options):
        calls.append((repo, options))
        return str(tmp_path)

    monkeypatch.setattr("faster_whisper.utils.download_model", download)
    monkeypatch.setitem(models.MODELS, "pinned", {"repo": "owner/pinned", "revision": "abc123",
                                                   "license": "MIT", "files": expected})
    assert models.resolve("pinned", download=False) == tmp_path
    assert calls == [("owner/pinned", {"local_files_only": True, "revision": "abc123"})]


@pytest.mark.parametrize("change", ["tamper", "extra", "missing"])
def test_model_verification_refuses_changed_folders(tmp_path, change):
    expected = pinned_folder(tmp_path)
    if change == "tamper":
        (tmp_path / "model.bin").write_bytes(b"replaced")
    elif change == "extra":
        (tmp_path / "preprocessor_config.json").write_text("{}")
    else:
        (tmp_path / "config.json").unlink()
    with pytest.raises(RuntimeError, match="pinned"):
        models.verify(tmp_path, expected)


def test_unlisted_model_name_is_refused_without_download(monkeypatch):
    monkeypatch.setattr("faster_whisper.utils.download_model",
                        lambda *args, **kwargs: pytest.fail("Unexpected download"))
    with pytest.raises(ValueError, match="Unknown model"):
        asr.Transcriber("someone/unpinned-model", download=True)


def test_exact_silence_skips_decoder(tmp_path):
    engine = object.__new__(asr.Transcriber)
    engine.model = SimpleNamespace()  # No transcribe method: a call would fail.
    assert engine.transcribe(wav(tmp_path / "silence.wav", silent=True))["text"] == ""


@pytest.mark.parametrize("language,decoder_language", [
    (None, None), ("en", "en"), ("hi", "hi"), ("hinglish", "hi"),
])
def test_language_modes_preserve_task_and_supply_only_fixed_script_hint(language, decoder_language):
    calls = []

    def decode(samples, **options):
        calls.append(options)
        return iter([SimpleNamespace(text=" recognized")]), SimpleNamespace(language="hi")

    engine = object.__new__(asr.Transcriber)
    engine.model = SimpleNamespace(transcribe=decode)
    result = engine.transcribe_samples(np.ones(1600, dtype=np.float32), language,
                                       vad=True, hotwords="SONIQ")
    assert result["text"] == "recognized"
    assert result["language"] == "hi"
    assert calls == [dict(language=decoder_language, beam_size=5, vad_filter=True,
                          task="transcribe", hotwords="SONIQ",
                          initial_prompt=asr.SCRIPT_HINTS.get(language))]


@pytest.mark.parametrize("language", [None, "en", "hi", "hinglish"])
def test_fixed_language_model_ignores_requested_mode_and_script_hint(language):
    calls = []

    def decode(samples, **options):
        calls.append(options)
        return iter([SimpleNamespace(text=" kal meeting hai")]), SimpleNamespace(language="en")

    engine = object.__new__(asr.Transcriber)
    engine.fixed_language = "en"
    engine.model = SimpleNamespace(transcribe=decode)
    assert engine.transcribe_samples(np.ones(1600, dtype=np.float32), language)["text"] ==         "kal meeting hai"
    assert calls[0]["language"] == "en" and calls[0]["initial_prompt"] is None


@pytest.mark.parametrize("name,fixed", [
    ("small", None), ("hinglish-swift", "en"), ("hinglish-apex", "en"),
    ("hinglish-prime", "en"),
])
def test_pinned_model_sets_its_fixed_decode_language(tmp_path, monkeypatch, name, fixed):
    monkeypatch.setattr("faster_whisper.WhisperModel", lambda *args, **kwargs: SimpleNamespace())
    (tmp_path / "tokenizer.json").write_text("{}")
    monkeypatch.setattr(asr.models, "resolve", lambda *args: tmp_path)
    assert asr.Transcriber(name).fixed_language == fixed


def test_every_pinned_model_fixes_commit_license_and_file_hashes():
    for spec in models.MODELS.values():
        assert len(spec["revision"]) == 40 and spec["license"]
        assert spec["files"] and all(len(digest) == 64 and int(digest, 16) >= 0
                                     for digest in spec["files"].values())
        assert spec.get("language") in (None, "en", "hi")


def test_normalization_preserves_hindi():
    assert evaluation.normalize("  HELLO, दुनिया! ") == "hello दुनिया"
    assert evaluation.normalize("हिंदी") == "हिंदी"


def test_corpus_metrics_and_model_reuse(tmp_path, monkeypatch):
    created = []

    class Engine(asr.Transcriber):
        load_seconds = 1.0

        def __init__(self, *args):
            created.append(args)

        def transcribe(self, path, *args):
            return dict(audio=str(path), text="hello world", audio_seconds=2,
                        inference_seconds=0.5)

    monkeypatch.setattr(evaluation, "Transcriber", Engine)
    result = evaluation.evaluate([dict(audio=Path("x"), reference="Hello there!")],
                                 "tiny", repeats=2)
    assert result["wer"] == 0.5
    assert result["cer"] == jiwer.cer(["hello there"] * 2, ["hello world"] * 2)
    assert result["real_time_factor"] == 0.25
    assert result["p95_inference_seconds"] is None
    assert len(created) == 1


def test_manifest_relative_paths_and_empty_reference(tmp_path):
    wav(tmp_path / "a.wav")
    manifest = tmp_path / "examples.jsonl"
    manifest.write_text(json.dumps(dict(audio="a.wav", reference="")), encoding="utf-8")
    assert evaluation.read_manifest(manifest)[0]["audio"] == (tmp_path / "a.wav").resolve()


def test_summary_evaluation_omits_text_and_paths_and_forwards_vad(monkeypatch):
    calls = []

    class Engine(asr.Transcriber):
        load_seconds = 0.1

        def __init__(self, *args):
            pass

        def transcribe(self, path, language, beam_size, vad):
            calls.append((language, beam_size, vad))
            return dict(audio=str(path), text="private words", audio_seconds=2,
                        inference_seconds=0.5)

    monkeypatch.setattr(evaluation, "Transcriber", Engine)
    report = evaluation.evaluate([dict(audio=Path("private.wav"), reference="private words")],
                                 "small", language="hinglish", vad=True, summary_only=True)
    serialized = json.dumps(report)
    assert "samples" not in report
    assert "private words" not in serialized and "private.wav" not in serialized
    assert report["wer"] == report["cer"] == 0
    assert report["clips"] == 1 and report["reference_words"] == 2
    assert report["audio_seconds"] == 2
    assert report["initial_prompt"] == asr.SCRIPT_HINTS["hinglish"]
    assert calls == [("hinglish", 5, True)]


@pytest.mark.parametrize("line", ["", "{", "[]", '{"audio": "missing.wav", "reference": "hello"}',
                                  '{"audio": 12, "reference": "hello"}'])
def test_invalid_manifest(tmp_path, line):
    manifest = tmp_path / "bad.jsonl"
    manifest.write_text(line, encoding="utf-8")
    with pytest.raises(ValueError):
        evaluation.read_manifest(manifest)


class FakeStream:
    overflow = False
    cancel = False

    def __init__(self, **kwargs):
        pass

    def __enter__(self):
        return self

    def __exit__(self, *args):
        pass

    def read(self, frames):
        if self.cancel:
            raise KeyboardInterrupt
        return bytes(frames * 2), self.overflow


@pytest.fixture
def fake_mic(monkeypatch):
    monkeypatch.setattr("sounddevice.query_devices", lambda *args: dict(default_samplerate=16000))
    monkeypatch.setattr("sounddevice.check_input_settings", lambda **kwargs: None)
    monkeypatch.setattr("sounddevice.RawInputStream", FakeStream)


def test_record_valid_wav_and_no_overwrite(tmp_path, fake_mic):
    path = tmp_path / "capture.wav"
    audio.record(path, 0.1)
    with wave.open(str(path)) as captured:
        assert captured.getnframes() == 1600
        assert captured.getnchannels() == 1
        assert captured.getsampwidth() == 2
    with pytest.raises(ValueError, match="overwrite"):
        audio.record(path, 0.1)


@pytest.mark.parametrize("failure", ["overflow", "cancel"])
def test_record_discards_failure(tmp_path, fake_mic, monkeypatch, failure):
    monkeypatch.setattr(FakeStream, failure, True)
    with pytest.raises((RuntimeError, KeyboardInterrupt)):
        audio.record(tmp_path / "capture.wav", 0.1)
    assert list(tmp_path.iterdir()) == []


@pytest.mark.parametrize("seconds", [0, -1, 601, float("nan"), float("inf")])
def test_invalid_duration(tmp_path, seconds):
    with pytest.raises(ValueError):
        audio.record(tmp_path / "x.wav", seconds)


def test_cli_missing_audio(capsys):
    assert main(["transcribe", "missing.wav"]) == 1
    assert "does not exist" in capsys.readouterr().err


def test_cli_refuses_existing_report_before_evaluating(tmp_path, monkeypatch, capsys):
    report = tmp_path / "report.json"
    report.write_text("keep", encoding="utf-8")
    monkeypatch.setattr("soniq.cli.read_manifest", lambda path: pytest.fail("Ran before refusing"))
    assert main(["evaluate", "unused.jsonl", "--report", str(report)]) == 1
    assert main(["experiment", "unused.jsonl", "--report", str(report)]) == 1
    assert "overwrite report" in capsys.readouterr().err
    assert report.read_text(encoding="utf-8") == "keep"


def test_cli_missing_mic(monkeypatch, capsys):
    monkeypatch.setattr("soniq.cli.microphones", lambda: [])
    assert main(["devices"]) == 1
    assert "No microphone" in capsys.readouterr().err


def test_device_listing_accepts_native_index(monkeypatch):
    monkeypatch.setattr("sounddevice.query_devices", lambda: [
        dict(index=0, name="mic", max_input_channels=1),
        dict(index=1, name="speaker", max_input_channels=0)])
    assert audio.microphones() == [dict(index=0, name="mic", max_input_channels=1)]


def test_cli_cancel(monkeypatch):
    def cancel(*args):
        raise KeyboardInterrupt
    monkeypatch.setattr("builtins.input", cancel)
    assert main(["record", "unused.wav"]) == 130
