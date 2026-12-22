# Where the time of a picture goes

This is about `CITY.EXE`, the speed test. What a scene of bevy-retro costs stands in that repository's `docs/SPEED.md`.

The goal was 10 pictures a second at 320x200 on TetriumDX (75 MHz) in the street views 1 to 3, with the rules of our own game running. That
port is **paused**; the counts of the drawing stay useful.

**Short answer.** The time goes into instructions, not into waiting for memory: smaller textures would gain next to nothing. The
renderer's own `low` setting reaches 12.3 pictures a second in view 1, 18.3 in view 2 and 10.6 in view 3 (measured) *without the rules*.
The rules are the larger problem: they need about 250 ms a step on this processor (estimate).

## How it was counted

`tools/count` runs the renderer's own i586 code instruction by instruction (Unicorn), adds up the cycles that TetriumDX's
documents give for each kind, and models its data cache (32 KB, 8 ways, lines of 128 bytes). Pictures and checksums are the PC's.

| 320x200 | view 1 | view 2 | view 3 | view 4 |
|---|---|---|---|---|
| Instructions, million | 6.88 | 3.43 | 6.10 | 10.79 |
| Cycles, million (counted) | 9.04 | 4.49 | 7.91 | 14.37 |
| That is, at 75 MHz | 121 ms | 60 ms | 105 ms | 192 ms |
| Whole frame, **measured** on TetriumDX | 132 ms | 69 ms | 117 ms | 205 ms |
| Difference: Bevy, finding, copying | 11 ms | 9 ms | 12 ms | 13 ms |
| `low`: cycles, million | 5.39 | 3.47 | 6.19 | |
| `low`: expected from this, pictures a second | 12.0 | 18 | 10.6 | |
| `low`: **measured** | 12.3 | 18.3 | 10.6 | |

In view 1 the drawing alone was measured too: 118.6 ms, against 121 counted. So the count can be trusted to a few per cent. In view 1 about 3,100 lines are
missed in the cache, some 2 % of the time.

## What costs most

| Cycles, million | view 1 | view 3 |
|---|---|---|
| Painting walls (`wall`) | 1.5 to 2.1 | 2.1 |
| Finding what is still open in a row (`take`) | 0.9 to 1.06 | 0.9 |
| Divisions by table (`div`), all places together | about 1.5 | about 1.2 |
| Edges of polygons | 0.7 to 1.0 | 0.7 |
| Asking whether a box is hidden (`hidden`), with its divisions | 0.7 | 0.8 |

## Proposals for the shared core, pictures unchanged

1. **The inner loop for textures** takes 25 instructions, about 29 cycles, for each pixel: three shifts by a variable amount,
   registers saved to memory, a bounds check. One loop for each of the six halvings, with fixed shifts and masks, needs about 14 or 15. Saves
   about 0.6 million cycles (8 ms) in view 1, more in view 3.
2. **One reciprocal for each corner**, used for both x and y, instead of two divisions, in `polygon` and `hidden`: about 0.4 million (5 ms).
3. `sx` and `sy` once for each `View` instead of for each face.
4. A quick way through `take` for rows with a single gap, which is most of them near the ground and the sky.
5. Stop as soon as all rows are closed.

Together perhaps 1.2 to 1.5 million cycles in view 1: 16 to 20 ms of 132. These are estimates from the counts, not measurements.

Not worth it: smaller textures. Not needed for 10 pictures a second: fewer colours or a smaller picture. `low` (320 m instead of 640, small things
at half the distance) is the only cut in what one sees that the goal asks for.

## The rules (paused)

The study of the Amiga lane counts about 7 million PC instructions for one step with the low setting. On TetriumDX
that is, as an estimate:

- 1.2 to 1.8 million of them work with floats, at 4 to 5 cycles and more on this FPU; altogether 18 to 21 million cycles, **240 to 280 ms a step**.
- With the search for the nearest lane made cheaper, as that study proposes: 170 to 200 ms.
- So the processor carries **four to six steps a second without drawing anything**.

Ten pictures of about 65 ms (`low` with the gains above, copying included) leave 350 ms of each second for rules. At five steps a second a step may
then cost 70 ms: 5 million cycles, or about 1.7 million PC instructions, **a quarter of today's**.

A lower step rate alone is therefore not enough. What could be:

- The player's car, the camera and what they touch in every picture; traffic and people spread over several, each two or three
  times a second, with the renderer moving them on evenly in between.
- `clock.dt` is at most 0.1 s, so below ten steps a second the game runs in slow motion. DOS needs a higher limit, or two small
  steps of movement for each step of decisions.

With a 3D card the drawing leaves the processor. What remains of it is turning and cutting about 1,800 quads; see [GLIDE.md](GLIDE.md).
