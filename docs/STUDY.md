# How much of Bevy can follow to DOS

2026-12-22. Rust 1.99.0, Bevy 0.20.1. Three words are used strictly:

- **measured**: run here, in an emulator. Emulator speed is not the speed of a real machine.
- **counted**: instructions per frame, from an emulator with a fixed instruction rate. This does not depend on the PC.
- **estimate**: worked out from those and from typical figures for old processors.

Later, another lane ran the programs on 486 processors rebuilt in an FPGA (MiSTer). Those figures are marked **FPGA**. No old PC was used.

**What came of it**: the kit `bevy-retro`, with which small 3D games made with Bevy build for DOS from ordinary Bevy source. The port of our own
large game, which this study began with, is **paused**; what is said about it below stays as it was found.

## Short answer

1. **Rust with std works on DOS**, from a 386 without FPU upwards.
2. **Bevy without its renderer works on DOS, unchanged from crates.io**: entities, schedules, states, time, transforms, input.
3. **Our whole game compiles, links and starts as a DOS program** with a stand-in for Bevy's renderer. It has not been played
   there, and that work is paused.
4. **Bevy's own renderer cannot follow.** It needs wgpu, and wgpu needs Vulkan, DirectX 12, Metal, OpenGL or WebGPU. `bevy-retro` draws
   in its place, for games that use Bevy's core and no shaders of their own.
5. Bevy's bookkeeping is a small part of the cost. **Drawing decides** which machine is enough.
6. Realistic aim: a city district at a playable rate on a **fast Pentium or Pentium II**, by software or with a 3D card. A fast 486
   with FPU draws it 5 to 14 times a second (**FPGA**), without the real game's rules, which are the larger problem there.

## Which crates build

"Runs" = used by a program that ran on DOS with the right result. "Builds" = compiled to machine code for `i586-dos`, not run.

| | Crates of Bevy 0.20.1 (`bevy_…`) |
|---|---|
| **Run** | `app`, `color`, `curve`, `diagnostic`, `ecs`, `input`, `internal`, `math`, `platform`, `ptr`, `reflect`, `shape`, `state`, `tasks`, `time`, `transform`, `utils`, and `bevy` itself |
| **Build** | `a11y`, `animation`, `asset`, `camera`, `clipboard`, `gizmos`, `gltf`, `image`, `input_focus`, `light`, `log`, `material`, `mesh`, `mikktspace`, `picking`, `scene`, `shader`, `sprite`, `text`, `ui`, `window`, `world_serialization` |
| **Build, but there is nothing below them on DOS** | `render`, `core_pipeline`, `pbr`, `extract`: wgpu finds no graphics interface. `audio`: cpal finds no sound device |
| **Do not build** | `winit` (windows) and `gilrs` (game controllers): the crates they stand on refuse an unknown system |

What it took:

| Obstacle | Answer |
|---|---|
| std has no DOS | our overlay on std (31 edits, 13 files) |
| Threads: DOS has none | Bevy's feature `multi_threaded` stays off; its schedules then run on the main thread, as on the web |
| Without an FPU, `half` and `moxcms`, which Bevy's renderer types need, did not compile: LLVM cannot translate their AVX code for software floats | std's `is_x86_feature_detected!` is a constant `false` there, so that code is never made |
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
| `gl`, the trait `Gl`: `texture`, `vertices`, `begin`, `depth`, `skin`, `model`, `quads`, `end` and a few for overlays | hands the same city to a 3D card | `bevy/glide` implements it for a Glide 2.x card, see [GLIDE.md](GLIDE.md). `crates/retro-glide` does the same for bevy-retro's scenes |

`CITY.EXE` proves the first two: the unchanged Amiga renderer and city file, while Bevy moves 672 cars and people as entities.
It writes to a plain 8-bit pixel buffer; DOS keeps only the few lines that copy the buffer to the card. `CITY check` draws twenty
pictures and compares their checksums with the PC's.

The renderer's integers-only arithmetic, made for the Amiga, also suits a 486SX and ao486, which have no FPU.

![Street level at 640x480](pictures/city.png)

## What a frame costs

This was counted with the renderer of `ea4b34a`. [SPEED.md](SPEED.md) counts today's version cycle by cycle for one processor.

Counted in millions of instructions per frame, `i586-dos`, with DOSBox-X at 50 million instructions a second. QEMU at 125
million gives the same for the first row within 1 % (50.36 ms of drawing, so 6.30 million).

| `CITY`, view | Bevy and rules | Finding what is seen | Drawing | Copying | Total |
|---|---|---|---|---|---|
| 320x200, 1 (street) | 0.14 | 0.36 | 6.33 | 0.04 | **6.9** |
| 320x200, 2 (crossing) | 0.14 | 0.25 | 3.06 | 0.04 | **3.5** |
| 320x200, 3 (towers) | 0.14 | 0.31 | 5.52 | 0.04 | **6.0** |
| 320x200, 4 (roofs) | 0.14 | 0.42 | 9.80 | 0.05 | **10.4** |
| 640x480, 1 | 0.13 | 0.36 | 12.93 | 0.11 | **13.5** |
| 640x480, 3 | 0.13 | 0.31 | 13.52 | 0.11 | **14.1** |
| 320x200, 1, **without FPU** (`i386-486sx-dos`) | 1.80 | 0.55 | 6.33 | 0.05 | **8.7** |

