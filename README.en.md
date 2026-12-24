<p align="center"><img src="brand/app-icon.svg" width="128" alt="matchback app icon"></p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/logo/matchback-wordmark-white.svg">
    <img src="brand/logo/matchback-wordmark-black.svg" height="48" alt="matchback">
  </picture>
</p>

<p align="center"><b>Keep the live switching. Swap in the cameras' own recordings.</b><br>
Drop in an ISO recording and the camera originals; get a multicam timeline, matched to the frame, straight into DaVinci Resolve. Free, for Mac and Windows.</p>

<p align="center">
  <a href="https://github.com/kajisho5/matchback/releases/latest"><b>Download</b></a> ·
  <a href="README.md">日本語</a>
</p>

<p align="center">
  <a href="https://github.com/kajisho5/matchback/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/kajisho5/matchback/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/kajisho5/matchback/releases/latest"><img alt="Latest version" src="https://img.shields.io/github/v/release/kajisho5/matchback?label=version&color=111113"></a>
  <a href="LICENSE"><img alt="License" src="https://img.shields.io/badge/license-MIT-111113"></a>
</p>

![A finished show: the left half is the switcher's recording, the right half the camera original, joined into one picture](docs/images/ready.png)

Drop in the folder your switcher recorded and the original files from your cameras. matchback finds which camera each file came from, lines it up to the frame, and builds a multicam timeline with every cut and angle as it was switched live. One click sends it to DaVinci Resolve Studio; FCPXML and Premiere XML can be written too.

Supported switchers so far: ATEM models that record ISO files with a `.drp`, such as the ATEM Mini Extreme ISO G2.

- **No timecode needed.** Sound finds the rough position, pictures settle it to the frame.
- **Cameras are recognised by what they show.** File names and folders don't matter.
- **Silent cameras, broken recordings and split files are fine.** Gaps are filled with the switcher's own recording.
- **It says so when it isn't sure.** You then pick the camera, nudge the picture until both halves join, and confirm.
- **Your media is only read.** Nothing is changed, nothing is uploaded.

The app's interface is in Japanese.

**Requirements**: macOS 13 or later (Apple silicon and Intel), or Windows 10/11. Sending to DaVinci Resolve needs the Studio version, with Preferences > System > General > *External scripting using* set to *Local*.

**Tested with** a made-up show whose correct answer is known (4 cameras, 27 cuts, a drifting clock, a silent camera, 4K 29.97p, an interrupted recording): every frame within one frame, every cut correct, and no wrong frame in a render from DaVinci Resolve Studio 21.2 on Windows. **Not yet tested**: real switcher recordings, sending to Resolve on a Mac, importing into Premiere and the free Resolve.

[MIT](LICENSE). The bundled FFmpeg is LGPL 2.1 or later ([notices](THIRD-PARTY-NOTICES.md)). ATEM and DaVinci Resolve are products of Blackmagic Design, Premiere of Adobe; matchback is an independent personal project.
