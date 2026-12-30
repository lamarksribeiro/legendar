# Security

Please report vulnerabilities privately, with **Security → Report a vulnerability** on GitHub, and not in a public issue. Only the latest release receives fixes.

Worth knowing: media files and streams are parsed by the mpv, FFmpeg and yt-dlp installed on your system, so keep them up to date. Models are downloaded over HTTPS and refused if their SHA-256 differs from the one in `models.json`.
