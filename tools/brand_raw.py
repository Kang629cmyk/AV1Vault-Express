"""Convert the 月影幽蘭 signature PNGs into the raw bitmaps the EXE embeds.

GDI cannot decode PNG, so each signature is stored as: u32 width, u32 height (little-endian),
then top-down rows of premultiplied BGRA, ready for a 32-bit DIB section and AlphaBlend.
Source: J:\\MoonshadeOrchid-Brand\\signature (copied to assets/brand). Needs Pillow.
Usage: python tools/brand_raw.py
"""
from pathlib import Path
import struct

from PIL import Image

BRAND = Path(__file__).resolve().parents[1] / 'assets' / 'brand'
for png in sorted(BRAND.glob('moon-jade-signature-*px.png')):
    im = Image.open(png).convert('RGBA')
    out = bytearray(struct.pack('<II', *im.size))
    px = im.tobytes()
    for i in range(0, len(px), 4):
        r, g, b, a = px[i:i + 4]
        out += bytes(((b * a + 127) // 255, (g * a + 127) // 255, (r * a + 127) // 255, a))
    raw = png.with_suffix('.bgra')
    raw.write_bytes(out)
    print(raw.name, im.size, len(out))
