# The renderer's interface

One core for the Amiga, DOS and anything else without a graphics card worth the name. This folder is its home; other
repositories hold unchanged copies and take changes from here.

It is `no_std` with `alloc`, has no dependencies, uses no floating point, no atomics, no threads and no clock, and knows
neither Bevy nor any screen. It needs an allocator, 32-bit whole numbers and a 32 x 32 = 64 bit multiply.

## One picture

```rust
let city = City::read(bytes)?;                       // once: the .oca file, big-endian, read byte by byte
let (sines, r) = (Sines::default(), Reciprocals::default());
let mut front = Front::default();
let mut soft = Soft::new(320, 240);                  // 8 bits; Soft::new_16 for 16

city.movers.clear();                                 // every frame: what moves
city.movers.push(Mover { x, z, y, yaw, kind, material });
let mut view = View::new(Eye { at, yaw, pitch, night }, 320, 240, &sines, &r);
view.detail = Detail::LOW;                           // or leave it at Detail::FULL
let mut work = Work::default();
front.look(&city, &view, &mut work);                 // what is seen, nearest first
soft.work = work;
soft.draw(&city, &view, &front, &r, &sines);         // soft.pixels now holds the picture
```

After the lists have grown in the first frames, a frame allocates nothing.

## What goes in

| Type | Size | Fields |
|---|---|---|
| `Mover` (`repr(C)`) | 16 bytes | `x, z, y`: metres in 16.16, `y` is the height of the feet or wheels, streets are at 0. `yaw`: 65536 to the circle, 0 looks along +z, a quarter turn along +x. `kind`: a `models` constant (car, van, person, stride, lying, bike, ridden, truck, boat, plane, helicopter). `material`: paint or shirt; `city.nearest([r, g, b])` finds one, once for each thing |
| `Eye` (`repr(C)`) | 12 bytes and three fields | `at`: metres in 16.16; `yaw` as above; `pitch`: positive looks down; `night`. There is no roll |
| `Detail` (`repr(C)`) | 12 bytes | `far`: end of the view, at most 640 m; `small`: eighths of the usual distance for trees, posts, markings and movers; `haze`: one of eight steps is 2^haze metres. `FULL` is 640 m, 8, 6; `LOW` is 320 m, 4, 5 |

At most 65,535 movers; those outside 1016 m to any side may vanish. Heights are free, but the order of things is decided in
the plan, so a mover inside a house's outline must stand on its roof or higher.

## What comes out

| Call | Pixels | Colours |
|---|---|---|
| `Soft::draw` | `soft.pixels: Vec<u8>`, `width` to a row, top row first | `city.looks[night as usize].palette`, 256 times RGB, 8 bits each. It changes only between day and night |
| `Soft::draw_to(out, stride, ..)` | the same into any `&mut [u8]` | the same |
| `Soft<u16>::draw_16(&paint, ..)`, `draw_16_to` | `u16` in the machine's byte order | `Paint::new(&look, Format)`: 5-6-5, 5-5-5 or 5-6-5 with its bytes swapped; one for day, one for night, 4 KB for each material |
| `gl::Scene::new`, `draw` | none; calls the eight functions of the `Gl` trait (`c/oc_gl.h`) | 16-bit textures. `city.movers` must hold every pair of kind and material once when the scene is made |

Every pixel is written exactly once and never read, so `draw_to` may point into video memory if that is linear. Banked or
planar screens take a copy. A screen of 16 bits can also take the 8-bit picture through `colours(&look, Format)`.

`soft.clock` may be set to any upward counter; `soft.spent` then says how many of its ticks went into transforming and into
filling. `soft.work` counts triangles, pixels and multiplies.

## Building it

| Machine | How | Pixels |
|---|---|---|
| DOS, `rust-dos` | A path dependency in its `bevy` workspace; `cargo xtask build` for `i586-dos`, `i386-486sx-dos` or `i386-dos`. The 486SX and 386 lack an FPU, which the core does not miss | `soft.pixels` to mode 13h (320x200) or, through its VESA code, larger; `draw_to` for a linear frame buffer |
| Amiga, `rust-amiga` | A path dependency; target `m68k-amigaos`, whose linker makes C of LLVM's code and gives it to GCC. `--cpu=68040` or higher. `muls.l` with a 64-bit result is missing on a real 68060 and slow there; Emu68 has it | 8 bits: `WriteChunkyPixels` or `WritePixelArray` with a CLUT; 16 bits: a locked RTG bitmap and `draw_16_to`, with `Rgb565Swapped` where the card says "PC" |
| PC | `cargo run --profile pictures -p oc-amiga-render --example shots -- data/city.oca <folder>` | PNG |

Not proven here: this version has not been built with the DOS or the Amiga toolchain yet. The DOS copy is from commit
`ea4b34a`. Taking this one needs no change to its program: `Mover` has a new field `y`, `Soft` a type parameter with `u8` as
its default, `View` a field `detail`, and the file format is the same. The files' haze is stronger than before.

## Files

`data/downtown.oca` (445 KB) is nine tiles around the start; `data/city.oca` (731 KB) is the whole city. Both come from
`oc-amiga-convert <export folder> <file> [downtown]`. The format is described at the top of `src/city.rs`.
