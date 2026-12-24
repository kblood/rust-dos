# Test on MiSTer's 486 cores

For the lane that runs the bench. The `I586` programs have run on both cores; the figures so far are at the end. What is said
about the cores was read in their source code, or is their author's claim where it says so.

## What to put where

| | TetriumDX | z486 |
|---|---|---|
| Project | [ao486_TetriumDX_MiSTer](https://github.com/ZbuntowanyKamulec/ao486_TetriumDX_MiSTer) | [z486_MiSTer](https://github.com/nand2mario/z486_MiSTer) |
| Core | `releases/stable/ao486_TetriumDX_20261220.rbf`, SHA-256 `20b56b5e…3830fef` | `z486_20261211.rbf` from its releases page |
| Place for the core | `_Computer` | `_Computer` |
| Place for the disk and the BIOS files | `games/ao486` | `games/Z486` |
| BIOS | **`boot0.rom` of 2026-11-20 or newer**, from its `releases` folder; an older one hangs in waits. This replaces plain ao486's file, so keep a copy | `boot0.rom` and `boot1.rom` from the same release |
| Memory | 256 MB (menu; 16 MB is enough for this job) | 64 MB (menu); needs an SDRAM module |
| Menu | the disk as IDE 0-0, start from the hard disk | the same |
| Also needed | | MiSTer main of 2026-08-23 or newer |

The disk is `dist/rust-dos.vhd` (32 MB, raw, made by `cargo xtask build`). MiSTer takes it as it is: 16 heads, 63 sectors.
**Mount a fresh copy for every run.** It is written to, and results of the last run would stay on it.

## What happens

The disk starts FreeDOS, and `AUTOEXEC.BAT` runs `JOB.BAT`. No key is needed and nothing makes a sound. At the end the text
screen shows the list of exit codes and `RUST-DOS-JOB-FINISHED`.

**Is it done?** The whole mark is on the disk only when it is true, so this works from Linux while the core runs:

    grep -a -c RUST-DOS-JOB-FINISHED /media/fat/games/<folder>/<name>.vhd     # 0: not yet

A program that hangs stops everything after it. `OUT/SUMMARY.TXT` then ends with `NAME started:` without an exit code. Allow
15 minutes.

**Results.** Fetch the disk and unpack its folder `OUT` on the PC:

    cargo xtask undisk rust-dos.vhd results OUT

| File in `OUT` | |
|---|---|
| `SUMMARY.TXT` | each program with its exit code. All must be 0 |
| `MACHINE.TXT` | DOS version and memory |
| `TEST586`, `TEST486`, `TESTSX` | self-test, then the speed of whole numbers, floats, memory and copying to the card |
| `DEVICES` | which screens the card offers, and whether they show what was sent |
| `PICS586`, `PICS486`, `PICSSX` | twenty pictures, their checksums beside the PC's, and once more read back from the card |
| `VIEW1` to `VIEW4` | timed runs of the four views, 320x200, 60 frames |
| `SPLIT1`, `SPLIT3` | views 1 and 3 with the drawing taken apart |
| `LOW1`, `LOW3` | views 1 and 3 with the setting for slow machines |
| `DX1`, `SX1` | view 1 with code for a 486 with and without FPU |
| `BIG`, `BIGVESA` | view 1 at 640x480, through the ET4000's own register and through the VESA BIOS |

Each is a file `NAME.TXT`.

**The game Skiff** has its own disk: `cargo xtask boot tools/boot/SKIFF.BAT skiff.vhd SKIFF.EXE`. It plays by itself.

| File in `OUT` | |
|---|---|
| `CHECK` | 40 pictures without a screen. `last_picture=ca6cd820`, as on the PC |
| `LOOK` | 500 pictures on the VGA screen: something to look at |
| `BENCH` | 400 timed pictures at 320x200: `fps`, `ms_draw`, `ms_show` |
| `BENCHBIG` | 100 at 640x480 |

Beside each `NAME.TXT` is a `NAME.LOG`, with the milliseconds since the start: `started`, `opening the screen`, `screen …`, `first picture
drawn`, `first picture shown`, the results, `ended`. After a hang its last line tells where. Then type `SKIFF` to play; Esc or Ctrl+C ends.

## Other work

`JOB.BAT` is a text file, one line for each program: `call T NAME PROGRAM WORDS`. For another list, or more files:

    cargo xtask boot my-job.bat my-disk.vhd [file ...]

| Command | |
|---|---|
| `SELFTEST time [FILE]` | checks, then speed |
| `CITY check [log FILE]` | the twenty pictures; exit code 0 only if all are right |
| `CITY [640x480] [view 1-5] [low] [split] frames N [log FILE]` | N frames as fast as they come, without waiting for the display |
| `CITY 640x480 vesa frames N` | the same through the VESA BIOS instead of the ET4000's own register |

The programs exist three times: `I586` (Pentium code), `I486DX` (486 with FPU, for these two cores) and `I486SX` (no FPU).

A timed run writes one `name=value` a line. Times are milliseconds from the PC's timer chip (0.84 µs steps).

| Name | |
|---|---|
| `size`, `screen` | what was really shown: `vga`, `et4000`, `vesa-banks` or `vesa-linear`. If 640x480 is not possible, a sentence says so and it is 320x200 |
| `frames`, `ms`, `fps` | the timed frames. The first picture is not counted; `start_ms` is the time up to it |
| `frame_rules_ms` | Bevy with the movement of 672 cars and people |
| `frame_finding_ms`, `frame_drawing_ms` | the picture, drawn in normal memory |
| `frame_edges_ms`, `frame_filling_ms` | parts of the drawing, only with `split`, which costs a little time itself |
| `frame_copying_ms`, `copy_kb_per_s` | only the copy from there to the card |
| `last_faces`, `last_rows`, `last_runs`, `last_pieces`, `last_textured_pixels`, `last_flat_pixels`, `last_open_pixels` | work in the last picture; the same on every machine |
| `last_drawn`, `last_on_card` | checksums of the last picture. Both must be equal, and the same for all three kinds of program with the same words |

## What the cores can do

| | TetriumDX (`e32f0a8c`) | z486 (`827bf00c`, processor `f150aef3`) |
|---|---|---|
| Clock | 75 MHz (90 in the other build) | 85 MHz |
| Instructions | 486 with FPU | 486 with FPU |
| `BSWAP`, `XADD`, `CMPXCHG` | yes | yes |
| `CPUID` | yes: "GenuineIntel", 486, only the FPU bit | **no**: an invalid instruction |
| `CMPXCHG8B`, `RDTSC`, `CMOV`, MMX | no | no |
| Card | ET4000 with Tseng's BIOS: VESA in banks, no linear frame buffer | the same BIOS file |
| 3D card | no | a Voodoo interface is in the source, switched off for MiSTer |
| Quake, Doom (author's claims) | 16.5 and 50.6 fps | 11.7 and 42.4 fps |

- **Our `i586-dos` programs hold none of the missing instructions** (all of them were disassembled), and they run on both.
  `i386-486dx-dos` has its instructions chosen and ordered for a 486. Which one is faster is a question for this bench.
- z486's FPU computes `FYL2X` and `F2XM1` right to four or five digits only, so exponentials and logarithms are now software
  everywhere. It adds, multiplies and divides to about 53 of the 64 bits. SELFTEST's "float operations" may fail there for that
  reason; it is right on TetriumDX and in the emulators.
- TetriumDX: 32 KB data cache in lines of 128 bytes, a division costs 36 cycles, a multiplication 4, a mispredicted jump 8.
- Rust's own search for processor features used `CPUID`. It is switched off for DOS now.
- z486 answers `Z486` at the ports 888Ah to 888Dh.

## Figures so far

Measured by the bench lane, `I586` programs of 12:53, one run each, pictures a second:

| CITY | TetriumDX, 75 MHz | z486, 85 MHz | z486fast23, 100 MHz |
|---|---|---|---|
| 320x200 view 1 | 7.59 | 7.05 | 7.73 |
| view 2 | 14.43 | 14.07 | 15.28 |
| view 3 | 8.56 | 8.46 | 8.92 |
| view 4 | 4.87 | 4.24 | 4.78 |
| view 1, `low` | **12.31** | 11.70 | 12.85 |
| view 2, `low` | 18.28 | 18.14 | |
| view 3, `low` | 10.64 | 10.71 | |
| 640x480 view 1 | 3.96 | 3.89 | 4.11 |

Copying takes 1 to 9 ms a frame, drawing over 90 % of it. `CITY check`: 20 of 20 on all three, also read back from the card at
640x480. SELFTEST passes 87 of 87 on TetriumDX with all three kinds of program, and 86 of 87 on z486 for the
reason given above; there `I486SX` passes all 87, as it leaves the FPU alone.

| CITY 320x200 view 1 on TetriumDX | |
|---|---|
| `I586` | 7.59 |
| `I486DX` | 7.55 |
| `I486SX`, without FPU | 7.45 |

So code ordered for a 486 gains nothing here, and doing without the FPU costs hardly anything as long as the rules are small.

[SPEED.md](SPEED.md) says where the time goes.

## Files instead of a disk image

Both cores can also show a folder of the SD card as a DOS drive, with
[`misterfs.exe`](https://github.com/MiSTer-devel/ao486_MiSTer/tree/master/releases/drv). It would save fetching the disk. Not
prepared: the disk needs no resident program and works the same in an emulator.

## Licences

KERNEL.SYS, COMMAND.COM, MEM.EXE and FDAPM.COM on the disk are from the
[FreeDOS 1.4 Floppy Edition](https://www.ibiblio.org/pub/micro/pc-stuff/freedos/files/distributions/1.4/), SHA-256
`45b1fa7c…aefc5a`, unchanged, GPL-2.0 or later. They stand beside our programs and are not linked to them. The disk is for our own
tests; whoever passes it on must offer FreeDOS's source code too. The loader in the first sector is our own (`tools/boot/boot.S`).
