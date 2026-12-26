#!/usr/bin/env python3
"""The test card of ../start/start.asm in an emulator: from real mode to 32-bit code through CWSDPMI, drawn in Mode X, read back from the
card, and compared dot by dot. Without a window or sound. Only Python's own library.

    python3 card.py [folder for the picture]

Needed on the PATH: nasm and cargo, and dosbox or dosbox-x (or the program in DOSBOX)."""
import os
import shutil
import struct
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path

BARE = Path(__file__).resolve().parents[1]
WIDE, HIGH, PLANE = 320, 240, 80 * 240


def dot(x, y):
    return x // 40 * 32 + y // 5 % 32 if y < 180 else 240 + x // 20


def colour(i):
    """As the DAC keeps it, six bits each: 3 bits of the number are red, 3 green, 2 blue."""
    return (i >> 5) * 9, (i >> 2 & 7) * 9, (i & 3) * 21


def png(file, rows, palette):
    part = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    head = struct.pack(">IIBBBBB", WIDE, HIGH, 8, 3, 0, 0, 0)
    file.write_bytes(b"\x89PNG\r\n\x1a\n" + part(b"IHDR", head) + part(b"PLTE", bytes(c * 255 // 63 for c in palette))
                     + part(b"IDAT", zlib.compress(b"".join(b"\0" + r for r in rows), 9)) + part(b"IEND", b""))


def main():
    out = Path(sys.argv[1] if len(sys.argv) > 1 else ".").resolve()
    out.mkdir(parents=True, exist_ok=True)
    dosbox = os.environ.get("DOSBOX") or shutil.which("dosbox") or shutil.which("dosbox-x") or sys.exit("no DOSBox on the PATH")
    with tempfile.TemporaryDirectory() as c:
        c = Path(c)
        subprocess.run(["nasm", "-f", "bin", "-i", f"{BARE / 'lib'}{os.sep}", BARE / "start/start.asm", "-o", c / "START.COM"], check=True)
        subprocess.run(["cargo", "run", "-q", "--locked", "--manifest-path", BARE / "ship/Cargo.toml", "--", c, "START.COM"], check=True)
        # CWSDPMI wants a 386 or better, and XMS.
        (c / "dosbox.cnf").write_text("[cpu]\ncore=normal\ncputype=486_slow\ncycles=max\n[dos]\nxms=true\nems=true\numb=true\n"
                                      f'[autoexec]\n@echo off\nmount c "{c}"\nc:\ncall RUN.BAT\nexit\n')
        quiet = dict(os.environ, SDL_VIDEODRIVER="dummy", SDL_AUDIODRIVER="dummy")
        try:
            subprocess.run([dosbox, "-conf", c / "dosbox.cnf"], env=quiet, timeout=60, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        except subprocess.TimeoutExpired:
            pass  # some versions do not leave; what the program wrote is the verdict
        stage = (c / "STAGE.TXT").read_text() if (c / "STAGE.TXT").exists() else "nothing"
        if stage != "D":
            sys.exit(f"FAIL: START.COM stopped at {stage}, see the head of start.asm")
        shot = (c / "SHOT.RAW").read_bytes()
    if len(shot) != 768 + 4 * PLANE:
        sys.exit(f"FAIL: SHOT.RAW has {len(shot)} bytes")
    palette, planes = shot[:768], [shot[768 + p * PLANE:][:PLANE] for p in range(4)]
    rows = [bytes(planes[x % 4][y * 80 + x // 4] for x in range(WIDE)) for y in range(HIGH)]
    png(out / "card.png", rows, palette)
    colours = sum(tuple(palette[i * 3:][:3]) != colour(i) for i in range(256))
    dots = sum(rows[y][x] != dot(x, y) for y in range(HIGH) for x in range(WIDE))
    print(f"{colours} colours and {dots} of {WIDE * HIGH} dots are wrong")
    sys.exit(bool(colours or dots))


main()
