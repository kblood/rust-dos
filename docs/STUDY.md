# How much of Bevy and of our game can follow to DOS

2026-12-22. Rust 1.99.0, Bevy 0.20.1. Three words are used strictly:

- **measured**: run here, in an emulator. Emulator speed is not the speed of a real machine.
- **counted**: instructions per frame, from an emulator with a fixed instruction rate. This does not depend on the PC.
- **estimate**: worked out from those and from typical figures for old processors. No real DOS machine was used.

## Short answer

1. **Rust with std works on DOS**, from a 386 without FPU upwards.
2. **Bevy without its renderer works on DOS, unchanged from crates.io**: entities, schedules, states, time, transforms, input.
3. **Our whole game compiles, links and starts as a DOS program** with a stand-in for Bevy's renderer. It has not been played
   there: it looks for its asset files, whose names DOS cannot hold, and it loads the city on threads.
4. **Bevy's own renderer cannot follow.** It needs wgpu, and wgpu needs Vulkan, DirectX 12, Metal, OpenGL or WebGPU.
5. Bevy's bookkeeping is a small part of the cost. **Drawing decides** which machine is enough.
6. Realistic aim: a city district at a playable rate on a **fast Pentium or Pentium II**, by software or a Voodoo card. A 486
   and ao486 run it, as a slide show.

## Which crates build

"Runs" = used by a program that ran on DOS with the right result. "Builds" = compiled to machine code for `i586-dos`, not run.

@TABLE@

What it took:

| Obstacle | Answer |
|---|---|
| std has no DOS | our overlay on std (22 edits, 13 files) |
| Threads: DOS has none | Bevy's feature `multi_threaded` stays off; its schedules then run on the main thread, as on the web |
| Atomics: a 386 has no `cmpxchg`, a 486 no `cmpxchg8b` | one thread, so the compiler turns them into plain instructions (`-Cpasses=lower-atomic`) |
| `getrandom` refuses unknown systems | its official hook, in `bevy/dos-getrandom` |
| `async-io` in `bevy_asset` waits on sockets | `bevy_asset` wants only its timer: a 40-line stand-in, `bevy/async-io` |
| rustc 1.99.0 crashes (access violation) in one crate of ours, `oc-army`, at `opt-level` 2 and 3 | repeatable, and only for processors without `cmov`; `opt-level = 1` for that crate, or `-Ctarget-cpu=pentiumpro` for a Pentium II, avoids it. Not reported to the Rust project |

## Our game

Source: a copy of OpenCityBevy branch `port/amiga`, commit `ea4b34a`, with the Amiga study's stand-in for Bevy's renderer.

| Step | Result |
|---|---|
| All game crates and the program compile for `i586-dos` | yes; two lines added to `main.rs` (`use dos_rt as _; use dos_getrandom as _;`), `oc-army` at `opt-level = 1` |
| Program size | 26.7 MB, without link-time optimisation |
| Start in DOSBox-X, 64 MB | runs, finds no assets, says so, exit code 2 |
| Play | **not done**; the list below comes first |

Before it can play on DOS:

1. **Assets**: 193 of 239 files have names longer than 8.3. One archive file, or a converter that renames, as the Amiga study does.
2. **Threads**: `src/game.rs`, `src/citymesh.rs`, `crates/oc-city/src/export.rs`, `crates/oc-sound/src/plugin/bank.rs` and the
   watchdogs in `headless.rs`, `play.rs` and `smoke.rs` start threads. Each can run in turn, as the Amiga study also says.
3. **Memory**: not measured here. The Amiga stand-in has a `measure` feature that counts it.
4. **A picture**: the renderer below instead of the stand-in's empty one.

## One renderer interface for the Amiga and DOS

The Amiga study (`amiga/` in OpenCityBevy) already has a neutral renderer. DOS uses it as it is; nothing new is proposed here.

