# Drawing with a Glide 2.x card

`GLIDE1.EXE` tries the card, `CITY glide` shows the city with it, and every game made with bevy-retro uses it by itself. On a PC the
same code draws with a card made of Rust (`crates/glide/src/paper.rs`), and the pictures match the software renderer's.

## The driver

Our programs hold no part of Glide. They look for the driver, `GLIDE2X.OVL`, when they run: beside the program, then in the
current folder, then along `PATH`. It comes with the card. Each of these ends in a plain sentence, and CITY then goes on with
its software renderer: no driver, a file that is not a driver, a driver that finds no card, a size the card does not show.

How a Rust program loads it (`crates/glide/src/le.rs` and `driver.rs`):

- The file is a "linear executable" (LE), as DOS extenders of the time used. We read it ourselves, put it into memory from the
  DPMI host and correct its addresses.
- Such drivers expect segments that begin at address 0. Ours begin where the program lies, so a call changes to two flat
  segments and back; the stack stays where it is. Arguments lie on the stack, and the driver removes them.
- While it starts, the driver asks DOS for the PSP and for a settings file, with pointers that the DPMI host would hand on
  wrongly. We answer both during those calls: this program's PSP, and no such file.

Sources: the names and numbers of the Glide 2.x interface, checked against
[3dfx's published header](https://sources.debian.org/src/glide/2002.04.10ds1-11/glide2x/sst1/glide/src/glide.h/), and IBM's
description of the LE format. No code was taken from 3dfx or from any other driver.

## The parts

| | |
|---|---|
| `crates/glide` | the loader; `Card`, the little of Glide a city needs; the same as a slow card in Rust; the trial picture |
| `bevy/glide` | the renderer's `Gl` interface on a `Card`: turns corners, drops faces that look away, cuts at the edges, divides. Whole numbers only |
| `crates/retro-glide` | bevy-retro's scenes on a `Card` |
| `examples/glide1` | GLIDE1.EXE |

**Fog.** Glide gives fog by a table of 64 densities over 1/w. Not every card follows it closely, so `retro-glide` first paints three black squares
into white fog, at a quarter, a half and three quarters, and reads them back. If they are not right, the card's
fog is left alone, and the density is worked out at each corner of a polygon. Plain polygons get corners with the fog's colour mixed in; over textured
ones goes a second polygon of the fog's colour, as see-through as the fog is thin. That needs only smooth colours and mixing by opacity. The fog then
grows evenly over the polygon, which is wrong on long ones: those are cut where it is 0, 1/4, 1/2 and 1. In the trial scene that makes 22 polygons out
of 13, and the picture is as near to the software renderer's as with the table: 4.3 of 255 apart on average, against 4.2.

`cargo test --manifest-path crates/glide/Cargo.toml` and `cargo test --release --manifest-path bevy/Cargo.toml -p city-glide`
run on a PC. With the variable `PICTURES` set to a folder, both leave their pictures there.

## What to run

    cargo xtask boot tools/boot/GLIDE.BAT glide.vhd GLIDE2X.OVL

makes a disk that starts by itself and does all of the following. By hand, with the driver beside the programs:

| Command | |
|---|---|
| `GLIDE1 [640x480] [zbuffer] [quick] [show 5] [log F] [dump F.BMP]` | the trial. Its log, `GLIDE1.TXT` unless named, is written step by step |
| `CITY glide [640x480] [view 1-5] [low] [zbuffer] [points] [frames N] [log F] [dump F.BMP]` | the city |

## What to expect

**GLIDE1** ends with 0 when the picture is right, 1 when it is wrong, 2 without a driver or a card.

- `card=found`, the driver's path, the hardware as the driver describes it, and the texture memory.
- 27 lines `ok  =` or `FAIL=`, one for each thing tried: colours, textures, halvings, perspective, depth in both orders, fog,
  see-through, a texture sent twice. Each gives the colour read back and the one computed, and may be 24 of 255 away.
- `checksum` is of the picture read back. **It need not equal `checksum_computed`**: cards round and treat edges in their own way.
  It should be the same in every run on the same card. `pixels_far_apart` should be small, some hundreds at most.
- Then speeds: small triangles, texture uploads, flat and textured pixels, reading back.
- If the machine stops, the last `step=` says where: reading the driver, asking it for a card, `grGlideInit`,
  `grSstQueryHardware`, `grSstWinOpen`, drawing, reading back.

**CITY glide**: `screen=glide` in the report means that the card drew; `vga` means that it did not, and a sentence before says why.
The counts must be these for the first picture of a standing camera, and nearly these after some frames with moving cars:

| 640x480 | quads looked at | facing away | polygons | triangles |
|---|---|---|---|---|
| view 1 | 4563 | 2242 | 1821 | 3646 |
| view 2 | 3504 | 1701 | 1195 | 2393 |
| view 3 | 4646 | 2263 | 1775 | 3554 |
| view 4 | 5320 | 2005 | 2912 | 5824 |
| view 5, night | 4186 | 1915 | 1908 | 3822 |

`frame_drawing_ms` is our turning and cutting with the calls into the driver; `frame_showing_ms` is `grBufferSwap`, where the
program waits for a card that is behind. The sky has one colour, that of the haze.
