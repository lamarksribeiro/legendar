<div align="center">

<img src="assets/icons/legendar.svg" width="96" alt="">

# Legendar

**A minimalist video player that writes and translates subtitles while you watch.**<br>
Everything runs on your computer. No account, no cloud, no graphics card.

[![CI](https://github.com/lamarksribeiro/legendar/actions/workflows/ci.yml/badge.svg)](https://github.com/lamarksribeiro/legendar/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-Apache--2.0-f5b83d)](LICENSE)

[Website](https://legendar.fracta.online) · [Português (Brasil)](README.pt-BR.md)

<img src="docs/images/player.jpg" alt="Legendar playing an English film with subtitles in Brazilian Portuguese">

</div>

Open a film, a clip or a link. Legendar listens ahead of what you are watching, finds out which language is spoken, and shows subtitles in the language you chose. Usually before the first line is said.

## Features

- **Subtitles in 36 languages** for videos spoken in 72, with the spoken language detected automatically.
- **Fast.** Small models write what is said: a 12-minute film is heard and translated in 5 seconds on a desktop Ryzen 7.
- **Hears songs too.** It notices that a video is a song and, on a computer with 8 threads and 8 GB of memory, changes to a larger model that understands singing.
- **Private.** The audio never leaves your machine. The network is only used to download language models, and for the videos you open from it.
- **Files and links**: anything mpv plays, HLS streams, and pages such as YouTube with [yt-dlp](https://github.com/yt-dlp/yt-dlp).
- **Respects good subtitles.** If the video already has them in your language, those are used. The generated ones are one click away.
- **What you expect from a player**: audio tracks, chapters, speed, subtitle size, height and delay, screenshots, resume where you stopped.
- **Saves `.srt` files**, from the menu or from the command line without opening a window.

<table>
<tr>
<td><img src="docs/images/languages.jpg" alt="Menu with the subtitle languages"></td>
<td><img src="docs/images/start.jpg" alt="Start screen"></td>
</tr>
</table>

## Install

Legendar runs on **Windows 10 and 11** and on **Linux**, on 64-bit x86 processors.

### Windows

Download [Legendar-Setup.exe](https://github.com/lamarksribeiro/legendar/releases/latest/download/Legendar-Setup.exe) and open it. Everything it needs comes along, and it does not ask for an administrator.

Or, in PowerShell:

```powershell
irm https://raw.githubusercontent.com/lamarksribeiro/legendar/main/scripts/install.ps1 | iex
```

The installer is not signed yet, so Windows may show “Windows protected your PC” when it comes from a browser: choose *More info*, then *Run anyway*. The `.sha256` file next to it lets you check the download first.

### Linux

It runs on Wayland and X11, and needs `mpv` and `ffmpeg`; `yt-dlp` is optional.

```sh
# 1. Arch                      # Debian, Ubuntu                 # Fedora (RPM Fusion for the full ffmpeg)
sudo pacman -S mpv ffmpeg      # sudo apt install mpv ffmpeg    # sudo dnf install mpv ffmpeg

# 2. Legendar, in ~/.local
curl -LO https://github.com/lamarksribeiro/legendar/releases/latest/download/legendar-x86_64-linux.tar.gz
tar xf legendar-x86_64-linux.tar.gz
./legendar-x86_64-linux/install.sh
```

To remove it: `./legendar-x86_64-linux/install.sh --uninstall`. For Arch there is also a [PKGBUILD](packaging/arch/PKGBUILD).

The first time you use a language, its models are downloaded: 240 to 340 MB to translate, and to hear it, 814 MB once for [24 of them](#how-good-is-it), or about 35 MB each for the others and on lighter computers. When the language is hard to tell, as in many songs, one more model of 145 MB helps to find it out.

## Use

Open Legendar from your applications menu and drop a video on it, or:

```sh
legendar film.mkv
legendar --to pt-BR https://example.com/stream/master.m3u8
legendar --to es --export film.es.srt film.mkv    # no window, just the subtitle file
legendar --from ja --to en film.mkv               # when you would rather not rely on detection
legendar --precise film.mkv                        # the larger model, whatever it is; --fast for the small ones
legendar --languages
```

The language you pick is remembered. The thin amber line under the seek bar shows how far the subtitles are ready. If you start before they are, playback waits a moment; press <kbd>Space</kbd> to play anyway.

| Key | | Key | |
|---|---|---|---|
| <kbd>Space</kbd> | play, pause | <kbd>S</kbd> | subtitles menu |
| <kbd>←</kbd> <kbd>→</kbd> | 5 seconds (<kbd>Shift</kbd>: 1 minute) | <kbd>C</kbd> | subtitles on, off |
| <kbd>J</kbd> <kbd>L</kbd> | 10 seconds | <kbd>A</kbd> | audio menu |
| <kbd>↑</kbd> <kbd>↓</kbd>, wheel | volume | <kbd>O</kbd> | settings menu |
| <kbd>M</kbd> | mute | <kbd>+</kbd> <kbd>-</kbd> | subtitle size |
| <kbd>F</kbd>, double click | full screen | <kbd>Z</kbd> <kbd>X</kbd> | subtitle delay |
| <kbd>[</kbd> <kbd>]</kbd> | speed (<kbd>Backspace</kbd>: normal) | <kbd>Ctrl</kbd> <kbd>S</kbd> | save the subtitles as `.srt` |
| <kbd>,</kbd> <kbd>.</kbd> | frame by frame | <kbd>Shift</kbd> <kbd>S</kbd> | screenshot |
| <kbd>PgUp</kbd> <kbd>PgDn</kbd> | chapters | <kbd>Ctrl</kbd> <kbd>O</kbd> / <kbd>V</kbd> | open file / paste link |

*Accuracy*, in the subtitles menu, is *Automatic*: songs get the larger model, where the computer can keep up with it, and everything else gets the small ones. *High* always uses the larger model, and *Fast* never does.

The interface is in English, Portuguese and Spanish, following the system.

## Languages

**Subtitles:** English, Chinese, Hindi, Spanish, Arabic, French, Bengali, Portuguese (Brazil), Russian, Indonesian, Urdu, German, Japanese, Vietnamese, Turkish, Korean, Italian, Persian, Tamil, Thai, Polish, Ukrainian, Dutch, Romanian, Greek, Czech, Swedish, Hungarian, Hebrew, Danish, Finnish, Norwegian, Slovak, Bulgarian, Croatian, Serbian.

**Spoken:** all of the above and 36 more; `legendar --languages` lists them. A few can only be subtitled in the language spoken, because the translator does not know them.

English into Portuguese, Spanish, French and Italian uses a dedicated model for each pair. Every other combination uses one universal model.

### How good is it?

Good enough to follow a film, not to replace a translator. Expect mistakes in names, songs, slang, overlapping voices and loud scenes.

Words caught of what is said or sung, with the right ones among those written in brackets:

| | High accuracy | Fast |
|---|---|---|
| 19 songs in five languages | 82% (88%) | 67% (81%) |
| *Tears of Steel* | 86% (75%) | 76% (85%) |

The larger model hears more, and now and then writes something nobody said. It is used for the 24 languages where it did better than the small ones, or as well, on a short test: Chinese, Croatian, Czech, Danish, Dutch, English, Finnish, French, German, Greek, Hungarian, Indonesian, Italian, Japanese, Korean, Norwegian, Polish, Portuguese, Russian, Slovak, Spanish, Swedish, Turkish and Vietnamese.

Translation, measured on the short film *Tears of Steel* against its official subtitles (chrF, higher is better):

| English to | Portuguese | Italian | Spanish | French | Dutch | German | Russian | Polish | Japanese |
|---|---|---|---|---|---|---|---|---|---|
| chrF | 68.7 | 68.3 | 66.1 | 59.3 | 58.5 | 55.5 | 49.1 | 48.7 | 22.2 |

That is one short film, so take it as an indication. Scores are not comparable between scripts, but Japanese is clearly the weakest here.

### How fast is it?

*Tears of Steel* (12 min 14 s), local file, Ryzen 7 7700 without using a graphics card, models already downloaded:

| | Time for the whole film | Peak memory |
|---|---|---|
| English → Portuguese, automatic | 5.1 s | 441 MB |
| English → Japanese, automatic | 5.3 s | 605 MB |
| English → Portuguese, high accuracy | 85 s | 1.5 GB |

On a stream it also depends on the server: the audio is fetched ahead of the picture.

## Limitations

- No macOS version yet.
- Live broadcasts are not supported: Legendar needs to hear a little into the future.
- Jumping to a part that was not heard yet takes a few seconds: with high accuracy, Legendar goes there at once; with the small models it gets there from the beginning.
- Videos with DRM (Netflix, Prime Video, Disney+…) cannot be opened.
- HDR is shown as SDR on Wayland with an NVIDIA card, to avoid [a crash](https://github.com/mpv-player/mpv/issues/18868). To try it anyway, put `target-colorspace-hint=auto` in the configuration file below.
- Speakers are not identified, and sounds are not described.

## Configuration

Legendar uses mpv underneath, with its own settings and interface, and leaves your mpv configuration alone. To change something, put [mpv options](https://mpv.io/manual/stable/#options) in `~/.config/legendar/mpv.conf`, or `%APPDATA%\legendar\mpv.conf` on Windows:

```ini
sub-font=Inter
sub-color="#FFE9A8"
hwdec=no
```

For a single run, add them after `--`: `legendar film.mkv -- --fullscreen`.

Models are kept in `~/.local/share/legendar/models`, or `%LOCALAPPDATA%\legendar\models` on Windows, and can be deleted at any time.

## Build from source

You need a recent stable [Rust](https://rustup.rs), a C++ compiler, CMake 3.24 or newer, Make and the Wayland development files (`libwayland-dev` on Debian and Ubuntu).

```sh
git clone https://github.com/lamarksribeiro/legendar
cd legendar
cargo build --release      # the first build compiles the translation engine and takes several minutes
./scripts/install.sh
```

On Windows, with Visual Studio (C++ and CMake), 7-Zip and Inno Setup 6, `packaging\windows\build.ps1` builds the program and its installer in `dist`.

[How it works](docs/architecture.md) · [Contributing](CONTRIBUTING.md) · [Changelog](CHANGELOG.md)

## Credits

Legendar stands on [Whisper](https://github.com/openai/whisper) and [TinyASR](https://github.com/TelegramMessenger/TinyASR) for speech, [CTranslate2](https://github.com/OpenNMT/CTranslate2) with [SMaLL-100](https://huggingface.co/alirezamsh/small100) and [Opus-MT](https://github.com/Helsinki-NLP/Opus-MT) for translation, [Silero VAD](https://github.com/snakers4/silero-vad), [mpv](https://mpv.io) and [FFmpeg](https://ffmpeg.org).

Images: *Tears of Steel*, (CC) Blender Foundation, [mango.blender.org](https://mango.blender.org).

[Apache License 2.0](LICENSE). Models and libraries have their own licenses: see [THIRD_PARTY.md](THIRD_PARTY.md).