| Layer | What it does | On DOS |
|---|---|---|
| `front` | decides what is seen, nearest first; knows no pixels | runs unchanged |
| `soft` | draws 8-bit pixels into memory, each pixel once | runs unchanged; `crates/dos` copies them to the VGA or VESA card |
| `gl`, the trait `Gl` with eight calls: `texture`, `vertices`, `begin`, `depth`, `skin`, `model`, `quads`, `end` | hands the same city to a 3D card | a Glide back end would implement this trait. Not written |

`CITY.EXE` proves the first two: the unchanged Amiga renderer and city file, while Bevy moves 672 cars and people as entities.
Its integers-only arithmetic, made for the Amiga, also suits a 486SX and ao486, which have no FPU.

![Street level at 640x480](pictures/city.png)

## What a frame costs

@COST@

## Graphics choices

| Choice | Verdict |
|---|---|
| **Software, 320x200 in 256 colours** (mode 13h) | works on every VGA card. Done |
| **Software, 640x480 in 256 colours** (VESA) | works, with a linear frame buffer or in banks. Done |
| **3dfx Glide**, Voodoo 1 to 3 | the best real gain: the card fills pixels, the processor only places corners. The source is open and has DJGPP makefiles for these cards. Its licence covers only the Glide part, so a sold game may contain it (see RESEARCH.md). Two ways: compile its C code for our ELF link with clang, or write the few register accesses in Rust. DOSBox-X imitates the card, so the first tests need no hardware. **Not tried** |
| Other 3D cards of the time (S3 ViRGE, ATI Rage, Matrox) | each needs its own driver under DOS, and most are slower than good software drawing. Not worth it |
| VESA with 16 or 24 bits per pixel | possible, two to four times the memory traffic, no gain for these textures |
| wgpu | no DOS back end, and none in sight |

## Which machine is enough

@MACHINES@

## Without an FPU: 386, 486SX, ao486

- **It works today.** `i486sx-dos` and `i386-dos` use the compiler's software floats and no FPU instruction.
- The self-test passes on an emulated 486 and 386 with the FPU switched off.
- Cost: every `f32` or `f64` operation becomes a call of roughly 50 to 200 instructions (estimate). Our game uses `f64` for its
  clock and `f32` in most rules, so its rules would suffer more than the picture, which uses integers only.
- The 386 lacks `bswap`, `cmpxchg` and `xadd`. The atomics are gone through the compiler; `bswap` still slipped into one place
  even with the processor set to 386, so the runtime carries it out in its fault handler.

ao486, from [its own README](https://github.com/MiSTer-devel/ao486_MiSTer) (the author's claims, nothing was run there):

| | |
|---|---|
| Processor | 486SX level, no FPU: "486SX33 performance (no-FPU)" |
| Clock | 15, 30, 56 or 90 MHz, 90 by default |
| Memory | 16 or 256 MB |
| Picture | VGA and SVGA; 640x480 up to 16 million colours |
| Files | raw disk images named `.vhd`, or a shared folder with 8.3 names |

A test there is prepared: `cargo xtask build` writes `dist/rust-dos.vhd`, a data disk with all programs. Mount it as a second
drive next to a DOS boot disk and run `I486SX\SELFTEST`, `I486SX\DEVICES` and `I486SX\CITY`.

## Not tested

- Any real DOS machine, real graphics card, keyboard or mouse. ao486.
- Movement of the mouse; only that a driver is found or missing.
- Sound. Nothing is written for it. A Sound Blaster needs an interrupt and a DMA buffer below 16 MB; both are possible through DPMI.
- Glide, a Voodoo card (real or emulated).
- Windows 9x, OS/2, or a DPMI host other than CWSDPMI.
- Playing our game on DOS.

## Next step

Play our game's rules on DOS without a picture: pack the assets into one file, run the six loading threads in turn (both help the
Amiga as well), then compare its `--headless` summary with the PC's. After that, a Glide back end behind the `Gl` trait, first
against DOSBox-X's emulated Voodoo.
