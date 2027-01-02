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
| `src/song.rs` | Tells songs from everything else by the sound |
| `src/listen.rs` | Chooses the recognizer. Voice detection and transcription with the small one, TinyASR. Gives out sentences with word timing |
| `src/precise.rs` | Transcription with the larger one: feeds it windows, breaks what it says into sentences, and keeps out what nobody said |
| `src/whisper.rs` | Whisper large-v3-turbo on CTranslate2: spectrogram, decoding, the time of each word |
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

## Two recognizers

The small one, TinyASR, runs on anything and misses a good part of what is sung. The larger one, Whisper large-v3-turbo in int8, goes through a video about 8 times faster than it plays on a Core i5-12400F, with 1.5 GB of memory for the whole program. It hears more of a film too, but makes things up in its noisy scenes and takes more than ten times as long, so by default it is kept for songs. It also takes a computer with 8 threads, AVX2 and 8 GB, and one of the languages where it was the better of the two or as good. If the first three windows take more than 80% of the time they last, or the first one much more, the small one takes over from there. It then also does the other songs, until the program is closed or *Accuracy* is changed in the menu: a computer that was busy once is not slow forever.

| Words caught (and right among those written) | Small | Larger |
|---|---|---|
| 12 songs in English, Spanish, French and German | 70% (81%) | 83% (88%) |
| 7 Brazilian songs | 64% (79%) | 80% (88%) |
| *Tears of Steel* | 76% (85%) | 86% (75%) |

### Telling a song

A video that the site files under music is a song. Otherwise the sound decides (`src/song.rs`), in stretches of 20 seconds, each with a score made of three measures:

- how much of the time is quiet: speech has pauses;
- how well the sound repeats itself 1.2 to 5 seconds later: music has a beat;
- how many of its tones stay where they are for 0.14 s: notes are held, and the pitch of speech always moves.

What counts is the middle score of up to 15 stretches. In a file they are spread from beginning to end, because a film may begin and end with songs; through the network they are the first 5 minutes. The weights were learned from 52 recordings. On 97 others, the program found 85 of 87 songs and took none of 10 films, talks and interviews for one. It takes less than a second for a file. Action scenes where the music covers the voices count as songs, which does no harm.

A film does not wait for the answer. While it is not known, the small recognizer writes, and if it turns out to be a song, the larger one begins again with the same sound.

### What was compared

The languages come from a minute and a half of [FLEURS](https://huggingface.co/datasets/google/fleurs) in each, read aloud. The larger one won clearly in Danish, Finnish, Norwegian, Slovak and Japanese, and lost in Arabic, Bulgarian, Hebrew, Hindi, Persian, Romanian, Serbian, Thai and Ukrainian, which stay with the small one. So do those that were not compared.

Three things about Whisper are worth knowing:

- **It makes things up over music and silence.** A recording with a voice in less than 10% of it has to yield 15 different words before any is believed. Stock phrases (“Thank you.”) and loops are dropped where no voice is heard within 15 seconds, and so are the subtitle credits it learned by heart. Eighteen instrumental recordings give no text at all. The noisy stretches of a film between one line and the next still give a few short ones.
- **The end of a word is exact, its beginning is not**: it spreads over the silence before. The first word of a sentence starts at most 0.25 s before it ends.
- **It hears the sound as recorded**, not with the voice brought forward: that is how it was trained.

## Keeping up

Playback is held until 6 seconds of subtitles are ready, for at most 15 seconds, not counting downloads. Pressing play ends the wait. If the picture catches up with the subtitles, playback is held again under the same rule.

The small recognizer may keep up to 20 seconds of audio before giving out a sentence. So “ready until” is the time heard minus 20 seconds, or the start of the first sentence still waiting for its translation, whichever comes first. The larger one gives out everything up to where its last window ended.

The small recognizer gets through a film in seconds, so it always begins at the beginning. So does a video that may still turn out to be a song. The larger one begins where the viewer is, and when the picture jumps more than 45 seconds past what it is about to hear, or back to a part it skipped, it goes there. The parts it has heard are remembered (`covered` in `src/app.rs`), and when it reaches the end it goes back to fill the holes.

Changing the language increases a turn number. Work from older turns is dropped, including downloads. Sentences already heard are kept, so only the translation is redone.

## Between the interface and the program

The interface sends `script-message legendar <command> [argument]`: `hello`, `target`, `source`, `open`, `save` and others. The program answers with `script-message-to legendar state <json>`, sent only when something changes, `languages` and `saved`. See `on_asked` in `src/app.rs` and the end of `assets/ui/legendar.lua`.

mpv's events may arrive late. The state of the pause, for one, is always read again instead of trusted from the event: an old “not paused” would look like the viewer pressing play.

## Choices worth explaining

- **mpv as a separate process**, not libmpv: a crash in one side does not take the other, the version from the distribution is used, and any mpv option works.
- **A subtitle file**, not an overlay: size, position, delay, screenshots and `.srt` export come for free.
- **oneDNN** instead of Intel MKL, which is not open source.
- **Dedicated models only from English to four languages**: they scored clearly higher than the universal one (68.7 against 60.0 chrF into Portuguese). Going through English for other pairs was tried and brought no real gain.