- **Bevy is cheap**: 0.14 million instructions for its schedules, input, and moving 672 entities. That is 2 % of the frame. Our real
  game has far more systems, so its share will grow; that was not measured here.
- **Four times the pixels cost only twice as much.** The cost follows corners and textured pixels. Fitted by hand to these views:
  about 290 instructions for each perspective division with what surrounds it, and 36 for each textured pixel. Both look
  high, and good inner loops of the time needed about 10 per pixel. So there is room, in the renderer shared with the Amiga.
  Where exactly the instructions go was not found out.
- Copying counts a string instruction as one per word. On a real machine the bus decides: an ISA card takes about 10 to 20 ms for
  320x200, a PCI card 1 to 2 ms (estimates).

## Graphics choices

| Choice | Verdict |
|---|---|
| **Software, 320x200 in 256 colours** (mode 13h) | works on every VGA card. Done |
| **Software, 640x480 in 256 colours** (VESA) | works, with a linear frame buffer or in banks. Done |
| **3dfx Glide 2.x** | the best real gain: the card fills pixels, the processor only places corners. Written: our programs load the card's own driver, `GLIDE2X.OVL`, when they run, so nothing of Glide is linked in ([GLIDE.md](GLIDE.md)) |
| Other 3D cards of the time (S3 ViRGE, ATI Rage, Matrox) | each needs its own driver under DOS, and most are slower than good software drawing. Not worth it |
| VESA with 16 or 24 bits per pixel | possible, two to four times the memory traffic, no gain for these textures |
| wgpu | no DOS back end, and none in sight |

## Which machine is enough

Frames a second for the street view of `CITY`, from the counts above. **All estimates, except the two rows marked measured.** They
assume 0.5 instructions per clock for a 486, 0.8 for a Pentium and 1.1 for a Pentium II, and can be wrong by a factor of two.

| Machine | 320x200 | 640x480 | What to expect |
|---|---|---|---|
| 386DX-40 | below 1 | - | runs the self-test and text programs; not this |
| ao486 at 90 MHz, about a 486SX-33 | 2 | 1 | a slide show; good for testing, and for a game made for it |
| 486DX2-66 | 5 | 2 | a slide show |
| 486DX4-100 or 5x86-133 | 7 to 10 | 4 to 5 | nearly playable at 320x200 after tuning the renderer |
| Pentium 100 | 12 | 6 | playable at 320x200, just |
| Pentium 200 MMX | 23 | 12 | **playable at 320x200** |
| Pentium 200 with a Voodoo | - | 30 or more | the card draws; the processor finds what is seen and places corners, about 1 to 2 million instructions |
| Pentium II 400 | 60 | 30 | **good in software**, with room for the real rules |
| Pentium II with a Voodoo 2 or 3 | - | 60 | the best target of the time |
| Pentium III, Athlon or later, running DOS | 60 or more | 60 or more | no limit from drawing. Needs a card with VESA in its BIOS; machines with only UEFI cannot start DOS |
| DOSBox-X on this PC, busy with other work | 24 (**measured**) | 18 (**measured**, view 2) | playable; the easiest way for others to see it |

Memory: `CITY` ran in an emulated machine with 4 MB, the self-test too, `HELLO` with 2 MB (measured). Below that need, CWSDPMI
swaps to disk. The full game needs far more: its program file alone is 27 MB.

## Without an FPU: 386, 486SX, ao486

- **It works today.** `i386-486sx-dos` and `i386-dos` use the compiler's software floats and no FPU instruction.
- The self-test passes on an emulated 486 and 386 with the FPU switched off.
- `CITY` and `BEVY1`, both with Bevy, run on the emulated 486 without FPU.
- **Cost, counted**: Bevy and the rules of `CITY` take 1.80 million instructions a frame instead of 0.14, thirteen times as many. The
  drawing does not change, because it uses integers only. Our game does most of its rules in `f32` and its clock in `f64`, so
  without an FPU its rules would cost more than its picture.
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

A test there is prepared: `cargo xtask build` writes `dist/rust-dos.vhd`, a disk that starts FreeDOS and does the whole test by itself
([MISTER.md](MISTER.md)).

Two newer cores have an FPU. **FPGA**, pictures a second, one run each:

| `CITY` 320x200 | view 1 | view 2 | view 3 | view 4 |
|---|---|---|---|---|
| ao486 TetriumDX, 75 MHz | 7.6 | 14.4 | 8.6 | 4.9 |
| z486, 85 MHz | 7.1 | 14.1 | 8.5 | 4.2 |

Code made for a 486 is no faster there. View 1 on TetriumDX, one run each: `i586-dos` 7.59, `i486dx-dos` 7.55, `i386-486sx-dos` 7.45, whose floats
are software. The drawing uses whole numbers only, and Bevy's part is small. The self-test passed with all three.

They are 486s: no `CMPXCHG8B`, `RDTSC` or `CMOV`, and z486 has no `CPUID` either. Our `i586-dos` programs hold none of these.

## Not tested

- Any old PC, keyboard, mouse, joystick or sound chip. Plain ao486.
- Movement of the mouse; only that a driver is found or missing.
- Sampled sound. Only the four voices of an OPL2 are written. A Sound Blaster's samples need an interrupt and a DMA buffer below 16 MB; both
  are possible through DPMI.
- Windows 9x, OS/2, or a DPMI host other than CWSDPMI.
- Playing our game on DOS.

## Next step

A real Pentium with a real card. For the kit: sampled sound, and textures and polygons for each picture counted on more than one game.
