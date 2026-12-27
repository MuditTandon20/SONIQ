# SONIQ 0.3.0 for Windows

> Draft. No installer is published. To use SONIQ, build it from the source as the [README](../README.md) describes.

Speak in any app and the text appears where your cursor is. English, Hindi and Hinglish; Hindi is written in English letters. Speech is recognized on your computer and never uploaded.

## Use it

1. Click in the box where you want to write.
2. Hold **Caps Lock**, speak, and let go. The text is pasted there; SONIQ never presses Enter for you.
3. A short tap on Caps Lock still works as Caps Lock. You can choose another shortcut in Preferences.

A short see-through line at the bottom of the screen shows that SONIQ is ready. It turns into a moving waveform while SONIQ listens. Point at it to open the SONIQ window. The microphone is on only while you hold the key or use the button.

## Install

- Download `SONIQ_0.3.0_x64-setup.exe`. It is not code-signed, so Windows may show "Windows protected your PC". Compare the SHA-256 below before choosing *More info* and *Run anyway*.
- The speech model is a separate download that you start inside SONIQ. After that, no internet is needed.

| Model | Download | Word errors: English / Hindi / Hinglish | Time per sentence |
| --- | ---: | ---: | ---: |
| Swift (default) | 78 MB | 3.7% / 17–19% / 29% | about 1–2 s |
| Apex | 781 MB | 3.7% / 7.4% / 15.2% | about 7 s or more |
| Prime | 2.9 GB | see [BENCHMARKS](BENCHMARKS.md) | slower |

These numbers come from 30 sentences by one speaker on one laptop. Yours will differ.

## If no text appears

- "No sound from your microphone": open Windows Settings, System, Sound, Input. Choose your microphone, unmute it and raise its volume.
- "No speech heard": hold the key for the whole sentence. A Bluetooth headset may need a moment before it hears you.
- "Not typed. Click to copy": click the bar, then paste the text yourself.

## Limits

- Made for 64-bit Windows and tested only on one Windows 11 laptop.
- SONIQ does not type into password boxes, or into programs that run as administrator.
- Check the text before you send it, especially names and numbers.

## Licences

SONIQ is free and MIT licensed. It includes libraries made by others, among them two from Intel, under their own terms. The installer shows them first, and the texts are in the `licenses` folder of the installation.
