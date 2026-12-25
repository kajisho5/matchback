import type { Words } from "./index";

export const en: Words = {
  title: "matchback: swap a live-switched show for the camera originals",
  description:
    "Add your ISO or PGM recording and the camera originals, and get a multicam timeline with every cut as it was switched, using the original clips. For DaVinci Resolve and Premiere Pro. Free for Mac and Windows.",
  headline: [["Keep the", "live switching."], ["Swap in the", "camera originals."]],
  lead: "Add the switcher recording and the clips from your cameras. matchback builds a multicam timeline with every cut and angle exactly as it was switched, using the originals.",
  iso: "ISO recording",
  original: "Camera original",
  compare: "Divider between the ISO recording and the original",
  mac: "Download for Mac",
  windows: "Download for Windows",
  systems: "Free. macOS 13 or later, Windows 10 and 11.",
  pick: "On the GitHub page that opens, choose the file ending in .dmg for Mac or .exe for Windows.",
  steps: [
    {
      title: "Drop the recording and the clips",
      text: "The ISO recording, and the clips from every camera. Without an ISO recording, the PGM file alone is enough. Keep the file names as they are. Cameras are identified for you.",
      alt: "The first screen of matchback, with a drop area for the switcher recording on the left and one for the camera originals on the right",
    },
    {
      title: "Let it sync",
      text: "Audio finds the rough position, and the picture locks it to the frame. Each camera switches to its originals as soon as it is synced.",
      alt: "All cameras synced. The left half of the monitor is PGM, the right half is the camera original, joined into one picture",
    },
    {
      title: "Send it to DaVinci Resolve",
      text: "One click adds a multicam timeline you can edit. The audio stays as it was in PGM.",
      alt: "The timeline in DaVinci Resolve, with 23 multicam cuts above the PGM audio",
    },
  ],
  questions: [
    { q: "Does it work with the free DaVinci Resolve?", a: "Yes. Sending with one click needs DaVinci Resolve Studio. For the free version, export a file and import it in DaVinci." },
    { q: "And Premiere Pro?", a: "Export a file for Premiere and import it. It holds two sequences: a multicam sequence, and one with a track for each camera." },
    { q: "What if the timecode doesn’t match?", a: "It still syncs. A clip that can’t be synced automatically is marked “Review”, and you can line it up by hand." },
    { q: "Are my files changed?", a: "No, they are only read. Nothing is written to your media folders, and nothing is uploaded." },
    { q: "Which switchers are supported?", a: "For ISO recordings, ATEM models that save a .drp file, such as the ATEM Mini Extreme ISO G2. From a PGM recording alone, any switcher works." },
    { q: "What if I have no ISO recording?", a: "matchback finds each cut and its camera from the PGM file. Dissolves, PinP and parts with titles on top keep the PGM picture." },
    { q: "Windows says it protected my PC", a: "Choose “More info”, then “Run anyway”." },
    {
      q: "How has it been tested?",
      a: "With a made-up show whose correct answer is known, every frame lands within one frame. Recordings from a real switcher, sending to DaVinci from a Mac, and importing into Premiere Pro and the free DaVinci Resolve have not been tested yet.",
      link: { text: "What has been tested", href: "https://github.com/kajisho5/matchback/blob/main/README.en.md#what-has-been-tested" },
    },
  ],
  report: "Report a problem",
  other: "日本語",
  notice:
    "ATEM and DaVinci Resolve are products of Blackmagic Design, and Premiere Pro is a product of Adobe. matchback is an independent personal project with no connection to either company. The footage is a made-up recital created for testing.",
  missing: { title: "Page not found", back: "Go to matchback" },
};
