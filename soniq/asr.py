"""One model per session, with complete generator timing."""

from time import perf_counter
from pathlib import Path

import numpy as np

from . import models
from .audio import load_audio


# Short, fixed script examples steer the decoder without using a user's history.
SCRIPT_HINTS = {
    "hi": "नमस्ते। आज हम हिंदी में बात कर रहे हैं।",
    "hinglish": "आज की meeting में हम project का update देंगे।",
}


class Transcriber:
    # Set by a pinned model that is trained for one decode language (hinglish-prime).
    fixed_language = None

    def __init__(self, model="base", compute_type="int8", download=False):
        from faster_whisper import WhisperModel

        started = perf_counter()
        model_path = Path(model)
        # A named model must be in the pinned manifest. A local folder is an explicit
        # CLI research choice by the person running it; the desktop worker refuses it.
        if not model_path.is_dir():
            model_path = models.resolve(model, download)
            self.fixed_language = models.MODELS[model].get("language")
        # Upstream otherwise falls back to downloading a tokenizer even for a
        # local model. Require complete weights to keep offline mode offline.
        if not (model_path / "tokenizer.json").is_file():
            raise ValueError(f"Model directory lacks tokenizer.json: {model_path}. Supply a complete model.")
        self.model = WhisperModel(str(model_path), device="cpu", compute_type=compute_type,
                                  local_files_only=True)
        self.load_seconds = perf_counter() - started

    def transcribe(self, path: Path, language: str | None = None, beam_size: int = 5,
                   vad: bool = False, hotwords: str | None = None) -> dict:
        if beam_size < 1:
            raise ValueError("Beam size must be positive.")
        started = perf_counter()
        audio = load_audio(path)
        decode_seconds = perf_counter() - started
        result = self.transcribe_samples(audio, language, beam_size, vad, hotwords)
        return dict(result, audio=str(path), decode_seconds=decode_seconds)

    def decode_options(self, language: str | None) -> tuple[str | None, str | None]:
        """Return the Whisper language code and fixed script hint for a requested mode."""
        if self.fixed_language:
            # The model was fine-tuned to write one script; other hints would fight it.
            return self.fixed_language, None
        return ("hi" if language == "hinglish" else language), SCRIPT_HINTS.get(language)

    def transcribe_samples(self, audio: np.ndarray, language: str | None = None,
                           beam_size: int = 5, vad: bool = False, hotwords: str | None = None) -> dict:
        """Recognize mono 16 kHz samples, also used for measured chunk experiments."""
        if (audio.ndim != 1 or not audio.size or not np.isfinite(audio).all()
                or beam_size < 1):
            raise ValueError("Expected nonempty finite mono 16 kHz samples and a positive beam size.")
        duration = len(audio) / 16000
        started = perf_counter()
        text = ""
        detected = language
        # Exact digital silence is deterministic; quiet speech is not discarded.
        if np.any(audio):
            decoder_language, prompt = self.decode_options(language)
            segments, info = self.model.transcribe(
                audio, language=decoder_language,
                beam_size=beam_size, vad_filter=vad, task="transcribe", hotwords=hotwords,
                initial_prompt=prompt,
            )
            text = "".join(segment.text for segment in segments).strip()
            detected = info.language
        elapsed = perf_counter() - started
        return {"text": text, "language": detected,
                "audio_seconds": duration,
                "inference_seconds": elapsed, "real_time_factor": elapsed / duration}
