"""Build the static assets for the Caelestia for Windows website.

Run from the repository root:

    python -m pip install fonttools brotli pillow
    python site/tools/prepare_assets.py

Inputs (read from the repository):
    assets/fonts/GoogleSansFlex.ttf   the shell's UI font (SIL OFL 1.1)
    assets/wallpaper.webp             the shell's bundled wallpaper
    assets/caelestia-logo.svg         the shell's logo mark
    docs/screenshots/*.jpg            real captures of the release build

Outputs (written to site/assets):
    fonts/GoogleSansFlex-subset.woff2, fonts/GoogleSansFlex-LICENSE.txt
    wallpaper-1920.jpg, wallpaper-960.jpg
    logo.svg, favicon.svg, og.jpg
    shots/*.jpg
"""

from __future__ import annotations

import re
import shutil
import sys
from pathlib import Path

try:
    from fontTools import subset
    from fontTools.ttLib import TTFont
    from fontTools.varLib import instancer
    from PIL import Image, ImageDraw, ImageFont
except ImportError as exc:  # pragma: no cover - developer tool
    sys.exit("Missing dependency: {}. Install with: python -m pip install fonttools brotli pillow".format(exc.name))

ROOT = Path(__file__).resolve().parents[2]
ASSETS = ROOT / "assets"
SITE_ASSETS = ROOT / "site" / "assets"
FONTS = SITE_ASSETS / "fonts"
SHOTS = SITE_ASSETS / "shots"

PALETTE = {
    "surface": "#131317",
    "on_surface": "#e5e1e7",
    "on_surface_variant": "#c8c5d1",
    "primary": "#c2c1ff",
    "on_primary": "#2a2a60",
}

# Characters used on the page. Keep this list in sync when new text needs a
# glyph that is not plain ASCII (arrows, dashes, quotes, symbols).
UNICODES = list(range(0x20, 0x7F)) + [
    0xA0, 0xA9, 0xB7, 0xD7, 0xE9, 0x2013, 0x2014, 0x2018, 0x2019, 0x201C, 0x201D,
    0x2022, 0x2026, 0x2190, 0x2191, 0x2192, 0x2193, 0x2212, 0x2261, 0x2713,
]


def build_font() -> None:
    FONTS.mkdir(parents=True, exist_ok=True)
    font = TTFont(ASSETS / "fonts" / "GoogleSansFlex.ttf")
    axes = [(a.axisTag, a.defaultValue) for a in font["fvar"].axes]

    opts = subset.Options()
    opts.layout_features = ["kern", "liga", "calt", "tnum"]
    opts.name_IDs = [0, 1, 2, 3, 4, 5, 6, 13, 14]
    opts.notdef_outline = True
    opts.hinting = False
    sub = subset.Subsetter(options=opts)
    sub.populate(unicodes=UNICODES)
    sub.subset(font)

    # Keep the weight axis (100-1000). Pin the other axes at their defaults
    # so the web font stays small.
    pin = {tag: default for tag, default in axes if tag != "wght"}
    if pin:
        font = instancer.instantiateVariableFont(font, pin, inplace=False)

    font.flavor = "woff2"
    out = FONTS / "GoogleSansFlex-subset.woff2"
    font.save(out)
    shutil.copyfile(ASSETS / "fonts" / "GoogleSansFlex-LICENSE.txt", FONTS / "GoogleSansFlex-LICENSE.txt")
    print("font  ->", out.relative_to(ROOT), out.stat().st_size, "bytes")


def build_wallpaper() -> None:
    wp = Image.open(ASSETS / "wallpaper.webp").convert("RGB")
    for width, quality in ((1920, 78), (960, 72)):
        height = round(wp.height * width / wp.width)
        img = wp.resize((width, height), Image.LANCZOS)
        out = SITE_ASSETS / "wallpaper-{}.jpg".format(width)
        img.save(out, "JPEG", quality=quality, optimize=True, progressive=True, subsampling=1)
        print("wall  ->", out.relative_to(ROOT), out.stat().st_size, "bytes", img.size)


