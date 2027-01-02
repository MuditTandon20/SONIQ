"""PyInstaller entry point; all diagnostics remain on stderr."""
import os
import sys
import types

# NumPy's OpenBLAS otherwise reserves about 30 MB for every processor thread. CTranslate2 does the
# heavy work with its own threads. This must be set before NumPy loads.
os.environ.setdefault("OPENBLAS_NUM_THREADS", "1")


def _no_codecs(name):
    raise RuntimeError("The desktop engine reads only SONIQ's own WAV recordings.")


# faster-whisper imports PyAV for files that the desktop app never sends. PyAV brings FFmpeg,
# x264 and x265 (GPL), so the package leaves it out; see docs/DECISIONS.md.
sys.modules["av"] = types.ModuleType("av")
sys.modules["av"].__getattr__ = _no_codecs

from soniq.worker import main  # noqa: E402

if __name__ == "__main__":
    main()
