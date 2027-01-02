# Third-party software and models

Legendar is licensed under the [Apache License 2.0](LICENSE). It includes, links to, downloads or runs the following.

## In the repository

| What | License |
|---|---|
| [TinyASR](https://github.com/dkaraush/tinyasr), commit `c2e03f2`, with one addition (`Models::soften_vad`), in `vendor/tinyasr` | Apache-2.0 |
| `tests/data/fr.mkv`, speech from [FLEURS](https://huggingface.co/datasets/google/fleurs) by Google, sentences joined and re-encoded | CC BY 4.0 |
| `docs/images`, frames of *Tears of Steel*, (CC) Blender Foundation, [mango.blender.org](https://mango.blender.org) | CC BY 3.0 |

## Compiled into the program

| What | License |
|---|---|
| [CTranslate2](https://github.com/OpenNMT/CTranslate2), through [ct2rs](https://github.com/jkawamoto/ctranslate2-rs) | MIT |
| [oneDNN](https://github.com/uxlfoundation/oneDNN) | Apache-2.0 |
| [SentencePiece](https://github.com/google/sentencepiece) | Apache-2.0 |
| Rust crates listed in `Cargo.lock` | permissive licenses, mostly MIT or Apache-2.0; `cargo tree -f '{p} {l}'` prints each one |

`src/whisper.rs` follows the decoding rules of [Whisper](https://github.com/openai/whisper) by OpenAI and [faster-whisper](https://github.com/SYSTRAN/faster-whisper) by SYSTRAN, both MIT.

## Downloaded on first use

Addresses, versions and checksums are in [`models.json`](models.json).

| Model | License | Changes |
|---|---|---|
| [TinyASR](https://huggingface.co/TelegramMessenger/TinyASR) speech and language identification | Apache-2.0 | none |
| [Whisper base](https://huggingface.co/openai/whisper-base) by OpenAI, as [converted by Systran](https://huggingface.co/Systran/faster-whisper-base), only to identify languages | MIT | converted to CTranslate2 |
| [Whisper large-v3-turbo](https://huggingface.co/openai/whisper-large-v3-turbo) by OpenAI, as [converted by Zoont](https://huggingface.co/Zoont/faster-whisper-large-v3-turbo-int8-ct2) | MIT | converted to CTranslate2, int8 |
| [Silero VAD](https://github.com/snakers4/silero-vad) | MIT | none |
| [SMaLL-100](https://huggingface.co/alirezamsh/small100), as [converted by solavr](https://huggingface.co/solavr/small100-ctranslate2-int8) | MIT | converted to CTranslate2, int8 |
| [Opus-MT tc-big](https://github.com/Helsinki-NLP/Opus-MT) by the Language Technology Research Group at the University of Helsinki: [en→pt](https://huggingface.co/gabrielsmash/opus-mt-tc-big-en-pt-ct2-int8), [en→es](https://huggingface.co/CristianRojaas/opus-mt-tc-big-en-es-ct2-int8), [en→fr](https://huggingface.co/VoragoStudios/gct-opus-mt-tc-big-en-fr-ct2), [en→it](https://huggingface.co/VoragoStudios/gct-opus-mt-tc-big-en-it-ct2) | CC BY 4.0 | converted to CTranslate2 by the linked authors |

## Run as separate programs

[mpv](https://mpv.io), [FFmpeg](https://ffmpeg.org) and, when installed, [yt-dlp](https://github.com/yt-dlp/yt-dlp). On Linux they come from your distribution.

The Windows installer brings them in `bin`, as published by their projects. They stay separate programs under their own licenses; the text of the GPL is in `bin\LICENSE`.

| Program | License | Source code | Changes |
|---|---|---|---|
| mpv 0.42.0, [official build](https://github.com/mpv-player/mpv/releases/tag/v0.42.0) | GPL-2.0-or-later | [mpv v0.42.0](https://github.com/mpv-player/mpv/tree/v0.42.0) | icon and description of the `.exe` |
| FFmpeg 9.1 essentials, [built by Gyan Doshi](https://github.com/GyanD/codexffmpeg/releases/tag/9.1) | GPL-3.0-or-later | [FFmpeg 9.1](https://github.com/FFmpeg/FFmpeg/tree/n9.1); libraries listed by the builder | none |
| yt-dlp 2026.12.12, [official build](https://github.com/yt-dlp/yt-dlp/releases/tag/2026.12.12) | Unlicense; the `.exe` as a whole, GPL-3.0-or-later | [yt-dlp 2026.12.12](https://github.com/yt-dlp/yt-dlp/tree/2026.12.12) | none |

Versions and checksums are in [`packaging/windows/build.ps1`](packaging/windows/build.ps1).
