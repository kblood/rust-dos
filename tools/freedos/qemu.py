# FreeDOS 1.4 under QEMU without a window: qemu.py <run folder> <cpu> <MB> <seconds> <DOS command>...
# The processor carries out 125 million instructions per emulated second, whatever the PC is doing.
# Programs that sleep or wait need QEMU_RATE=shift=auto.
# The folder <run folder>/c becomes drive C (raw image), output comes over COM1.
import sys, subprocess, os, time
T=os.environ["RUST_DOS_TOOLS"]  # with emu/qemu and emu/fd14f (FreeDOS 1.4 FloppyEdition) unpacked; see docs/RESEARCH.md
run,cpu,mb,limit=sys.argv[1:5]; cmds=sys.argv[5:]
os.makedirs(run+"/c",exist_ok=True)
HERE=os.path.dirname(os.path.abspath(__file__))
X=HERE+"/../xtask/target/release/xtask.exe"
ladder="".join(f"if errorlevel {n} set C={n}\r\n" for n in (0,1,2,3,5,7,101,134,254,255))
bat="@echo off\r\nset STDERR=OUT\r\nC:\r\n"
for c in cmds: bat+=f"set C=\r\n{c} > COM1\r\n{ladder}echo [{c}: exit code %C%] > COM1\r\n"
bat+="\\FREEDOS\\BIN\\FDAPM.COM POWEROFF\r\nA:\\FREEDOS\\BIN\\FDAPM.COM POWEROFF\r\n"
open(run+"/c/GO.BAT","wb").write(bat.encode())
subprocess.run([X,"disk",run+"/c",run+"/c.img"],check=True,stdout=subprocess.DEVNULL)
open(run+"/a.bat","wb").write(b"@echo off\r\necho start > COM1\r\nC:\\GO.BAT\r\n")
open(run+"/cfg","wb").write(b"SWITCHES=/F\r\n!LASTDRIVE=Z\r\n!BUFFERS=20\r\n!FILES=40\r\nSHELL=\\FREEDOS\\BIN\\COMMAND.COM \\FREEDOS\\BIN /E:2048 /P=\\FDAUTO.BAT\r\n")
F=HERE+"/fat12.py"
subprocess.run([sys.executable,"-I",F,T+"/emu/fd14f/144m/x86BOOT.img","put","FDCONFIG.SYS",run+"/cfg",run+"/a1.img"],check=True)
subprocess.run([sys.executable,"-I",F,run+"/a1.img","put","FDAUTO.BAT",run+"/a.bat",run+"/a.img"],check=True)
out=run+"/serial.txt"
if os.path.exists(out): os.remove(out)
p=subprocess.Popen([T+"/emu/qemu/qemu-system-i386.exe","-display","none","-audio","none","-monitor","stdio","-m",mb,"-cpu",cpu,"-accel","tcg","-no-reboot",
 "-drive",f"file={run}/a.img,if=floppy,format=raw","-drive",f"file={run}/c.img,if=ide,format=raw","-boot","a","-nic","none","-icount",os.environ.get("QEMU_RATE","shift=3,sleep=off"),"-serial","file:"+out,"-rtc","base=localtime"],
 creationflags=0x08000000|0x4000,cwd=run,stdin=subprocess.PIPE,stdout=subprocess.DEVNULL)
t=time.time()
try: p.wait(float(limit)); how="powered off"
except subprocess.TimeoutExpired:
 p.stdin.write(b"screendump screen.ppm\n"); p.stdin.flush(); time.sleep(1); p.kill(); p.wait(); how="stopped at the time limit"
print(open(out,"rb").read().decode("latin1").replace("\r","") if os.path.exists(out) else "no output"); print(f"[{how} after {time.time()-t:.0f} s]")
