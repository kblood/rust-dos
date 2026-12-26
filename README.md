# Rust on DOS

Compiles Rust 1.99.0, **with its standard library**, to 32-bit programs for MS-DOS and compatible systems. Each program is
one `.EXE` with everything inside. Nothing of C, DJGPP or the GPL is linked in.

**This is young and unofficial.** It is a hobby project, part of neither Rust nor Bevy and not endorsed by either. Parts of the code and the
texts were written with the help of AI. What has been tried and what has not stands [below](#what-is-proved).

**To make a 3D game with Bevy for DOS**, take the repository [bevy-retro](https://github.com/kblood/bevy-retro) too, put it beside this one, and
follow its [docs/START.md](https://github.com/kblood/bevy-retro/blob/main/docs/START.md):
one source for DOS, the Amiga and the PC, built with `retro build dos`. This repository holds what is DOS about that: the compiler's
target, std, the screen, keyboard, mouse, joystick, sound and 3D card, and the build tool.

![A city district on DOS](docs/pictures/city.png)

*`CITY.EXE`, a speed test: Bevy 0.20.1 moves the cars and people, a software renderer draws. The picture was read back from video memory
in DOSBox-X.*

- [docs/STUDY.md](docs/STUDY.md): how much of Bevy can follow, and on which machines
- [docs/SPEED.md](docs/SPEED.md): where the time of a picture goes, and what would make it faster
- [docs/GLIDE.md](docs/GLIDE.md): drawing with a Glide 2.x card
- [docs/MISTER.md](docs/MISTER.md): the disk that tests all programs by itself on MiSTer's 486 cores
- [docs/RESEARCH.md](docs/RESEARCH.md): what others have done, and the routes tried

## Build everything

Needed: [rustup](https://rustup.rs), a C linker for the host (on Windows the Visual C++ build tools, as for any Rust), `curl`,
about 5 GB of disk, and an internet connection the first time.

```
git clone https://github.com/kblood/rust-dos
cd rust-dos
cargo xtask all
```

That fetches the tools, builds all programs for four kinds of machine into `dist/`, and runs them in an emulator without a
window or sound, one after the other. The tools go to `.tools/`, or to the folder named in `RUST_DOS_TOOLS` or in a file `tools-dir.txt`. Your own
Rust stays as it is. The same in steps:

```
cargo xtask setup          # Rust 1.99.0, CWSDPMI, DOSBox-X; checksums are verified
cargo xtask build          # or only some targets: cargo xtask build i586
cargo xtask test i586
```

On Linux, `xtask test` uses the `dosbox-x` on your path. Most work is done on Windows.

## Your own program

```toml
[dependencies]
dos-rt = { path = "../rust-dos/crates/dos-rt" }

[profile.release]
panic = "abort"
```

```rust
use dos_rt as _; // the only thing to add

fn main() {
    println!("Hello from Rust std on DOS!");
}
```

```
cargo xtask cargo i586-dos --manifest-path path/to/Cargo.toml
cargo xtask pack <tools>/target-i586-dos/i586-dos/release/hello.elf HELLO.EXE
cargo xtask run HELLO.EXE
```

Without std: `#![no_std]`, `#![no_main]`, and `dos_rt::no_std_program!();`. See `examples/hello-nostd`.

| Target | Machine | Floats |
|---|---|---|
| `i586-dos` | Pentium and later; so far also every 486 with FPU, because our programs hold no instruction it lacks | FPU |
| `i386-486dx-dos` | 486 with FPU, code ordered for that processor | FPU |
| `i386-486sx-dos` | 486 and later, ao486 | software |
| `i386-dos` | 386 and later | software |

## What std can do on DOS

| Works | Returns an error or a fixed answer |
|---|---|
| `Vec`, `String`, `HashMap`, `Arc`, everything of `core` and `alloc` | `thread::spawn`: an error (`std::thread::spawn` turns it into a panic) |
| Files and folders with 8.3 names, `Path` with drive letters | `available_parallelism`: 1 |
| `println!`, `eprintln!`, `stdin` | `Command`, `TcpStream`: errors |
| `Instant`, `SystemTime`, `sleep` | Random numbers come from the clock: fine for hash maps, never for keys |
| Arguments, environment, exit codes | |
| Panic messages (exit code 101), a register report after a CPU fault (134) | Panics cannot be caught; the program ends |

`crates/dos` adds the screen (VGA mode 13h, VESA with a linear frame buffer or in banks, ET4000; Mode X with pages and scrolling for flat
games, see `examples/modex`), the keyboard, the mouse, the joystick
and four voices on an AdLib or Sound Blaster. `crates/retro-dos` joins them to bevy-retro, `crates/retro-glide` draws its scenes with a
Glide 2.x card.

`bare/` is for DOS games without std: Mode X and the way into 32-bit protected mode in assembler, and CWSDPMI as a file of its own, see
[bare/README.md](bare/README.md).

`game/` is a port of our own larger game that was begun and is **paused**: it compiles, and nothing here depends on it.

For programs that come from bigger systems, `dos-rt` has two helpers:

- **Long file names**: `cargo xtask archive <folder> GAME.DAT` packs a folder into one file, and `dos_rt::archive` shows it to std
  as that folder again. The program's `File::open("assets/a very long name.glb")` stays as it is.
- **Threads**: `dos_rt::threads::in_turn` lets `thread::spawn` run the work at once, on the only thread there is. It is
  right for work that ends by itself, and wrong for threads that wait for each other.

## A disk that starts by itself

```
cargo xtask boot my-job.bat my-disk.vhd [more files]   # FreeDOS, dist/, and what my-job.bat says; see tools/boot
cargo xtask undisk my-disk.vhd results OUT             # fetches what the job wrote
```

Worth knowing:

- Text goes to stdout, and `STDERR=OUT` in the DOS environment sends stderr there too, because DOS cannot redirect it.
- The stack is 1 MB. For another size: `-Clink-arg=--defsym=__stack_size=0x40000`. An overflow is caught and reported.
- Only Rust is compiled. A crate that brings C code stops with `failed to find tool "no-c-compiler-for-dos"`; many have a feature for Rust alone. If you
  have a C compiler that makes 32-bit ELF code for DOS, name it in `CC_i586_dos`.
- On `i586-dos` an `f32` in an FPU register keeps more digits than one in memory, so results can differ from a PC in the last bit.

## What is proved

- The self-test (87 checks of std, floats, files, clock, memory and video) and all example programs pass in DOSBox-X, and they ran on the 486 cores of
  the MiSTer. The self-test passes whole on TetriumDX; on z486 one check of the FPU fails, as [docs/MISTER.md](docs/MISTER.md) explains.
- [Skiff](https://github.com/kblood/bevy-retro/tree/main/games/skiff), a small 3D game with Bevy, runs there with 13.5 pictures a second at 320x200
  on TetriumDX and 11 on z486.
- Keyboard and mouse work in an emulator with FreeDOS.

Not proved, so expect surprises:

- **Sound**: the notes are sent to the sound hardware, but nobody has listened to them yet.
- **Real old machines**: no real 386, 486 or Pentium has run any of it, only cores of an FPGA and emulators.
- **Joysticks**, and mice on such a machine.
- **Building on macOS**: nobody has tried. On Linux the self-test and `examples/modex` were built, and pass in DOSBox-X.
- **Drawing with a Glide 2.x card**: this part is new and little tried.

This repository holds source only: no finished `.EXE` and no disk images.

## How it works

1. `targets/*.json` describe DOS to the compiler: 32-bit x86, one thread, no operating system below.
2. `std-overlay/` adds a `dos` system layer to a copy of the Rust library sources. The installed Rust is not touched.
3. `crates/dos-rt` starts the program, talks to DOS through DPMI, and holds the heap, clock, files and crash report.
4. `rust-lld` links with `targets/dos.ld`, and `xtask pack` puts the result behind the CWSDPMI stub as a go32 COFF image.

The overlay fits Rust 1.99.0 only. For a newer Rust, `xtask setup` stops at the first edit that no longer matches.

## Licences

Our code: MIT or Apache-2.0, as you like. `std-overlay/` changes files of the Rust library, which has the same licences.

Every program contains [CWSDPMI](https://sandmann.dotster.com/cwsdpmi/) release 7 by Charles W Sandmann, unmodified. That may
be sold and passed on, if users are told that they can get its source and updates, and where. `dist/CWSDPMI.TXT` says so: keep it
with the programs. DOSBox-X is GPL; it only tests the programs and is never shipped.

**A disk that starts by itself**, `dist/rust-dos.vhd` or one made with `retro build dos --disk`, also holds four unchanged files of FreeDOS, and a
game's disk the mouse driver CuteMouse. They are under the GPL. They stand beside our programs and are not linked to them, but whoever passes such
a disk on has to offer their source code too. `FREEDOS.TXT` on the disk says where it is.
