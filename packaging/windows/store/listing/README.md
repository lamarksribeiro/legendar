# Microsoft Store listing

What to paste in Partner Center. Texts: [English](en.md), [português](pt-BR.md), [español](es.md).

| Page | Field | Value |
|---|---|---|
| Pricing | Markets, price | All, free |
| Properties | Category | Photo & video |
| Properties | Privacy policy | `https://github.com/lamarksribeiro/legendar/blob/main/PRIVACY.md` |
| Properties | Website, support | `https://github.com/lamarksribeiro/legendar`, its `/issues` |
| Age ratings | Type | Utility or productivity; every question about content, purchases, sharing and location: no |
| Packages | File | `Legendar-<version>.msix`, built with the name and publisher shown under *Product identity* |

## Submission options: why `runFullTrust`

> Legendar is a desktop (Win32) program packaged as MSIX. It needs full trust to run mpv and FFmpeg, both inside the package, as child processes, to talk to mpv through a named pipe, and to open the video files the user chooses. It does not elevate, install services or drivers, or change system settings.

## Notes for certification

> No account is needed. To test: open Legendar, press Ctrl+O and choose any video with speech, or drop one on the window. The first time a language is used, its models (data, not code) are downloaded from Hugging Face, 240 to 340 MB to translate and 814 MB to hear it, or about 35 MB on lighter computers; the progress is on screen. Subtitles then appear in the language chosen in the subtitles menu (S). An Internet connection is only needed for that download.
> The package includes unmodified FFmpeg and mpv with our icon, under the GPL; licences and links to the source code are in THIRD_PARTY.md, inside the package.
