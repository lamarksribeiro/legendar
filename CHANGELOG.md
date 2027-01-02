# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the versions follow [Semantic Versioning](https://semver.org).

## [1.2.0] - unreleased

- Legendar now chooses by itself: the small, fast models for films and everything spoken, and the larger one for songs. A 12-minute film is ready in seconds again, instead of a minute and a half.
- It tells a song by what the site says, or by the sound. A film does not wait for it.
- *Accuracy* in the subtitles menu has *Automatic*, *High* and *Fast*. Everyone starts with *Automatic*.
- The larger model (814 MB) is downloaded only when there is a song to write down.
- A computer that was too busy for the larger model once is no longer kept from it forever.

## [1.1.0] - 2027-01-02

- Far better subtitles for songs and noisy scenes: a larger model, Whisper large-v3-turbo, now writes what is said in 24 languages, still on the processor and still on your computer. In 19 songs it caught 82% of the words, against 67% with the small models.
- It needs a processor with 8 threads and 8 GB of memory, and downloads 814 MB the first time. Lighter computers keep the small models, and one that turns out too slow goes back to them by itself.
- *Accuracy* in the subtitles menu changes from one to the other, as do `--precise` and `--fast`.
- With the larger model, subtitles begin where you resume a film and follow you when you jump, and the parts left behind are filled in later.
- Subtitles of songs appear with the voice, and are not written where nobody sings.
- A large download that is interrupted goes on from where it stopped.
- Translating and writing subtitles slow down much less when the computer is busy (Linux).
- Closing the window while subtitles were being written could crash the program.

## [1.0.2] - 2027-01-02

- Songs, and voices under music or noise, get far more subtitles: the voice is brought forward before it is transcribed, and fainter speech is heard too.
- Finds the spoken language of songs. When the first words leave doubt, a larger model (145 MB, downloaded only then) listens to more of the video.

## [1.0.1] - 2027-01-01

- YouTube links open reliably. The site refuses an address for a few seconds after giving it out, and Legendar gave up at once: the video did not open, or played without subtitles.
- Much faster subtitles for long YouTube videos, whose audio now downloads in pieces.
- Uses the spoken language YouTube informs, which helps with songs.
- Says that a link is being opened, and what to do when it cannot be.
- Audio that fails to open is reported as an error, not as a video where nobody speaks.
- Updated libraries.

## [1.0.0] - 2026-12-30

First version, for Windows and Linux.

- Subtitles written and translated ahead of playback, on the CPU, in 36 languages.
- Automatic detection of the spoken language, among 72.
- Local files, HLS streams and, with yt-dlp, video pages.
- Minimalist interface in English, Portuguese and Spanish.
- Uses the subtitles of the video when they are in the chosen language.
- Saves `.srt` files from the player or with `--export`.
- Windows installer with everything it needs, for one user and without an administrator.
- Works around an mpv 0.42 and NVIDIA bug on Wayland that closed the player when the first video was opened from the start screen.
