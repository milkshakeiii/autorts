"""Draws a set's creatures as cards' worth of numbers, from its team file, all at one scale, for
the design note (design/holo-mode.md). Needs Pillow.

    python3 crates/tools/examples/holo/picture.py dinosaurs design/mockups/holo-dinosaur-creatures.png
"""
import colorsys, pathlib, sys, tomllib
from PIL import Image, ImageDraw, ImageFont

HERE = pathlib.Path(__file__).parent
ROOT = HERE.parents[3]
W, H, SCALE = 540, 500, 2
SHEET, EDGE, PANEL = (58, 72, 54), (38, 48, 36), (74, 92, 66)
LABEL, VALUE, NOTE, GEM = (160, 172, 150), (222, 230, 208), (238, 206, 120), (140, 80, 200)
# What a card shows: its poses (animation, frame), and its lines of notes.
SHOWS = {
    "strider": ([("stand", 0), ("ranged", 3)], ["HITS AIR  CLIMBS CLIFFS", "FRENZY: FASTER FOR 6 S, COSTS 8 HEALTH"]),
    "raptor": ([("stand", 0), ("melee", 3)], ["CLIMBS CLIFFS", "HEALS BY 30% OF THE DAMAGE IT DOES"]),
    "quillback": ([("stand", 0), ("ranged", 4)], ["HITS WEAKEN ARMOR"]),
    "triceratops": ([("stand", 0)], ["CHARGE: RUSHES 4 TILES, EVERY 8 S"]),
    "pterosaur": ([("fly", 0)], ["FLIES  HITS AIR  SEES INVISIBLE"]),
    "sauropod": ([("stand", 0)], ["HITS AIR", "ALLIES WITHIN 4 TILES: +20% DAMAGE, +15% SPEED"]),
    "toad": ([("stand", 0), ("melee", 3)], ["CLIMBS CLIFFS", "POISON SKIN: POISONS WHAT ATTACKS IT UP CLOSE"]),
    "treefrog": ([("fly", 0), ("ranged", 3)], ["FLIES  HITS AIR", "HITS SLOW"]),
    "axolotl": ([("stand", 0), ("special", 5)], ["HITS AIR", "HEALS ALLIES WITHIN 5 TILES, 20 HEALTH A SECOND"]),
    "caecilian": ([("stand", 0), ("ranged", 3)], ["SEES INVISIBLE  CLIMBS CLIFFS", "HITS POISON"]),
    "bullfrog": ([("stand", 0), ("melee", 5)], ["SWALLOW: TAKES 35% OF A TARGET'S WHOLE HEALTH"]),
    "salamander": ([("stand", 0), ("special", 5)], ["HITS AIR", "WILDFIRE: A CLOUD THAT POISONS ALL IN IT"]),
}


def font(size, bold=True):
    for path in ("/System/Library/Fonts/SFNSMono.ttf", "C:/Windows/Fonts/consolab.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf"):
        if pathlib.Path(path).exists():
            f = ImageFont.truetype(path, size)
            if bold and path.endswith("SFNSMono.ttf"):
                f.set_variation_by_name("Bold")
            return f
    return ImageFont.load_default(size)


def pose(sprite, anim, frame):
    """One frame facing south-east, its team colour blue, cut to what's drawn."""
    path = next((ROOT / "art").glob(f"*/{sprite}.toml"))
    d = tomllib.loads(path.read_text())
    (cw, ch), row = d["cell"], d[anim]["row"] + d["facings"].index("SE")
    box = (frame * cw, row * ch, (frame + 1) * cw, (row + 1) * ch)
    im = Image.open(path.parent / d["sheet"]).convert("RGBA").crop(box)
    mask = Image.open(path.parent / d["mask"]).crop(box)
    px, mk = im.load(), mask.load()
    for y in range(ch):
        for x in range(cw):
            r, g, b, a = px[x, y]
            if a and mk[x, y] == 1:
                v = max(r, g, b) / 255
                px[x, y] = (*(round(255 * c) for c in colorsys.hsv_to_rgb(0.62, 0.84, v)), a)
    im = im.crop(im.getbbox())
    return im.resize((im.width * SCALE, im.height * SCALE), Image.NEAREST)


def number(x):
    return f"{x:g}"


def card(draw, sheet, x, y, unit):
    draw.rectangle((x, y, x + W - 16, y + H - 12), fill=PANEL, outline=EDGE, width=3)
    draw.text((x + 14, y + 10), unit["name"].upper(), font=font(26), fill="white")
    gx, gy = x + W - 48, y + 30
    draw.polygon([(gx, gy - 22), (gx + 22, gy), (gx, gy + 22), (gx - 22, gy)], fill=GEM, outline=EDGE)
    draw.text((gx, gy), number(unit["supply"] + 1), font=font(20), fill="white", anchor="mm")
    poses, notes = SHOWS[unit["id"]]
    drawn = [pose(unit["sprite"], *p) for p in poses]
    wide = sum(p.width for p in drawn) + 30 * (len(drawn) - 1)
    px = x + (W - 16 - wide) // 2
    for p in drawn:
        sheet.paste(p, (px, y + 318 - p.height), p)
        px += p.width + 30
    hit, cost, d = unit["attack"][0], unit["cost"], unit["defenses"]
    rows = [
        [("MATTER", cost["matter"]), ("ENERGY", cost.get("energy", 0)), ("SUPPLY", unit["supply"]), ("SPEED", unit["speed"])],
        [("HEALTH", unit["health"]), ("ARMOR", f'{d["melee"]} {d["ranged"]} {d["special"]}'), ("DAMAGE", f'{number(hit["damage"])} / {hit["cooldown"]:.1f}s'), ("RANGE", "TOUCH" if hit["range"] <= 0.5 else hit["range"])],
    ]
    for r, row in enumerate(rows):
        for (name, value), dx in zip(row, (12, 132, 262, 417)):
            draw.text((x + dx, y + 334 + 48 * r), name, font=font(14, False), fill=LABEL)
            draw.text((x + dx, y + 352 + 48 * r), value if isinstance(value, str) else number(value), font=font(20), fill=VALUE)
    for i, line in enumerate(notes):
        draw.text((x + 12, y + 436 + 19 * i), line, font=font(15), fill=NOTE)


team, out = sys.argv[1:3]
units = {u["id"]: u for u in tomllib.loads((HERE / f"{team}.toml").read_text())["unit"]}
shown = [units[i] for i in SHOWS if i in units]
sheet = Image.new("RGB", (2 * W, (len(shown) + 1) // 2 * H + 8), SHEET)
draw = ImageDraw.Draw(sheet)
for i, u in enumerate(shown):
    card(draw, sheet, 8 + i % 2 * W, 8 + i // 2 * H, u)
sheet.save(out, optimize=True)
