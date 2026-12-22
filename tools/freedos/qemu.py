# Starts a disk image of `cargo xtask boot` in QEMU, without a window or sound, and brings back its folder OUT.
#   qemu.py <image.vhd> <results folder> [cpu] [MB] [seconds]
# For a command of your own, give `cargo xtask boot` your JOB.BAT, and a file POWEROFF.TXT so that QEMU ends by itself.
# The image is not changed: the work is done on a copy. No speed in here is that of a real machine. To count instead of
# time, set QEMU_RATE=shift=3,sleep=off: the processor then carries out 125 million instructions per emulated second,
# whatever the PC is doing, but programs that sleep or wait hang. RUST_DOS_TOOLS is the tools folder, with QEMU 11 for
# Windows unpacked in emu/qemu (see docs/RESEARCH.md).
import os, shutil, subprocess, sys, time
T = os.environ["RUST_DOS_TOOLS"]
image, results, cpu, mb, limit = (sys.argv[1:] + ["486", "64", "120"][len(sys.argv) - 3:])[:5]
HERE = os.path.dirname(os.path.abspath(__file__))
xtask = os.environ.get("XTASK", HERE + "/../xtask/target/release/xtask.exe")
os.makedirs(results, exist_ok=True)
copy = os.path.abspath(results + "/disk.vhd")
shutil.copyfile(image, copy)
p = subprocess.Popen([T + "/emu/qemu/qemu-system-i386.exe", "-display", "none", "-audio", "none", "-monitor", "stdio", "-m", mb, "-cpu", cpu,
    "-accel", "tcg", "-no-reboot", "-drive", f"file={copy},if=ide,format=raw", "-boot", "c", "-nic", "none", "-rtc", "base=localtime",
    "-icount", os.environ.get("QEMU_RATE", "shift=auto")],
    creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0) | getattr(subprocess, "BELOW_NORMAL_PRIORITY_CLASS", 0),
    cwd=results, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL)
start = time.time()
try:
    p.wait(float(limit))
    how = "powered off"
except subprocess.TimeoutExpired:
    p.stdin.write(b"screendump screen.ppm\n")
    p.stdin.flush()
    time.sleep(1)
    p.kill()
    p.wait()
    how = "stopped at the time limit"
print(f"[{how} after {time.time() - start:.0f} s]")
subprocess.run([xtask, "undisk", copy, results, "OUT"], check=True)
os.remove(copy)
summary = results + "/OUT/SUMMARY.TXT"
print(open(summary, "rb").read().decode("latin1").replace("\r", "") if os.path.exists(summary) else "no summary")
sys.exit(0 if os.path.exists(results + "/OUT/DONE.TXT") else 1)
