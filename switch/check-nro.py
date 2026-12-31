#!/usr/bin/env python3
"""Checks a built .nro and its .elf for mistakes that only show on a console. Usage: check-nro.py app.nro app.elf nm"""
import pathlib
import struct
import subprocess
import sys

nro_path, elf_path, nm = sys.argv[1:]
nro = open(nro_path, "rb").read()
problems = []


def check(ok, text):
    print(("ok    " if ok else "WRONG ") + text)
    if not ok:
        problems.append(text)


check(nro[16:20] == b"NRO0", "has an NRO header")
size = struct.unpack_from("<I", nro, 24)[0]
check(nro[size:size + 4] == b"ASET", "has the block with name and icon (loaders refuse a file without it)")
if nro[size:size + 4] == b"ASET":
    icon_at, icon_size, nacp_at, nacp_size = struct.unpack_from("<4Q", nro, size + 8)
    nacp = nro[size + nacp_at:size + nacp_at + nacp_size]
    name = nacp[:0x200].split(b"\0")[0].decode()
    check(name == "Asobiyomi", f"is named {name!r}")
    icon = (pathlib.Path(__file__).parent.parent / "app/icon/asobiyomi.jpg").read_bytes()
    check(nro[size + icon_at:size + icon_at + icon_size] == icon, "has our own icon")

    romfs_size = struct.unpack_from("<Q", nro, size + 48)[0]
    check(romfs_size > 0, "carries its labels, layouts and fonts")
    check(b"NintendoExt003" not in nro and b"nintendo_udsg" not in nro, "carries none of Nintendo's fonts")

symbols, addresses = {}, {}
for line in subprocess.run([nm, elf_path], check=True, capture_output=True, text=True).stdout.splitlines():
    parts = line.split()
    symbols[parts[-1]] = parts[-2]
    if len(parts) == 3:
        addresses[parts[-1]] = int(parts[0], 16)
for wanted, why in [
    ("__wrap_pthread_create", "threads get their thread-local memory"),
    ("main_thread_pointer", "the main thread gets its thread-local memory"),
    ("asobi_net_fetch", "networking is linked in"),
    ("mbedtls_ssl_handshake", "with our own HTTPS, not the console's"),
    ("mbedtls_ssl_tls13_handshake_client_step", "which speaks TLS 1.3"),
    ("asobi_start", "the core is linked in"),
]:
    check(symbols.get(wanted) in ("T", "t"), f"{wanted}: {why}")
check(addresses.get("asobi_tls_first") == 0, "the zeroes for the emulator come first in thread-local memory")
missing = [name for name, kind in symbols.items() if kind == "U"]
check(not missing, f"nothing is left unresolved {missing[:5]}")
sys.exit(1 if problems else 0)
