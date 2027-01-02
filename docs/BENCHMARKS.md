# Speech benchmarks

These results come from small samples on one laptop. They compare models and settings; they do not establish general accuracy.

## Method

All runs used the development laptop (Windows 11, i5-12450HX, 11.7 GB RAM), CPU only, INT8, with the silence filter on, unless stated otherwise.

| Set | Selection | Clips | Audio (s) | Reference words |
| --- | --- | ---: | ---: | ---: |
| English | [Google FLEURS](https://huggingface.co/datasets/google/fleurs/tree/70bb2e84b976b7e960aa89f1c648e09c59f894dd) US English test, CC-BY-4.0 | 20 | 188.6 | 440 |
| Hindi | Google FLEURS Hindi test, CC-BY-4.0 | 20 | 234.7 | 527 |
| Hinglish | [CoSHE-500](https://huggingface.co/datasets/Trelis/CoSHE-500/tree/3da116bac98bfe5349f9b454d95a17a43483e1e8) (Soket Labs, Trelis subset), CC-BY-NC-4.0 | 20 | 476.9 | 1,648 |
| Roman Hinglish | One consenting speaker, laptop microphone | 12 | 120 | 159 |
| Three languages | The same speaker, 10 new sentences per language | 30 | 3 to 8 per clip | 313 |

Audio and references are not part of the repository.

- **WER** and **CER** are word and character error rates over the whole set. Insertions count, so they can exceed 100%.
- Text is normalized first: Unicode NFC, case folding, punctuation to spaces, collapsed whitespace. Hindi vowel marks are kept.
- **RTF** is inference time divided by audio time; below 1 is faster than real time.
- Peak RAM covers the whole evaluation process.

## Windows app models

The 30 three-language recordings through the desktop recognition code, beam 5, with everyday spelling:

| Model | English | Hindi | Hinglish | Median time per sentence |
| --- | ---: | ---: | ---: | ---: |
| `hinglish-swift` | 3.7% | 17.0% | 28.6% | 0.8 s |
| `hinglish-apex` | 3.7% | **7.4%** | **15.2%** | about 7 s |

- The spelling list was extended after seeing these transcripts, so the Hindi and Hinglish figures are optimistic for new speech.
- The Apex time comes from the first clips. Other programs then slowed the laptop, and the median over all 30 clips was 31.7 s.
- The Swift run used two terminology hints for Hindi and Hinglish. Without them Hindi was 16.0% and Hinglish the same.
- One word is about one percentage point. Delaying the clips by an inaudible 1 to 5 ms moved Swift's Hindi result between 16.0% and 29.8%, so differences of a few points are noise.

## General Whisper models

The public sets, one model per process:

| Language | Model | Beam | WER | CER | RTF | Median clip (s) | p95 clip (s) | Load (s) | Peak RAM (MiB) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| en | tiny | 5 | 13.86% | 6.05% | 0.133 | 1.22 | 1.74 | 0.53 | 268 |
| en | base | 5 | 11.82% | 5.05% | 0.298 | 2.65 | 4.78 | 0.60 | 334 |
| en | base | 1 | 10.45% | 4.77% | 0.231 | 2.04 | 3.19 | 0.68 | 335 |
| en | small | 5 | **6.59%** | **2.81%** | 0.328 | 2.17 | 7.99 | 1.52 | 708 |
| en | small | 1 | 7.27% | 3.21% | 0.409 | 5.05 | 5.85 | 1.60 | 708 |
| hi | tiny | 5 | 117.84% | 90.59% | 1.918 | 24.17 | 40.50 | 0.49 | 318 |
| hi | base | 5 | 91.46% | 67.02% | 1.083 | 7.08 | 38.12 | 1.08 | 461 |
| hi | base | 1 | 93.17% | 61.06% | 1.094 | 11.63 | 34.18 | 0.71 | 463 |
| hi | small | 5 | **57.31%** | **25.07%** | 1.063 | 6.17 | 50.49 | 2.28 | 1064 |
| hi | small | 1 | 62.24% | 26.57% | 0.799 | 3.63 | 22.60 | 2.06 | 1064 |
| hinglish | tiny | 5 | 98.79% | 81.08% | 0.484 | 10.58 | 16.64 | 0.61 | 315 |
| hinglish | base | 5 | 97.39% | 84.43% | 0.757 | 17.57 | 29.00 | 0.94 | 463 |
| hinglish | base | 1 | 98.60% | 86.46% | 0.803 | 15.98 | 32.71 | 0.77 | 464 |
| hinglish | small | 5 | **78.82%** | **58.42%** | 2.721 | 59.15 | 101.45 | 1.79 | 1131 |
| hinglish | small | 1 | 84.71% | 65.56% | 2.021 | 45.96 | 82.21 | 1.38 | 1130 |

`small` with beam 5 had the fewest errors in every language. `tiny` and `base` are not useful for Hindi or Hinglish, so the app uses dedicated models there. Timings vary by up to about four times between runs on this laptop.

## Hinglish model selection

The 12 Roman Hinglish clips, beam 5:

| Model | Decoded as | WER | CER | RTF | Peak RAM (MiB) |
| --- | --- | ---: | ---: | ---: | ---: |
| Whisper small | hinglish | 101.89% | 82.18% | 0.925 | 708 |
| Whisper small | en | 108.81% | 71.20% | 0.270 | 971 |
| Whisper large-v3-turbo | en | 101.26% | 67.50% | 2.790 | 1883 |
| Hindi2Hinglish-Swift | en | 38.99% | 19.07% | 0.209 | 323 |
| Hindi2Hinglish-Prime | en | **22.64%** | **10.97%** | 0.965 | 3275 |

General Whisper writes Devanagari or translates into English, so it shares few words with Roman references. These figures use the models' own spelling; Roman Hinglish has no fixed spelling, so WER counts some acceptable variants as errors.

## Worker latency

Requests sent to the real worker process, `vad` on, beam 5:

| Set | Model | Cold start (s) | Median request (s) | p95 (s) | Overhead beyond inference (s) |
| --- | --- | ---: | ---: | ---: | ---: |
| English | base | 1.30 | 0.65 | 0.83 | 0.020 |
| English | small | 1.64 | 1.81 | 2.06 | 0.017 |
| Hindi | small | 1.74 | 5.29 | 49.95 | 0.021 |

The long Hindi p95 comes from faster-whisper retrying uncertain clips at higher temperatures. On the 20 Hindi clips, disabling these retries cut the total time by 38% but raised WER from 57.87% to 60.53% and left three repetitive transcripts, so the default stays.

## Browser demo models

ONNX files with greedy decoding and trimmed silence. Swift and `small` ran on the CPU, Apex on WebGPU with integrated graphics.

| Set | Model | WER | CER | RTF |
| --- | --- | ---: | ---: | ---: |
| Roman Hinglish, 12 clips | Swift q8 | 25.2% | 14.9% | 0.15 |
| Roman Hinglish, 12 clips | Apex q4f16 | 14.5% | 10.1% | 1.57 |
| FLEURS English, 20 clips | Whisper small q8 | 8.6% | 3.9% | 0.37 |

The everyday spelling list was written after seeing the 12 clips, so the first two rows are optimistic for new speech.

## Reproduce

Prepare a public set, run the evaluation and print the table:

```powershell
.\.venv\Scripts\python.exe scripts/prepare-speech-pilot.py en
.\.venv\Scripts\python.exe -m soniq evaluate recordings/public-pilot/en/manifest.jsonl --model small --language en --vad --summary-only --report reports/english-summary.json
.\.venv\Scripts\python.exe scripts/summarize-benchmarks.py reports/english-summary.json
```

Use `hi` or `hinglish` for the other sets; add `--download` the first time a model is used. Preparing the Hinglish set also needs PyArrow, which is not one of SONIQ's dependencies. Reports are never overwritten, and `--summary-only` leaves out paths and transcripts.
