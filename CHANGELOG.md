# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the versions follow [Semantic Versioning](https://semver.org).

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