def build_logo() -> None:
    src = (ASSETS / "caelestia-logo.svg").read_text(encoding="utf-8")
    paths = re.findall(r'<path\b[^>]*?\bd="([^"]+)"', src, flags=re.S)
    if not paths:
        sys.exit("No paths found in assets/caelestia-logo.svg")
    group = re.search(r'<g\b[^>]*?\btransform="([^"]+)"', src)
    transform = ' transform="{}"'.format(group.group(1)) if group else ""
    body = "".join('<path d="{}"/>'.format(d) for d in paths)

    single_line = '<?xml version="1.0" encoding="UTF-8"?>\n'
    # logo.svg is always shown inside a lavender badge, so its fill is the
    # matching "on primary" colour from the shell palette.
    mark = '<g{} fill="{}">{}</g>'.format(transform, PALETTE["on_primary"], body)
    logo = '{}<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128" width="128" height="128">{}</svg>\n'.format(single_line, mark)
    (SITE_ASSETS / "logo.svg").write_text(logo, encoding="utf-8")

    favicon = (
        '{}<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128">'
        '<rect width="128" height="128" rx="30" fill="{}"/>'
        '<svg x="14" y="14" width="100" height="100" viewBox="0 0 128 128"><g{} fill="{}">{}</g></svg>'
        "</svg>\n"
    ).format(single_line, PALETTE["primary"], transform, PALETTE["on_primary"], body)
    (SITE_ASSETS / "favicon.svg").write_text(favicon, encoding="utf-8")
    print("logo  ->", (SITE_ASSETS / "logo.svg").relative_to(ROOT), (SITE_ASSETS / "logo.svg").stat().st_size, "bytes")
    print("icon  ->", (SITE_ASSETS / "favicon.svg").relative_to(ROOT), (SITE_ASSETS / "favicon.svg").stat().st_size, "bytes")


def _font(size: int, weight: int) -> ImageFont.FreeTypeFont:
    f = ImageFont.truetype(str(ASSETS / "fonts" / "GoogleSansFlex.ttf"), size)
    # Axis order in the fvar table: opsz, wdth, wght, GRAD, ROND, slnt.
    try:
        f.set_variation_by_axes([min(max(size, 6), 144), 100, weight, 0, 0, 0])
    except Exception:
        pass
    return f


def build_og() -> None:
    wp = Image.open(ASSETS / "wallpaper.webp").convert("RGB")
    target_w, target_h = 1200, 630
    scale = target_h / wp.height
    resized = wp.resize((round(wp.width * scale), target_h), Image.LANCZOS)
    left = (resized.width - target_w) // 2
    img = resized.crop((left, 0, left + target_w, target_h)).convert("RGBA")

    # Dark scrim: stronger on the left where the text sits.
    scrim = Image.new("RGBA", (target_w, target_h), (0, 0, 0, 0))
    px = scrim.load()
    for x in range(target_w):
        t = x / (target_w - 1)
        alpha = round(200 - 120 * t)
        for y in range(target_h):
            px[x, y] = (12, 12, 20, alpha)
    img = Image.alpha_composite(img, scrim).convert("RGB")

    draw = ImageDraw.Draw(img)
    x0, y0 = 84, 150

    label_font = _font(26, 600)
    draw.text((x0, y0), "CAELESTIA FOR WINDOWS  ·  v0.1.0", font=label_font, fill=PALETTE["primary"])

    title_font = _font(96, 640)
    draw.text((x0 - 4, y0 + 52), "The Caelestia desktop,", font=title_font, fill=PALETTE["on_surface"])
    draw.text((x0 - 4, y0 + 156), "native on Windows 11.", font=title_font, fill=PALETTE["on_surface"])

    sub_font = _font(34, 420)
    draw.text((x0, y0 + 294), "A Rust shell drawn with Direct2D. No Electron, no webview.", font=sub_font, fill=PALETTE["on_surface_variant"])

    pill_font = _font(27, 600)
    pill_text = "GitHub  ·  Plutonium-Workshop/caelestia4win"
    tw = draw.textlength(pill_text, font=pill_font)
    px0, py0, px1, py1 = x0, y0 + 368, x0 + tw + 56, y0 + 368 + 56
    draw.rounded_rectangle((px0, py0, px1, py1), radius=28, fill=PALETTE["primary"])
    draw.text((px0 + 28, py0 + 12), pill_text, font=pill_font, fill=PALETTE["on_primary"])

    out = SITE_ASSETS / "og.jpg"
    img.save(out, "JPEG", quality=84, optimize=True, progressive=True)
    print("og    ->", out.relative_to(ROOT), out.stat().st_size, "bytes")


def copy_shots() -> None:
    SHOTS.mkdir(parents=True, exist_ok=True)
    count = 0
    for shot in sorted((ROOT / "docs" / "screenshots").glob("*.jpg")):
        shutil.copyfile(shot, SHOTS / shot.name)
        count += 1
    print("shots ->", count, "files copied to", SHOTS.relative_to(ROOT))


def main() -> None:
    SITE_ASSETS.mkdir(parents=True, exist_ok=True)
    build_font()
    build_wallpaper()
    build_logo()
    build_og()
    copy_shots()


if __name__ == "__main__":
    main()
