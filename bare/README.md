# DOS games without Rust's std

Most programs of this repository are one `.EXE` with std in it, for a 386 or better with some megabytes. This folder is for the
other kind: a game that is packed on the PC for a small machine, with a loader in assembler, and perhaps a `no_std` image in Rust that the
loader brings into 32-bit protected mode. The adventure kit of [bevy-retro](https://github.com/kblood/bevy-retro/tree/main/kits/adventure)
is made so.

| | |
|---|---|
| `lib/modex.inc` | Mode X for a `.COM` program in NASM: 320x240, 256 colours, square dots, four planes |
| `lib/sb.inc` | sound on a Sound Blaster 2.0 or better, from a ring of 8-bit samples that the card reads for ever: no interrupt to answer, one asks where it is |
| `start/start.asm` | the whole way of such a program: finds the DPMI host, sets Mode X, goes to 32-bit code, draws a test card, calls back into real mode, ends. To copy |
| `start/sound.asm` | a tone by `sb.inc`, and how fast the card takes it |
| `start/probe.asm` | says whether a DPMI host answers, for looking for faults |
| `cwsdpmi` | the host CWSDPMI release 7 by Charles W Sandmann, unmodified, with its licence |
| `ship` | crate and program `dos-ship`: host, licence, the note to users and `RUN.BAT` into the folder of a game; the names of host and game are parameters |
| `test/card.py` | plays `start.asm` in DOSBox and compares every dot |
| `test/sound.py` | plays `sound.asm` on five of DOSBox's cards and measures the tone |

With NASM, Rust, Python 3 and DOSBox:

    python3 bare/test/card.py out          # out/card.png

A Rust program with std has Mode X in the crate `dos` (`dos::modex`), with pages, scrolling and copies by the card; see `examples/modex`.

A game in another repository can name `dos-ship` by git at a fixed commit and find this folder through cargo:
`cargo metadata` gives the `manifest_path` of `dos-ship`, and its folder's parent is this one.
