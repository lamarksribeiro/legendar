# How Legendar works

Legendar is two processes. **mpv** opens, decodes and shows the video. **legendar**, in Rust, opens the same audio a second time, runs through it as fast as the CPU allows, and hands mpv a subtitle file that keeps growing ahead of the picture.

```mermaid
flowchart LR
    video([file or URL]) --> mpv
    video --> media[media.rs<br>audio only, 16 kHz mono]
    media --> listen[listen.rs<br>language, then speech]
    listen -- sentences --> app[app.rs<br>coordination]
    app -- batches of 12 --> translate[translate.rs]
    translate --> app
    app -- subtitles.srt --> mpv
    mpv <-- "JSON IPC" --> app
    ui[legendar.lua<br>interface] --- mpv
```

## The pieces

| File | Job |
|---|---|
| `src/main.rs` | Command line |
| `src/app.rs` | The event loop: reacts to the player, the listener, the translator and the menus; decides when to pause and when to refresh the subtitles |
| `src/media.rs` | Turns any input into 16 kHz mono samples with ffmpeg. For HLS it reads the playlist itself, picks the lightest variant that has the audio and downloads 8 segments at a time. Gives the sound twice: as recorded, and with the voice brought forward by FFmpeg's `dialoguenhance`. Surround sound uses the centre channel, where the dialogue is |
| `src/language.rs` | Tells which language is spoken: TinyASR's small identifier, and Whisper base on CTranslate2 when that one is not sure |
| `src/listen.rs` | Voice detection and transcription with TinyASR. Gives out sentences with word timing |
| `src/voice.rs` | Where a voice is heard, and which of the two sounds has it clearer: the one that is transcribed |
| `src/translate.rs` | One thread with the translation model loaded, dedicated or universal |
| `src/subtitles.rs` | Breaks sentences into cues of up to 2 lines and 42 columns and writes the `.srt` |
| `src/models.rs` | `models.json`, downloads and checksums |
| `src/player.rs` | Starts mpv and speaks its IPC protocol |
| `src/os/` | What Windows and Linux do differently: the channel to mpv, folders, child processes, the file dialog |
| `src/langs.rs`, `src/config.rs` | Languages; preferences and folders |
| `assets/ui/` | The interface, the keys and mpv's settings, compiled into the program |

## From opening a file to the first subtitle

1. mpv starts with `--no-config`, our settings and our interface, inside a private temporary folder.
2. When the file loads, `app.rs` looks for a subtitle track in the chosen language. If there is one, it is selected and nothing else happens.
3. Otherwise the listener starts. Unless it was chosen by hand or the site informs it, the language comes from the first 8 seconds of speech, or 16. If they leave doubt, as songs do, the larger model listens to up to 12 stretches of 10 seconds with a voice in them and adds up how sure it is of each language, until one is well ahead. That audio is not wasted: transcription starts with it.
4. Sentences are translated on their own, sent to the translator in batches of up to 12 for speed. If the video is already in the chosen language, translation is skipped.
5. The subtitle file is rewritten and reloaded. Reloading makes the text on screen blink, so it waits for a silence unless something new is due right now.

## Keeping up

Playback is held until 6 seconds of subtitles are ready, for at most 15 seconds, not counting downloads. Pressing play ends the wait. If the picture catches up with the subtitles, playback is held again under the same rule.

The recognizer may keep up to 20 seconds of audio before giving out a sentence. So “ready until” is the time heard minus 20 seconds, or the start of the first sentence still waiting for its translation, whichever comes first.

Changing the language increases a turn number. Work from older turns is dropped, including downloads. Sentences already heard are kept, so only the translation is redone.

## Between the interface and the program

The interface sends `script-message legendar <command> [argument]`: `hello`, `target`, `source`, `open`, `save` and others. The program answers with `script-message-to legendar state <json>`, sent only when something changes, `languages` and `saved`. See `on_asked` in `src/app.rs` and the end of `assets/ui/legendar.lua`.

mpv's events may arrive late. The state of the pause, for one, is always read again instead of trusted from the event: an old “not paused” would look like the viewer pressing play.

## Choices worth explaining

- **mpv as a separate process**, not libmpv: a crash in one side does not take the other, the version from the distribution is used, and any mpv option works.
- **A subtitle file**, not an overlay: size, position, delay, screenshots and `.srt` export come for free.
- **oneDNN** instead of Intel MKL, which is not open source.
- **Dedicated models only from English to four languages**: they scored clearly higher than the universal one (68.7 against 60.0 chrF into Portuguese). Going through English for other pairs was tried and brought no real gain.
