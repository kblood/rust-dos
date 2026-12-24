"""Counts one picture of the renderer, instruction by instruction, with TetriumDX's published costs and a simulated data cache.

python -I count.py <count.elf> <folder with unicorn and capstone> [view 1-5] [low] [tape] [WIDTHxHEIGHT] [top N] [asm FILE]

`tape`: the program is `tape`, the last picture of a tape, instead of `count`, a view of the city.

What comes out are counts, not times of this PC. Cycles use the table in Tetrium's README: 1 for most instructions, 4 for a
multiply, 8 for a jump that goes another way than the last time. Misses are of a 32 KB cache, 8 ways, lines of 128 bytes.
"""
import collections, struct, subprocess, sys, zlib
elf, lib, *words = sys.argv[1:]
sys.path.insert(0, lib)
from unicorn import *
from unicorn.x86_const import *
import capstone
from capstone import x86_const as X

VIEWS = [((120.0, 3.2, 251.0), 84, 2, 0), ((300.0, 5.5, 262.0), 48, 8, 0), ((322.0, 1.7, 252.0), 306, -18, 0), ((60.0, 96.0, 40.0), 42, 22, 0), ((336.0, 9.0, 246.0), 302, -6, 1)]
view = next((int(w) for w in words if w in tuple("12345")), 1)
size = next((tuple(map(int, w.split("x"))) for w in words if "x" in w), (320, 200))
top = int(words[words.index("top") + 1]) if "top" in words else 25
low, tape = "low" in words, "tape" in words
data = open(elf, "rb").read()
u32 = lambda at: struct.unpack_from("<I", data, at)[0]
u16 = lambda at: struct.unpack_from("<H", data, at)[0]
uc = Uc(UC_ARCH_X86, UC_MODE_32)
uc.mem_map(0, 64 << 20)
text = None
for i in range(u16(44)):
    ph = struct.unpack_from("<8I", data, u32(28) + i * 32)
    if ph[0] == 1:
        uc.mem_write(ph[2], data[ph[1]:ph[1] + ph[4]])
        if ph[6] & 1: text = (ph[2], data[ph[1]:ph[1] + ph[4]])
symbols = {}
for i in range(u16(48)):
    sh = struct.unpack_from("<10I", data, u32(32) + i * 40)
    if sh[1] == 2:
        strings = struct.unpack_from("<10I", data, u32(32) + sh[6] * 40)[4]
        for at in range(sh[4], sh[4] + sh[5], 16):
            name, value = struct.unpack_from("<II", data, at)
            symbols[data[strings + name:data.index(b"\0", strings + name)].decode()] = value
begin, end = symbols["count_begin"], symbols["count_end"]
cs = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_32)
cs.detail = True

blocks, code = collections.Counter(), {}
taken, wrong = {}, collections.Counter()
state = dict(on=0, last=None)
sets = [[] for _ in range(32)]
misses, reads, writes = collections.Counter(), collections.Counter(), collections.Counter()

def block(_, at, length, __):
    if at == begin: state["on"] += 1
    if at == end and state["on"] == 2: state["on"] = 3
    if state["on"] != 2: return
    if at not in code: code[at] = length
    blocks[at] += 1
    last = state["last"]
    if last is not None:
        if taken.get(last, at) != at: wrong[last] += 1
        taken[last] = at
    state["last"] = at
def memory(_, kind, at, length, value, __):
    if state["on"] not in (1, 2): return
    line = at >> 7
    ways = sets[line & 31]
    here = state["last"] or 0
    if kind == UC_MEM_READ:
        if line in ways: ways.remove(line)
        else:
            if len(ways) == 8: ways.pop(0)
            if state["on"] == 2: misses[here, line] += 1
        ways.append(line)
        if state["on"] == 2: reads[here] += 1
    elif state["on"] == 2:
        writes[here] += 1
uc.hook_add(UC_HOOK_BLOCK, block)
uc.hook_add(UC_HOOK_MEM_READ | UC_HOOK_MEM_WRITE, memory)
(x, y, z), yaw, pitch, night = VIEWS[view - 1]
turn = lambda d: round(d / 360 * 65536) & 0xFFFF
args = [0, size[0], size[1], 2 if "coarser" in words else 1 if "coarse" in words else int(low), int(x * 65536), int(y * 65536), int(z * 65536), turn(yaw), turn(pitch), night]
stack = symbols["__stack_top"] - 64
uc.mem_write(stack, struct.pack("<10i", *args))
uc.reg_write(UC_X86_REG_ESP, stack)
pixels = []
uc.hook_add(UC_HOOK_CODE, lambda *_: pixels.append(struct.unpack("<I", uc.mem_read(uc.reg_read(UC_X86_REG_ESP) + 4, 4))[0]), begin=end, end=end)
uc.emu_start(symbols["_start"], symbols.get("nowhere", 0))
picture = bytes(uc.mem_read(pixels[-1], size[0] * size[1]))

