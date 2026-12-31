#!/usr/bin/env -S uv run --no-project --with fonttools==4.69.1 python
"""Makes the fonts of the app from the original Noto fonts.

Run it with the original files after a new Chinese character came into the catalog:

    scripts/fonts.py ~/Downloads/NotoSansSC.ttf

- It keeps the weights that the app uses.
- The line is as tall as the letters are. The originals leave room for signs above signs, so words would not fit in a
  button.
- Noto Naskh Arabic has Latin letters and digits with serifs. It gets the plain ones of Noto Sans Arabic, which must be in the
  same folder.
- The Chinese font holds the characters of the catalog only, because all of them take 17 MB. The system draws the others,
  such as the ones in a name that a person types.
"""

import copy
import re
import sys
from pathlib import Path

from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

HOME = Path(__file__).resolve().parent.parent / "crates/app"
THEME = HOME / "ui/theme"
# The room over and under the line of the letters, for a size of 1.
LINES = {
    "NotoNaskhArabic": (0.98, 0.43),
    "NotoKufiArabic": (1.05, 0.46),
    "NotoSansDevanagari": (0.92, 0.40),
    "NotoSansSC": (0.94, 0.26),
}


def characters() -> str:
    """The characters of the Chinese catalog, and the ones that every language uses."""
    catalog = (HOME / "translations/zh/LC_MESSAGES/midmari.po").read_text()
    texts = "".join(re.findall(r'^msgstr.*?"(.*)"$', catalog, re.MULTILINE))
    latin = "".join(map(chr, [*range(0x20, 0x7F), *range(0xA0, 0x100)]))
    return "".join(sorted(set(texts + latin + "中文，。、：；！？（）《》“”‘’…–—")))


def light_to_bold(font: TTFont) -> TTFont:
    axes = {axis.axisTag for axis in font["fvar"].axes}
    limits = {"wght": (400, 400, 700)} | ({"wdth": 100} if "wdth" in axes else {})
    return instantiateVariableFont(font, limits)


def take_latin(font: TTFont, other: TTFont) -> None:
    """Gives a font the letters, digits, and signs of another one, for every character that is not Arabic."""
    assert font["head"].unitsPerEm == other["head"].unitsPerEm
    ours, theirs = font.getBestCmap(), other.getBestCmap()
    latin = [c for c in ours if c in theirs and (0x20 <= c < 0x250 or 0x2010 <= c < 0x2070)]
    # Without this table, the widths of the heavier letters come from the letters themselves.
    if "HVAR" in font:
        del font["HVAR"]
    for char in latin:
        name, source = ours[char], theirs[char]
        letter = copy.deepcopy(other["glyf"][source])
        deltas = copy.deepcopy(other["gvar"].variations.get(source, []))
        if letter.isComposite():
            # The parts go along, under names that the font does not have.
            for part in letter.components:
                new = f"latin.{part.glyphName}"
                if new not in font["glyf"].glyphs:
                    base = copy.deepcopy(other["glyf"][part.glyphName])
                    assert not base.isComposite(), part.glyphName
                    font["glyf"][new] = base
                    font["hmtx"][new] = other["hmtx"][part.glyphName]
                    font["gvar"].variations[new] = copy.deepcopy(other["gvar"].variations.get(part.glyphName, []))
                part.glyphName = new
        font["glyf"][name] = letter
        font["hmtx"][name] = other["hmtx"][source]
        font["gvar"].variations[name] = deltas
    # The distances between two letters were made for the other shapes.
    used = {ours[char] for char in latin}
    for lookup in font["GPOS"].table.LookupList.Lookup:
        for table in lookup.SubTable:
            table = getattr(table, "ExtSubTable", table)
            if table.LookupType == 2:
                keep = [k for k, glyph in enumerate(table.Coverage.glyphs) if glyph not in used]
                if table.Format == 1:
                    table.PairSet = [table.PairSet[k] for k in keep]
                    table.PairSetCount = len(keep)
                table.Coverage.glyphs = [table.Coverage.glyphs[k] for k in keep]


def make(source: Path) -> None:
    name = source.stem
    font = TTFont(source)
    if name == "NotoSansSC":
        text = characters()
        options = Options(layout_features=["*"], notdef_outline=True)
        subsetter = Subsetter(options)
        subsetter.populate(text=text)
        subsetter.subset(font)
        (THEME / "NotoSansSC.txt").write_text(text.strip() + "\n")
        # The original starts at the weight Thin, and its name says so.
        for record in font["name"].names:
            if record.nameID in (1, 4, 6, 16):
                family = "NotoSansSC" if record.nameID == 6 else "Noto Sans SC"
                record.string = family
    if "fvar" in font:
        font = light_to_bold(font)
    if name == "NotoNaskhArabic":
        take_latin(font, light_to_bold(TTFont(source.with_name("NotoSansArabic.ttf"))))
    up, down = (round(part * font["head"].unitsPerEm) for part in LINES[name])
    head, table = font["hhea"], font["OS/2"]
    head.ascent, head.descent, head.lineGap = up, -down, 0
    table.sTypoAscender, table.sTypoDescender, table.sTypoLineGap = up, -down, 0
    table.usWinAscent, table.usWinDescent = up, down
    font.save(THEME / f"{name}.ttf")
    print(f"{name}: {(THEME / f'{name}.ttf').stat().st_size // 1024} KB")


for path in sys.argv[1:]:
    make(Path(path))
