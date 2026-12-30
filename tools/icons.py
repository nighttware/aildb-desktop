#!/usr/bin/env python3
# Draws the icon of the programs from the mark of aildb: a sheet with the
# record that a search found, over a second sheet. It writes aildb.svg,
# aildb.png (64) and aildb.ico (16, 32, 48 and 256) into installer/assets,
# and is run by hand when the mark or the palette changes. It needs Pillow.
# The points are those of Icon::Brand of src/icons.rs.
import io
import pathlib
import struct

from PIL import Image, ImageDraw

ASSETS = pathlib.Path(__file__).resolve().parent.parent / "installer" / "assets"
GROUND = "#1A1B16"
ACCENT = "#DFA63C"

# the mark for more than 20 points, and the one for 20 and less, which has the
# record that was found alone: (stroke, sheet, records, sheet under it)
LARGE = (
    1.9,
    [(12, 2.5), (21.5, 8), (12, 13.5), (2.5, 8)],
    [([(14.3, 6), (17.8, 8), (14.3, 10), (10.8, 8)], 1.0), ([(8.3, 6.9), (10.2, 8), (8.3, 9.1), (6.4, 8)], 0.5)],
    [(2.5, 14.5), (12, 20), (21.5, 14.5)],
)
SMALL = (
    2.0,
    [(12, 2), (22, 8), (12, 14), (2, 8)],
    [([(12.9, 5.6), (17, 8), (12.9, 10.4), (8.8, 8)], 1.0)],
    [(2, 15), (12, 21), (22, 15)],
)


def rgb(color):
    return tuple(int(color[i : i + 2], 16) for i in (1, 3, 5))


def placed(mark, size):
    """How much a point of the mark is moved and scaled in an icon of `size`."""
    scale = size * (0.74 if mark is LARGE else 0.82) / 24
    ys = [y for _, y in mark[1] + mark[3]]
    middle = (min(ys) + max(ys)) / 2
    return scale, size / 2 - 12 * scale, size / 2 - middle * scale


def drawn(size):
    """The icon as an image, drawn eight times larger and made small."""
    mark = SMALL if size <= 32 else LARGE
    big = size * 8
    scale, dx, dy = placed(mark, big)
    image = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    draw = ImageDraw.Draw(image)
    draw.rounded_rectangle((0, 0, big - 1, big - 1), big * 0.16, fill=GROUND)
    stroke, sheet, records, under = mark
    width = stroke * scale
    at = lambda points: [(x * scale + dx, y * scale + dy) for x, y in points]

    def line(points):
        draw.line(points, fill=ACCENT, width=round(width))
        for x, y in points:
            r = width / 2
            draw.ellipse((x - r, y - r, x + r, y + r), fill=ACCENT)

    line(at(sheet + sheet[:1]))
    line(at(under))
    for points, opacity in records:
        color = tuple(round(a * opacity + g * (1 - opacity)) for a, g in zip(rgb(ACCENT), rgb(GROUND)))
        draw.polygon(at(points), fill=color)
    return image.resize((size, size), Image.LANCZOS)


def png(size):
    out = io.BytesIO()
    drawn(size).save(out, "PNG", optimize=True)
    return out.getvalue()


def svg():
    stroke, sheet, records, under = LARGE
    scale, dx, dy = placed(LARGE, 256)
    said = lambda points: " ".join(f"{x:g},{y:g}" for x, y in points)
    lines = [
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256">',
        f'  <rect width="256" height="256" rx="41" fill="{GROUND}"/>',
        f'  <g transform="translate({dx:.2f} {dy:.2f}) scale({scale:.4f})" fill="none" stroke-width="{stroke}"'
        ' stroke-linecap="round" stroke-linejoin="round">',
        f'    <polygon points="{said(sheet)}" stroke="{ACCENT}"/>',
    ]
    for points, opacity in records:
        lines.append(f'    <polygon points="{said(points)}" fill="{ACCENT}" fill-opacity="{opacity:g}"/>')
    lines += [f'    <polyline points="{said(under)}" stroke="{ACCENT}"/>', "  </g>", "</svg>", ""]
    return "\n".join(lines)


def ico(sizes):
    images = [png(size) for size in sizes]
    head = struct.pack("<HHH", 0, 1, len(sizes))
    at = len(head) + 16 * len(sizes)
    for size, data in zip(sizes, images):
        side = size % 256
        head += struct.pack("<BBBBHHII", side, side, 0, 0, 1, 32, len(data), at)
        at += len(data)
    return head + b"".join(images)


(ASSETS / "aildb.svg").write_text(svg())
(ASSETS / "aildb.png").write_bytes(png(64))
(ASSETS / "aildb.ico").write_bytes(ico([16, 32, 48, 256]))
