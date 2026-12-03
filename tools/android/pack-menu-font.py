"""Encode the verified menu TTC for the Android APK (build-time only)."""
import hashlib
import lzma
from pathlib import Path
import sys

source, output, expected = sys.argv[1:]
font = Path(source).read_bytes()
if hashlib.sha256(font).hexdigest() != expected:
    raise SystemExit("Unexpected menu font SHA-256")
encoded = lzma.compress(font, format=lzma.FORMAT_XZ, check=lzma.CHECK_CRC64, preset=6)
if lzma.decompress(encoded, format=lzma.FORMAT_XZ, memlimit=16 * 1024**2) != font:
    raise SystemExit("Menu font did not survive XZ round trip")
with Path(output).open("xb") as handle:
    handle.write(encoded)
print(f"Menu font XZ: {len(font)} -> {len(encoded)} bytes")
