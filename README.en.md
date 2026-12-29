<p align="center"><img src="brand/app-icon.svg" width="128" alt="matchback app icon"></p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/logo/matchback-wordmark-white.svg">
    <img src="brand/logo/matchback-wordmark-black.svg" height="48" alt="matchback">
  </picture>
</p>

<p align="center"><b>Keep the live switching. Swap in the camera originals.</b><br>
Add your switcher recording and the clips from your cameras. Get a multicam timeline, synced to the frame, for DaVinci Resolve or Premiere Pro. Free, for Mac and Windows.</p>

<p align="center">
  <a href="https://github.com/kajisho5/matchback/releases/latest"><b>Download</b></a> ·
  <a href="https://kajisho5.github.io/matchback/en/">Website</a> ·
  <a href="#how-to-use-it">How to use it</a> ·
  <a href="#troubleshooting">Troubleshooting</a> ·
  <a href="README.md">日本語</a>
</p>

<p align="center">
  <a href="https://github.com/kajisho5/matchback/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/kajisho5/matchback/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/kajisho5/matchback/releases/latest"><img alt="Latest version" src="https://img.shields.io/github/v/release/kajisho5/matchback?label=version&color=111113"></a>
  <a href="LICENSE"><img alt="License" src="https://img.shields.io/badge/license-MIT-111113"></a>
</p>

![All cameras synced: the left half of the monitor is PGM, the right half is the camera original, joined into one picture](docs/images/ready-en.png)

## What it does

Even when your switcher records ISO files, the best picture is still inside the cameras. Swapping it in by hand is slow: every camera started recording at a different moment, and none of the cuts line up.
matchback takes the recording folder and the originals, and builds a multicam timeline with every cut and angle exactly as it was switched, using the originals. One click sends it to DaVinci Resolve Studio.

It works from either of these:

- **An ISO recording**: ATEM models that save a `.drp` file with it, such as the ATEM Mini Extreme ISO G2
- **Only a PGM recording**: any switcher or recorder. matchback compares the PGM picture with the originals to find each cut and its camera

What you get:

- **No matching timecode needed.** Audio finds the rough position, and the picture locks it to the frame.
- **Cameras are identified for you.** Add the clips from every camera at once, with their original names.
- **No ISO recording needed.** Cuts are found from a single PGM file. Dissolves, PinP and parts with titles on top keep the PGM picture.
- **Silent clips, interrupted recordings and split files are fine.** Parts with no original keep the ISO or PGM recording.
- **It says so when it isn't sure.** A clip it can't place is marked “Review”, never “synced”.
- **Your files are only read.** Nothing is changed or uploaded.

The app is in English and Japanese, and follows your computer's language.

## Install

| | |
|---|---|
| Mac (macOS 13 or later, Apple silicon and Intel) | Open `matchback_…_macos.dmg` and drag matchback to Applications |
| Windows 10 and 11 | Run `matchback_…_x64-setup.exe`. If you see “Windows protected your PC”, choose “More info”, then “Run anyway” |

When a new version is out, a button appears at the top of the window. One click updates the app.

## How to use it

1. **Drop the switcher recording on the left.** For an ATEM ISO recording, that is the top folder, the one with the `.drp` file in it. Without an ISO recording, drop the PGM file.
2. **Drop the camera originals.** Folders from every camera can go in together.
3. **Press Send to DaVinci.** The timeline is added to the open project. If DaVinci is not running, it opens and creates a new project.

If an ISO recording has audio, you can export without a PGM video or camera originals. Choose “Separate camera WAV files” for WAVs with matching video names in `Audio Source Files`, or “Audio in ISO videos” for audio embedded in `Video ISO Files`. To avoid doubling the mix, only the longest ISO video recording has audio enabled on the edit timeline. Without a PGM video, sections that require the PGM picture, such as composites, are blank.

For DaVinci, choose the audio when sending or exporting. The default puts audio on separate tracks. Camera WAV files stay on the edit timeline only. For other sources, choose “Multicam with audio inside and on separate tracks” to include audio in each angle too. If the multicam clip will not open, “One track per camera (no multicam)” stacks the synced cameras without switcher cuts. With “PGM + camera originals”, only PGM audio starts enabled. Enable the camera audio clips you want to use. Send again to get a new timeline. Existing timelines stay unchanged.

In the monitor, the ISO recording (or PGM, without one) is on the left and the original on the right. When the picture runs unbroken across the wipe, the clip is in sync.

A clip that can't be synced automatically turns orange and is marked “Review”. Choose its camera on the right, use Offset until the two halves join, and press Set This Position. Get within 0.3 seconds, and matchback finds the exact frame.

The full guide is in the app, under Help.

### Premiere Pro, and the free DaVinci Resolve

Choose File > Export for Premiere… or Export for DaVinci…, then import that file in your editing software. The Premiere file holds two sequences: a multicam sequence, and one with a track for each camera.

### Main shortcuts

| Key | |
|---|---|
| Space | Play / stop |
| ← → (Shift: 1 second) | Back / forward 1 frame |
| ↑ ↓ | Previous / next cut |
| Alt (Option on a Mac)+← → (Shift: 1 second) | Move the selected clip 1 frame |
| W | Wipe compare |
| Ctrl+S (⌘S on a Mac) | Save the project |

## Troubleshooting

**Sending to DaVinci doesn't work.** In DaVinci, open Preferences > System > General, set “External scripting using” to “Local”, and save.

**You use the free DaVinci Resolve.** It can't be controlled by other apps. Choose Export for DaVinci…, then in DaVinci choose File > Import > Timeline….

**A clip doesn't sync.** Clips with little motion, or clips the switcher recording never shows, are marked “Review”. Line them up by hand as above, or press Don't Use This Clip to keep the ISO or PGM recording in that part.

**Many parts stay on PGM.** When working from PGM alone, a show with titles or a logo on screen all the time leaves few parts that can be replaced.

Still stuck? Choose Help > Report a Problem… in the app.

## What has been tested

Tests use a made-up show whose correct answer is known: 4 cameras, 27 cuts, a drifting clock, a clip without audio, 4K at 29.97p and an interrupted recording.

- Over 9,000 frames, nothing is more than one frame off, and every cut matches. This is checked on every change.
- The same show as XDCAM MXF (1080i), AVCHD MTS (1080i) and 10-bit 4:2:2 HEVC also syncs, and passes the same check.
- A render from DaVinci Resolve Studio 21.2 on Windows had no wrong frame.
- A one-hour recording with 261 cuts stays within one frame throughout.

Not tested yet:

- Recordings from a real switcher, with clips from real cameras
- Sending to DaVinci from a Mac
- Importing into Premiere Pro and the free DaVinci Resolve

## Development

The core is Rust, the interface is React, and the shell is Tauri 2. The notes in [AGENTS.md](AGENTS.md) and [docs/](docs/) are in Japanese.

## License

[MIT](LICENSE). The bundled FFmpeg is LGPL 2.1 or later ([third-party notices](THIRD-PARTY-NOTICES.md)).

ATEM and DaVinci Resolve are products of Blackmagic Design, and Premiere Pro is a product of Adobe. matchback is an independent personal project with no connection to either company.
