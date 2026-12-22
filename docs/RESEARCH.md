# Rust on DOS: what others have done

Looked up 2026-12-22. Every row says who vouches for the claim:

- **author** = the project says so itself; not checked here.
- **checked** = tried or measured in this repository.

Dates are the last change to the project, unless noted. Licences are the ones the project shows.

## Short answer

- Rust without std on DOS is solved, and more than once. The cleanest example is liminal-hq/desk (October 2026).
- **No published std for DOS turned up.** This repository has one now, as an overlay on the 1.99.0 library sources.
- The shortest route that works: LLVM makes ordinary 32-bit x86 code, `rust-lld` links it as ELF, and a small packer turns the
  ELF into the program format that a free DPMI host loads. No C compiler and no DJGPP are needed.

## Earlier Rust projects

| Project | What it is | Date | Licence | Claim |
|---|---|---|---|---|
| [liminal-hq/desk](https://github.com/liminal-hq/desk), [PR #7](https://github.com/liminal-hq/desk/pull/7), `docs/D0-RUST-DOS.md` | A graphical shell for DOS. Pure `no_std` Rust, `rust-lld`, a short Python script that turns ELF into go32 COFF, the CWSDPMI stub | 2026-11-26, PR merged 2026-10-23 | Apache-2.0 | author. **The same approach works here (checked)**; our packer and runtime are our own code |
| [ScottMorris/lieutenant-fizz-2](https://github.com/ScottMorris/lieutenant-fizz-2), [PR #3](https://github.com/ScottMorris/lieutenant-fizz-2/pull/3) | A game with a DOS target, Rust runtime and packing tools | 2026-11-11, PR merged 2026-10-27 | Apache-2.0 | author |
| [ScottMorris/lieutenant-fizz-dos](https://github.com/ScottMorris/lieutenant-fizz-dos) | A Rust port of a DOS game with VGA graphics and AdLib sound | 2026-11-23 | Apache-2.0 | author |
| [abbec/dos-rs](https://github.com/abbec/dos-rs) | Rust objects linked with the Open Watcom linker, DOS/32A extender | 2021-10-16 | none shown | author |
| [ceionia.com, LE executables](https://ceionia.com/) | Rust to a Watcom-style LE program with DOS/32A | undated | none shown | author |
| [Davilarek/dosoxide](https://github.com/Davilarek/dosoxide) | Work in progress with its own extender | 2026-03-07 | MPL-2.0 | author |
| [Serentty/rusty-dos](https://github.com/Serentty/rusty-dos) | A skeleton for small real-mode programs on a 386 | see project | see project | author |
| [A1-Triard/pc-ints](https://github.com/A1-Triard/pc-ints) | Wrappers for BIOS, DOS, VGA and DPMI calls | 2025-12-09 | none shown | author |
| [rust9x](https://github.com/rust9x/rust) | std for Windows 95 and later, ready-made toolchains | docs 2026-10-08 | as Rust | author |
| [FractalFir: cilly / crustc](https://github.com/FractalFir) | Rust compiled to C | 2026 | see project | author; not released in a form we could use |

No code was taken from any of them. A project without a licence may not be copied from at all.

What desk's notes told us, and what our own runs say:

| Claim in desk's notes | Here |
|---|---|
| CWSDPMI does not translate pointers for INT 21h, so data must go through memory below 1 MB | followed: every DOS call uses a transfer buffer. Works (checked) |
| DOSBox with `cputype=486` refuses CMPXCHG | not hit: our targets lower atomics to plain instructions, because DOS has one thread. No `cmpxchg`, `xadd` or `lock` in the code of three builds (checked with a disassembler) |
| A CPU fault ends with status 1 and nothing on stdout | true (checked). Our runtime installs its own handler: a report on stdout and exit code 134 |

## DPMI hosts and extenders

| Host | Date | Licence | Notes | Claim |
|---|---|---|---|---|
| [CWSDPMI r7](https://sandmann.dotster.com/cwsdpmi/) | r7 | GPL with source, **or** unmodified without source; for the second, users must be told where to get source and updates; a COFF program may be appended to `CWSDSTUB.EXE` | **Used.** Our programs carry it inside, so one file is enough | licence: author. Works in DOSBox-X: checked |
| [HX / HDPMI32 2.24](https://github.com/Baron-von-Riedesel/HX) | 2026-11-25 | freeware for any purpose, may be passed on with any program | Loads Windows PE programs and imitates part of the Win32 API | licence: author. Trial below: checked |
| [DOS/32A](https://github.com/amindlost/dos32a) | old | see project | The host used with Watcom LE programs; would need an LE writer | author; not tried |
| DJGPP's `go32-v2` stub | old | free for programs built with it | does the same as `CWSDSTUB`, but needs a separate host file | not tried |

Only CWSDPMI ends up in our programs. We use the second choice, so nothing of the GPL applies to a program that carries it:
the stub starts the program and is not linked with it. The notice is in [`dist/CWSDPMI.TXT`](../README.md#licences).

## Routes

| Route | Result |
|---|---|
| **A. LLVM to ELF, own packer, CWSDPMI, std as an overlay** | **Chosen.** Text, exit code, heap, floats, files, clock, keyboard, graphics and Bevy's core work |
| B. DJGPP: Rust objects linked with its gcc and C library | **Not tried**, because A worked without it. It costs a cross compiler on every machine, and LLVM writes ELF or Windows COFF while DJGPP wants its own COFF. The C library is free to use in closed programs; gcc itself stays outside the program |
| C. Win32 program under HX | **Tried, fails.** A normal Rust 1.99.0 console program (`i686-pc-windows-msvc`, C runtime inside) stops before `main`: `DPMILD32: api-ms-win-core-synch-l1-2-0.dll: cannot load PE file`, exit code 254. std asks for a Windows 8 library that HX lacks |
| C2. The same with rust9x | **Not tried.** Its std asks for older calls only, so it may get further. It would tie us to another person's fork of the compiler and to HX's imitation of Windows |
| D. Rust to C, then DJGPP or Open Watcom | **Not needed.** cilly is not released in a usable form. Our sister project for the Amiga has its own translator from LLVM's intermediate code to C (`ir2c`), because LLVM is weak on that processor. LLVM makes good x86 code by itself. `ir2c` stays the reserve if this route ever hits a wall |
| E. DOS/32A with a Watcom LE program | **Not tried**, same result as A with a more difficult file format |

The Amiga research came to a different lesson: ports that lasted gave std a small C library and used its Unix layer. DOS is
small enough that its own layer was less work: 13 files and 22 small edits to the library, against writing a C library.
The price is the same check at every Rust update, because the overlay is tied to one version.

## Testing

| Tool | Version | Licence | Use |
|---|---|---|---|
| [DOSBox-X](https://github.com/joncampbell123/dosbox-x) | 2026.12.01, portable | GPL-2.0, a separate program that is never shipped | `cargo xtask test` |
| [FreeDOS](https://www.freedos.org/) | 1.4 | GPL and others; four of its files stand on the test disk `rust-dos.vhd` | a second DOS, `tools/freedos/qemu.py`; the self-test passes there too |
| [QEMU](https://qemu.weilnetz.de/) | 2026-12-18 build | GPL-2.0, never shipped | runs FreeDOS, at a fixed instruction rate, which gives the counts in STUDY.md |

## 3dfx Glide

- 3dfx opened the Glide source in 1999. A maintained copy is [sezero/glide](https://github.com/sezero/glide) (last change
  2026-08-21). It has DJGPP makefiles for Glide 2 on Voodoo 1 (`sst1`), Voodoo 2 (`cvg`) and Voodoo 3 (`h3`) (seen in commit
  `2f226f0`; not built here).
- Its [licence](https://github.com/sezero/glide/blob/master/glide3x/glide_license.txt) covers only the Glide part: "it does not
  require the entire derivative work to be made available under the terms of this license". Shipping it means shipping or
  offering the source of Glide itself, showing its notice, and not using the name Glide as a trademark. A sold game may contain
  it (the text was read here; this is not legal advice).
- DOSBox-X imitates a Voodoo card ([guide](https://dosbox-x.com/wiki/Guide%3ASetting-up-3dfx-Voodoo-in-DOSBox%E2%80%90X)), so a
  Glide program could be tested without the real card (author; not tried).
- **What we do**: load the card's own driver, `GLIDE2X.OVL`, when the program runs. Nothing of Glide is linked, copied or shipped.
  The interface was checked against 3dfx's published header; see [GLIDE.md](GLIDE.md).

## ao486

From the [core's README](https://github.com/MiSTer-devel/ao486_MiSTer): "486SX33 performance (no-FPU)", a clock of 15, 30, 56 or 90 MHz (90
by default), 16 or 256 MB of memory, sound card, large SVGA modes including 640x480 with 16 million colours, disk images in raw
`.vhd` form, and a shared folder with 8.3 names. All author; nothing was run there.
