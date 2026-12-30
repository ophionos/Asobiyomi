#!/usr/bin/env python3
"""Lets C++ exceptions work in the Ryubing emulator. Usage: patch-unwinder.py app.elf nm    (changes app.elf)

GCC 15's exception code has instructions for a shadow stack (GCS), behind a check that is always false on the Switch's
processor. The console never reaches them, but the emulator translates the whole function first and stops at what it doesn't
know. Inside the functions named _Unwind_* this replaces them with instructions that do nothing (D18)."""
import struct
import subprocess
import sys

path, nm = sys.argv[1:]
elf = bytearray(open(path, "rb").read())
table, entry, count = *struct.unpack_from("<Q", elf, 32), *struct.unpack_from("<HH", elf, 54)
segments = [struct.unpack_from("<IIQQQQ", elf, table + i * entry) for i in range(count)]


def in_file(address):
    for kind, _, offset, start, _, size in segments:
        if kind == 1 and start <= address < start + size:
            return offset + address - start
    sys.exit(f"{address:#x} is in no segment")


changed = 0
for line in subprocess.run([nm, "-S", path], check=True, capture_output=True, text=True).stdout.splitlines():
    parts = line.split()
    if len(parts) != 4 or not parts[3].startswith("_Unwind_") or parts[2] not in "tT":
        continue
    start = in_file(int(parts[0], 16))
    for at in range(start, start + int(parts[1], 16), 4):
        word, = struct.unpack_from("<I", elf, at)
        if word & ~31 == 0xD53B2520:  # mrs xN, gcspr_el0  ->  mov xN, xzr
            word = 0xAA1F03E0 | word & 31
        elif word & ~31 == 0xD52B7720:  # gcspopm  ->  nop
            word = 0xD503201F
        else:
            continue
        struct.pack_into("<I", elf, at, word)
        changed += 1
open(path, "wb").write(elf)
print(f"exception code: {changed} instructions made harmless for the emulator")
