"""Makes src/lib/monMoves.json: what each movement of the Pokémon does to their drawing, picture by picture.

It runs the engine's own code, already compiled, in an ARM emulator, and writes down where the drawing is, how it is
turned and stretched and what colour it is lit with. Nothing of the game's art or texts is read or kept.

    pip install unicorn
    python3 movimientos.py <engine folder>/pokeemerald.elf <engine folder>/include/pokemon_animation.h

Each movement is a list of nine: x, y, the four numbers of the texture matrix (256 is 1), hidden, how much of the
light (of 16) and the light (5 bits a channel, red first). Each of them goes as value, how many pictures, value…
"""
import json
import math
import re
import struct
import subprocess
import sys
from pathlib import Path

from unicorn import UC_ARCH_ARM, UC_HOOK_CODE, UC_HOOK_INTR, UC_MODE_ARM, Uc
from unicorn.arm_const import UC_ARM_REG_CPSR, UC_ARM_REG_LR, UC_ARM_REG_PC, UC_ARM_REG_R0, UC_ARM_REG_R1
from unicorn.arm_const import UC_ARM_REG_R3, UC_ARM_REG_SP

OUT = Path(__file__).resolve().parents[2] / "src/lib/monMoves.json"
LONGEST = 700
# The engine is told to go back here: there is nothing.
STOP = 0x1000
SPRITE = 0x44

elf = Path(sys.argv[1])
listed = Path(sys.argv[2]).read_text(encoding="utf-8")
names = re.findall(r"\bANIM_\w+", listed.split("enum AnimFunctionIDs", 1)[1].split("}", 1)[0])
names = [n for n in names if n != "ANIM_COUNT"]

data = elf.read_bytes()
symbols = {}
for line in subprocess.run(["arm-none-eabi-nm", str(elf)], capture_output=True, text=True, check=True).stdout.splitlines():
    p = line.split()
    if len(p) == 3:
        symbols.setdefault(p[2], int(p[0], 16))

uc = Uc(UC_ARCH_ARM, UC_MODE_ARM)
for base, size in [(0, 0x4000), (0x02000000, 0x40000), (0x03000000, 0x8000), (0x04000000, 0x1000), (0x05000000, 0x1000),
                   (0x06000000, 0x18000), (0x07000000, 0x1000), (0x08000000, 0x2000000)]:
    uc.mem_map(base, size)
first, count = struct.unpack_from("<I", data, 28)[0], struct.unpack_from("<H", data, 44)[0]
for i in range(count):
    kind, at, address, _, size, *_ = struct.unpack_from("<8I", data, first + 32 * i)
    if kind == 1 and size:
        uc.mem_write(address, data[at:at + size])


def bios(uc, _number, _):
    """The two things of the console's own code that the movements use: the matrices and the divisions."""
    what = uc.mem_read(uc.reg_read(UC_ARM_REG_PC) - 2, 1)[0]
    r = [uc.reg_read(UC_ARM_REG_R0 + i) for i in range(4)]
    if what == 0x0F:
        source, target, times, step = r
        for k in range(times):
            sx, sy, turn = struct.unpack("<hhH", uc.mem_read(source + 8 * k, 6))
            angle = (turn >> 8) / 128 * math.pi
            c, s = math.cos(angle), math.sin(angle)
            for j, v in enumerate([int(sx * c), int(-sx * s), int(sy * s), int(sy * c)]):
                uc.mem_write(target + j * step, struct.pack("<h", max(-32768, min(32767, v))))
            target += step * 4
    elif what == 0x06:
        a, b = [struct.unpack("<i", struct.pack("<I", x))[0] for x in r[:2]]
        q = int(a / b)
        uc.reg_write(UC_ARM_REG_R0, q & 0xFFFFFFFF)
        uc.reg_write(UC_ARM_REG_R1, (a - q * b) & 0xFFFFFFFF)
        uc.reg_write(UC_ARM_REG_R3, abs(q))
    else:
        raise SystemExit(f"swi {what:#x}")


lights = []


def lit(uc, _address, _size, _):
    lights.append([uc.reg_read(UC_ARM_REG_R0 + i) for i in (2, 3)])


uc.hook_add(UC_HOOK_INTR, bios)
uc.hook_add(UC_HOOK_CODE, lit, begin=symbols["BlendPalette"], end=symbols["BlendPalette"])


def call(function, *args):
    # First the mode: the stack and the way back are its own.
    uc.reg_write(UC_ARM_REG_CPSR, 0x1F)
    for i, a in enumerate(args):
        uc.reg_write(UC_ARM_REG_R0 + i, a & 0xFFFFFFFF)
    uc.reg_write(UC_ARM_REG_SP, 0x03007E00)
    uc.reg_write(UC_ARM_REG_LR, STOP | 1)
    uc.emu_start((symbols[function] if isinstance(function, str) else function) | 1, STOP, count=2000000)
    if uc.reg_read(UC_ARM_REG_PC) & ~1 != STOP:
        raise SystemExit(f"{function}: it does not come back")


def read(form, address):
    return struct.unpack(form, uc.mem_read(address, struct.calcsize(form)))[0]


def pictures(number):
    sprite, nothing = symbols["gSprites"], symbols["SpriteCallbackDummy"] & ~1
    call("ResetSpriteData")
    call("ResetTasks")
    # One of 64x64 that can be turned, in use, with its poses already over.
    uc.mem_write(sprite, bytes(SPRITE))
    uc.mem_write(sprite, struct.pack("<HHH", 1 << 8, 3 << 14, 1 << 12))
    uc.mem_write(sprite + 0x1C, struct.pack("<I", nothing | 1))
    uc.mem_write(sprite + 0x20, struct.pack("<hh", 176, 40))
    uc.mem_write(sprite + 0x2C, bytes([0x40]))
    uc.mem_write(sprite + 0x3E, bytes([1, 0x10]))
    call("LaunchAnimationTaskForFrontSprite", sprite, number)
    out = []
    while len(out) < LONGEST:
        call("RunTasks")
        now = read("<I", sprite + 0x1C) & ~1
        lights.clear()
        if now != nothing:
            call(now, sprite)
        call("AnimateSprite", sprite)
        matrix = symbols["gOamMatrices"] + 8 * ((read("<H", sprite + 2) >> 9) & 31)
        turned = [read("<h", matrix + 2 * k) for k in range(4)] if (read("<H", sprite) >> 8) & 1 else [0] * 4
        light = lights[-1] if lights else out[-1][7:] if out else [0, 0]
        hidden = (uc.mem_read(sprite + 0x3E, 1)[0] >> 2) & 1
        # Nobody has written in the matrix: it is not turned.
        turned = turned if any(turned) else [256, 0, 0, 256]
        out.append([read("<h", sprite + 0x24), read("<h", sprite + 0x26), *turned, hidden, *light])
        if read("<I", sprite + 0x1C) & ~1 == nothing:
            return out
    raise SystemExit(f"{names[number]}: it does not end")


def short(values):
    out = []
    for v in values:
        if out and out[-2] == v:
            out[-1] += 1
        else:
            out += [v, 1]
    return out


lines = []
for number, name in enumerate(names):
    channels = [short(c) for c in zip(*pictures(number))]
    lines.append(f"  {json.dumps(name)}: {json.dumps(channels, separators=(',', ':'))}")
OUT.write_text("{\n" + ",\n".join(lines) + "\n}\n", encoding="utf-8")
print(len(names), "->", OUT)
