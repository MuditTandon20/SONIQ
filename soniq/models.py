"""Pinned speech models: the only weights SONIQ downloads or loads by name.

Each entry fixes a Hugging Face commit and the SHA-256 of every file, so a
changed upstream repository or a corrupted cache cannot reach the decoder.
Hashes were computed from the cached files and model.bin was matched against
the Hub's published LFS SHA-256 at the same commit.
"""

import hashlib
from pathlib import Path

# Shared by the multilingual Systran conversions at these commits.
_WHISPER_TOKENIZER = "fb7b63191e9bb045082c79fd742a3106a12c99513ab30df4a0d47fa6cb6fd0ab"
_WHISPER_VOCABULARY = "34ce3fe1c5041027b3f8d42912270993f986dbc4bb34cf27f951e34a1e453913"

MODELS = {
    "tiny": {
        "repo": "Systran/faster-whisper-tiny",
        "revision": "d90ca5fe260221311c53c58e660288d3deb8d356",
        "license": "MIT",
        "files": {
            "config.json": "a73a28cdfe1c43ccc7202fa333d1f89c202477271407ae9a7f19afa52039cac8",
            "model.bin": "dcb76c6586fc06cbdac6dd21f14cfd129cc4cdd9dce19bf4ffa62e59cbe6e6d1",
            "tokenizer.json": _WHISPER_TOKENIZER,
            "vocabulary.txt": _WHISPER_VOCABULARY,
        },
    },
    "base": {
        "repo": "Systran/faster-whisper-base",
        "revision": "ebe41f70d5b6dfa9166e2c581c45c9c0cfc57b66",
        "license": "MIT",
        "files": {
            "config.json": "56a6d8110d311f19c8f0471e562832c7527f146b567275bfca59fcf7c184da9a",
            "model.bin": "d01c3014881c9c6f3133c182f3d2887eb6ca1c789a7538c5c007196857a0a6a9",
            "tokenizer.json": _WHISPER_TOKENIZER,
            "vocabulary.txt": _WHISPER_VOCABULARY,
        },
    },
    "small": {
        "repo": "Systran/faster-whisper-small",
        "revision": "536b0662742c02347bc0e980a01041f333bce120",
        "license": "MIT",
        "files": {
            "config.json": "b55496ac7940a7ae47d2c01eab40edfd8701feec1229d9cce3b40014383fb828",
            "model.bin": "3e305921506d8872816023e4c273e75d2419fb89b24da97b4fe7bce14170d671",
            "tokenizer.json": _WHISPER_TOKENIZER,
            "vocabulary.txt": _WHISPER_VOCABULARY,
        },
    },
    # Oriserve/Whisper-Hindi2Hinglish-Prime (Apache-2.0, fine-tuned from
    # openai/whisper-large-v3) in a community CTranslate2 float16 conversion.
    # Its model.bin is byte-identical to SONIQ's own conversion of Oriserve
    # commit 4edf7b8291f950e3ac4f32bdacb38c46800e77dc; see DECISIONS D19.
    # It writes Roman-script Hinglish and is always decoded as English.
    "hinglish-prime": {
        "repo": "itsskofficial/livewhisper-hinglish-prime",
        "revision": "94860dfb53802b9446646e95b0bdd0f3289b0fd6",
        "license": "Apache-2.0",
        "language": "en",
        "files": {
            "config.json": "2298e85d9c145d4b0b4c3a7a30e78f834736038e0bfb0a91d2f7517a7ae1e770",
            "model.bin": "ba81ffad219b65e15c64ea13c0bc0e05af9f92239fbe7c87f360bae6afc27a23",
            "preprocessor_config.json": "7115dbee2f5e34ad0507854a7a77f9116e6e2620c0efd226914bb63cc2055b50",
            "tokenizer.json": "5c1bf30c9e716e1477bedef846b01be0013daecb89e9e3ef7ab89b23c178df1b",
            "vocabulary.json": "697ee5a65726e46b4d294d1a243d98e1878f5d81caba17891b1c5ebab7a912a9",
        },
    },
}


def file_sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as source:
        while chunk := source.read(1 << 20):
            digest.update(chunk)
    return digest.hexdigest()


def verify(directory: Path, expected: dict[str, str]) -> None:
    """Require exactly the pinned files, each with its pinned SHA-256."""
    present = {entry.name for entry in directory.iterdir()}
    if present != set(expected):
        raise RuntimeError(f"Model folder {directory} does not contain exactly the pinned files. "
                           "Delete it and download the model again.")
    for name, digest in expected.items():
        if file_sha256(directory / name) != digest:
            raise RuntimeError(f"Model file {name} in {directory} does not match its pinned SHA-256. "
                               "Delete it and download the model again.")


def resolve(name: str, download: bool) -> Path:
    """Return a verified local folder for a pinned model, downloading only if allowed."""
    spec = MODELS.get(name)
    if spec is None:
        raise ValueError(f"Unknown model {name!r}; expected one of: {', '.join(MODELS)}.")
    from faster_whisper.utils import download_model

    try:
        path = Path(download_model(spec["repo"], local_files_only=not download,
                                   revision=spec["revision"]))
    except Exception as exc:
        raise RuntimeError(f"Cannot load model {name!r}. Use --download once to fetch its pinned "
                           f"weights: {exc}") from exc
    verify(path, spec["files"])
    return path
