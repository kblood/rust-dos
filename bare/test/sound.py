#!/usr/bin/env python3
"""The tone of ../start/sound.asm on DOSBox's Sound Blasters: whether ../lib/sb.inc finds the card, how fast the card takes the samples, and
the tone itself, from what DOSBox would have sent to the loudspeaker. Without a window. Only Python's own library.

    python3 sound.py

Needed on the PATH: nasm, and dosbox or dosbox-x (or the program in DOSBOX)."""
import os
import shutil
import subprocess
import sys
import tempfile
from array import array
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

BARE = Path(__file__).resolve().parents[1]
RATE, TONE, CLOCK = 20000, 500, 1193182 / 65536
# SDL may give DOSBox another rate than the one it asks for, and the file does not say which.
HEARD = RATE, 22050, 32000, 44100, 48000
# DOSBox's name of the card, and whether it can play from a ring for ever.
CARDS = {"sb16": 1, "sbpro2": 1, "sb2": 1, "sb1": 0, "none": 0}


def play(card):
    dosbox = os.environ.get("DOSBOX") or shutil.which("dosbox") or shutil.which("dosbox-x") or sys.exit("no DOSBox on the PATH")
    with tempfile.TemporaryDirectory() as c:
        c = Path(c)
        subprocess.run(["nasm", "-f", "bin", "-i", f"{BARE / 'lib'}{os.sep}", BARE / "start/sound.asm", "-o", c / "SOUND.COM"], check=True)
        (c / "dosbox.cnf").write_text(f"[cpu]\ncputype=486_slow\ncycles=20000\n[sblaster]\nsbtype={card}\n[mixer]\nrate={RATE}\n"
                                      f'[autoexec]\n@echo off\nmount c "{c}"\nc:\nSOUND.COM\nexit\n')
        env = dict(os.environ, SDL_VIDEODRIVER="dummy", SDL_AUDIODRIVER="disk", SDL_DISKAUDIOFILE=str(c / "heard.raw"))
        try:
            subprocess.run([dosbox, "-conf", c / "dosbox.cnf"], env=env, timeout=40, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        except subprocess.TimeoutExpired:
            pass  # some versions do not leave; what the program wrote is the verdict
        if not (c / "SOUND.TXT").exists():
            return None, None, 0, 0
        told = dict(line.split() for line in (c / "SOUND.TXT").read_text().split("\n") if line)
        heard = array("h", (c / "heard.raw").read_bytes()[: 1 << 24] if (c / "heard.raw").exists() else b"")[::2]
    speed = int(told["samples"]) / max(int(told["ticks"]), 1) * CLOCK
    # Its rises through the middle, one for each wave, in the time between the first and the last.
    loud = [i for i in range(1, len(heard)) if heard[i - 1] < 0 <= heard[i] and max(heard[i : i + 20], default=0) > 1000]
    tones = [(len(loud) - 1) * rate / (loud[-1] - loud[0]) for rate in HEARD] if len(loud) > 1 else [0]
    tone = min(tones, key=lambda t: abs(t - TONE))
    return int(told["found"]), speed, tone, len(loud)


def main():
    good = True
    with ThreadPoolExecutor() as pool:
        for (card, able), (found, speed, tone, waves) in zip(CARDS.items(), pool.map(play, CARDS)):
            right = found == able and (not able or (abs(speed / RATE - 1) < 0.03 and abs(tone / TONE - 1) < 0.03 and 1.8 < waves / TONE < 2.1))
            good &= right
            print(f"{'good' if right else 'FAIL'}  {card}: found {found}, {speed or 0:.0f} samples a second, {waves} waves of {tone:.0f} Hz")
    sys.exit(not good)


main()
