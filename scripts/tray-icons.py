"""Draw the five tray icons (PLAN 3.7): a dot in the state's colour (Appendix C, dark
column), a ring for "not running". 44x44 PNGs, the menu bar's 22 pt at 2x. Run once:
python3 scripts/tray-icons.py; the PNGs are committed."""

import struct
import zlib
from pathlib import Path

SIZE = 44
STATES = {
    "working": (0x4C, 0x8D, 0xFF),
    "your_turn": (0x3D, 0xD6, 0x8C),
    "needs_approval": (0xFF, 0x5C, 0x5C),
    "needs_input": (0xFF, 0xB6, 0x4C),
    "not_running": (0x83, 0x88, 0x92),
}


def pixel(x: float, y: float, rgb: tuple[int, int, int], ring: bool) -> bytes:
    c = (SIZE - 1) / 2
    d = ((x - c) ** 2 + (y - c) ** 2) ** 0.5
    outer, inner = 15.0, 10.5
    # one pixel of soft edge, so the dot is not jagged
    a = max(0.0, min(1.0, outer + 0.5 - d))
    if ring:
        a = min(a, max(0.0, min(1.0, d - inner + 0.5)))
    return bytes([*rgb, round(a * 255)])


def png(rgb: tuple[int, int, int], ring: bool) -> bytes:
    rows = b"".join(
        b"\0" + b"".join(pixel(x, y, rgb, ring) for x in range(SIZE)) for y in range(SIZE)
    )
    chunk = lambda kind, data: (  # noqa: E731
        struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    )
    head = struct.pack(">IIBBBBB", SIZE, SIZE, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b"")


out = Path(__file__).resolve().parent.parent / "app/src-tauri/icons/tray"
out.mkdir(parents=True, exist_ok=True)
for name, rgb in STATES.items():
    (out / f"{name}.png").write_bytes(png(rgb, ring=name == "not_running"))
    print(out / f"{name}.png")
