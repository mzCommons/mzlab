"""Draw the art of the installers in crates/mzlab-desktop/ (Pillow only; from the project root: python3 tools/make_installer_art.py).

- dmg-background.png (660x400) and dmg-background@2x.png (1320x800): the Mac installer window. The two icons sit on it at the positions of
  tools/dmg_settings.py (and tauri.conf.json bundle.macOS.dmg); the arrow and the line of text must line up with them.
- windows-sidebar.bmp (164x314, welcome and finish pages) and windows-header.bmp (150x57, inner pages) of the NSIS installer (bundle.windows.nsis).
Slate blue-grey: mid tone on purpose, the labels of Finder follow the system appearance (white in dark mode, black in light mode) and both must stay readable.
"""
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

DESK = Path(__file__).resolve().parents[1] / "crates" / "mzlab-desktop"
TOP, BOTTOM, INK, SOFT = (94, 108, 130), (72, 84, 104), (255, 255, 255), (214, 222, 234)
W, H = 660, 400
ICON_Y = 190                      # centre of the two icons (tools/dmg_settings.py, tauri.conf.json)


def font(size: int, scale: int) -> ImageFont.FreeTypeFont | ImageFont.ImageFont:
    for p in ("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", "/System/Library/Fonts/Helvetica.ttc"):
        if Path(p).exists():
            return ImageFont.truetype(p, size * scale)
    return ImageFont.load_default()


def gradient(w: int, h: int) -> Image.Image:
    col = Image.new("RGB", (1, h))
    for y in range(h):
        t = y / max(1, h - 1)
        col.putpixel((0, y), tuple(round(a + (b - a) * t) for a, b in zip(TOP, BOTTOM)))
    return col.resize((w, h))


def dmg(scale: int, out: Path) -> None:
    s = scale * 4                                   # drawn 4x larger, then shrunk, for smooth edges
    im = gradient(W * s, H * s)
    d = ImageDraw.Draw(im)
    d.text((W * s // 2, 66 * s), "Drag mzLab to Applications", font=font(26, s), fill=INK, anchor="mm")
    y, x0, x1 = ICON_Y * s, 262 * s, 398 * s
    d.line([(x0, y), (x1 - 6 * s, y)], fill=SOFT, width=6 * s)
    d.polygon([(x1 - 22 * s, y - 17 * s), (x1 + 4 * s, y), (x1 - 22 * s, y + 17 * s)], fill=SOFT)
    im.resize((W * scale, H * scale), Image.LANCZOS).save(out, optimize=True)


def logo(px: int) -> Image.Image:
    return Image.open(DESK / "icons" / "icon.png").convert("RGBA").resize((px, px), Image.LANCZOS)


def windows() -> None:
    side = gradient(164, 314)
    side.paste(logo(88), (38, 40), logo(88))
    ImageDraw.Draw(side).text((82, 150), "mzLab", font=font(22, 1), fill=INK, anchor="mm")
    side.save(DESK / "windows-sidebar.bmp")
    head = Image.new("RGB", (150, 57), (255, 255, 255))
    head.paste(logo(41), (101, 8), logo(41))
    head.save(DESK / "windows-header.bmp")


def main() -> None:
    dmg(1, DESK / "dmg-background.png")
    dmg(2, DESK / "dmg-background@2x.png")
    windows()


if __name__ == "__main__":
    main()