cost = {}
def price(i):
    m = i.mnemonic
    if m in ("mul", "imul"): return 4
    if m in ("div", "idiv"): return 36
    if m == "ret": return 2
    if m.startswith("j") or m == "call": return 1.5
    if i.id in (X.X86_INS_SHL, X.X86_INS_SHR, X.X86_INS_SAR, X.X86_INS_ROL, X.X86_INS_ROR, X.X86_INS_SHRD, X.X86_INS_SHLD) and i.op_str.endswith("cl"): return 2
    return 1
count, cycles = collections.Counter(), collections.Counter()
kinds = collections.Counter()
for at, n in blocks.items():
    ins = list(cs.disasm(bytes(uc.mem_read(at, code[at])), at))
    for i in ins:
        count[i.address] += n
        cycles[i.address] += n * price(i)
        kinds[i.mnemonic] += n
    cycles[ins[-1].address] += 8 * wrong[at]
total, cyc, miss = sum(count.values()), sum(cycles.values()), sum(misses.values())
print(f"{'tape' if tape else f'view {view}'} {size[0]}x{size[1]}{' low' if low else ''}: crc {zlib.crc32(picture):08x}, {total:,} instructions, {cyc:,.0f} cycles without misses ({8 * sum(wrong.values()):,} for {sum(wrong.values()):,} jumps guessed wrong), {sum(reads.values()):,} reads, {sum(writes.values()):,} writes, {miss:,} missed lines")
if "asm" in words:
    # Every instruction that ran, with how often and at what cost.
    starts = sorted((v, k) for k, v in symbols.items() if v)
    with open(words[words.index("asm") + 1], "w") as listing:
        import bisect
        last = None
        for at in sorted(blocks):
            for i in cs.disasm(bytes(uc.mem_read(at, code[at])), at):
                name = starts[bisect.bisect_right(starts, (i.address, "~")) - 1][1]
                if name != last: print(f"\n{name}", file=listing); last = name
                print(f"{count[i.address]:8} {cycles[i.address]:9.0f} {i.address:x} {i.mnemonic} {i.op_str}", file=listing)
print("most used:", ", ".join(f"{k} {v:,}" for k, v in kinds.most_common(14)))

where = sorted(count)
out = subprocess.run(["C:/Program Files/LLVM/bin/llvm-symbolizer.exe", "--obj=" + elf, "--inlines", "--functions=short", "--output-style=GNU", "--no-demangle", "--addresses"], input="\n".join(hex(a) for a in where), capture_output=True, text=True).stdout
chains, at = {}, None
lines = iter(out.splitlines())
for l in lines:
    if l.startswith("0x"): at = int(l, 16); chains[at] = []; continue
    place = next(lines)
    chains[at].append((l.split("(")[0].strip(), place.replace("\\", "/").split("/")[-1].split(" ")[0]))
import re
def plain(n):
    parts = re.findall(r"(\d+)([A-Za-z_.$][\w.$]*)", n)
    n = re.sub(r"^_RN?", "", n)
    names = []
    for m in re.finditer(r"(\d+)_?([A-Za-z_]\w*)", n):
        k = int(m[1]); names.append(m[2][:k])
    return "::".join(x for x in names if x not in ("soft", "Pen", "oc_amiga_render", "core", "u8"))[-60:] or n[:60]
inner, lines_, phase = (collections.defaultdict(lambda: [0, 0, 0]) for _ in range(3))
by_block_miss = collections.Counter()
for (b, _), n in misses.items(): by_block_miss[b] += n
def own(chain):
    for n, p in chain:
        if p.split(":")[0] in ("soft.rs", "front.rs", "main.rs", "city.rs", "fixed.rs", "turn.rs", "num.rs", "light.rs", "tape.rs"): return n, p
    return chain[-1] if chain else ("?", "?")
for a in where:
    c = chains.get(a) or [("?", "?")]
    n, p = own(c)
    outer = next((q for m, q in reversed(c) if q.startswith("soft.rs") or q.startswith("front.rs")), p)
    named = "/".join(dict.fromkeys(plain(m) for m, q in c if q.split(":")[0] in ("soft.rs", "front.rs", "fixed.rs", "turn.rs", "light.rs")))
    for table, key in ((inner, named[:110]), (lines_, p)):
        table[key][0] += count[a]; table[key][1] += cycles[a]
        if a in blocks: table[key][2] += by_block_miss[a]
for title, table in (("function", inner), ("line", lines_)):
    print(f"\n{'instr':>10} {'cycles':>10} {'misses':>7}  {title}")
    for key, (n, c, m) in sorted(table.items(), key=lambda t: -t[1][1])[:top]:
        print(f"{n:10,} {c:10,.0f} {m:7,}  {key}")
regions = collections.Counter()
for (b, line), n in misses.items(): regions[(line << 7) >> 14] += n
print("\nmissed lines by 16 KB of memory:", ", ".join(f"{k << 14:x}: {v}" for k, v in regions.most_common(12)))
