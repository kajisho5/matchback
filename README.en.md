<p align="center"><img src="docs/logo/icon.svg" width="128" alt=""></p>
<h1 align="center">matchback</h1>
<p align="center">Keep the live switching. Swap in the cameras' own recordings.</p>
<p align="center"><a href="https://github.com/kajisho5/matchback/releases/latest">Download</a>　<a href="README.md">日本語</a></p>

Drop in the folder your switcher recorded and the original files from your cameras. matchback finds which camera each file came from, lines it up to the frame, and builds a multicam timeline with every cut and angle as it was switched live. One click sends it to DaVinci Resolve Studio; FCPXML and Premiere XML can be written too.

Supported switchers so far: ATEM models that record ISO files with a `.drp`, such as the ATEM Mini Extreme ISO G2.

![A finished show](docs/images/ready.png)

- **No timecode needed.** Sound finds the rough position, pictures settle it to the frame.
- **Cameras are recognised by what they show.** File names and folders don't matter.
- **Silent cameras, broken recordings and split files are fine.** Gaps are filled with the switcher's own recording.
- **It says so when it isn't sure.** You then pick the camera, nudge the picture until both halves join, and confirm.
- **Your media is only read.** Nothing is changed, nothing is uploaded.

The app's interface is in Japanese.

**Requirements**: macOS 13 or later (Apple silicon and Intel), or Windows 10/11. Sending to DaVinci Resolve needs the Studio version, with Preferences > System > General > *External scripting using* set to *Local*.

**Tested with** a made-up show whose correct answer is known (4 cameras, 27 cuts, a drifting clock, a silent camera, 4K 29.97p, an interrupted recording): every frame within one frame, every cut correct, and no wrong frame in a render from DaVinci Resolve Studio 21.2 on Windows. **Not yet tested**: real switcher recordings, sending to Resolve on a Mac, importing into Premiere and the free Resolve.

[MIT](LICENSE). The bundled FFmpeg is LGPL 2.1 or later ([notices](THIRD-PARTY-NOTICES.md)). ATEM and DaVinci Resolve are products of Blackmagic Design, Premiere of Adobe; matchback is an independent personal project.
