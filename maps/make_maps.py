"""Draws the six maps beside the demo map (2026-12-12): Claude's drafts, all kept by Henry
("I think we should keep them all until we discover strong evidence against one").

Two briefs, agreed with Henry: open ground (Back door, Two fronts, Mesa) and broken ground
(Fords, The canyon, Causeways). His rules for them: at most two ways into a main on foot; a
main may be more exposed to climbers and fliers; maps keep some water, but needn't make a
swim-only unit worth having.

On the maps that are turned half way round to make the other side (all but Two fronts),
every ramp is on a cliff that faces east or west. A cliff that faces north has no blocked
row (Henry, 2026-12-05), so a ramp through one lets a big unit use all its columns, and its
twin through a south-facing cliff only the middle ones: the two sides' ramps wouldn't match.

Run: python make_maps.py  (writes NAME.txt, NAME.toml and NAME.png beside this file, and
overview.png; with names, as in `python make_maps.py fords mesa`, only those maps)
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from mapkit import Kit, rect, disc, ellipse, stroke, MATTER, BASE  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))


def back_door():
    """Corner mains on plateaus, each with a wide front ramp to its natural and a narrower
    back ramp on another side, below its workers."""
    k = Kit('back-door', 128, 96, title='BACK DOOR (open ground)')
    k.raise_(rect(0, 0, 33, 27))                     # the main's plateau, in the corner
    k.ramp(31, 13, 5, 7)                             # front ramp, east, 7 wide
    k.lower(rect(9, 20, 15, 27))                     # a bay cut into the plateau's south side
    k.ramp(6, 20, 5, 5)                              # back door: down the bay's west wall, 5 wide, below the workers
    k.main(12, 11)
    k.expansion(43, 14, 'row_n', 'NATURAL')
    k.expansion(8, 44, 'arc_w', 'BACK BASE')        # outside the back door: taking it covers the door
    k.expansion(70, 8, 'arc_n', 'THIRD')
    k.expansion(36, 62, 'row_w', 'FOURTH')
    # A hill off the centre on each side, with one ramp: somewhere to watch from.
    k.raise_(rect(50, 32, 60, 41))
    k.ramp(59, 34, 4, 5)
    # A little water: ponds that split the ways across the middle.
    k.water(disc(63.5, 47.5, 4.5))
    k.water(ellipse(24, 74, 6, 4))
    # Energy scattered through the middle, unevenly.
    for (x, y) in [(40, 34), (58, 22), (74, 30), (22, 56), (50, 52), (86, 14)]:
        k.energy(x, y)
    k.label(33, 21, 'front ramp')
    k.label(12, 30, 'back door')
    k.note("The front ramp leads to the natural. The back door comes up from a bay 3 tiles below the main's matter;")
    k.note("the bay opens toward the back base, so taking that base is how a side covers its back door.")
    return k.finish(HERE)


def two_fronts():
    """Mains half way up the west and east edges, each with a ramp north and a ramp south
    and a natural below each. The workers stand at the cliff that faces the middle."""
    k = Kit('two-fronts', 128, 96, symmetry='mirror_x', title='TWO FRONTS (open ground; mirrored left to right)')
    k.raise_(rect(0, 32, 29, 63))
    k.ramp(12, 30, 7, 5)                             # north ramp, 7 wide
    k.ramp(12, 61, 7, 5)                             # south ramp, 7 wide
    k.main(15, 46, flip_x=True)                      # matter to the east, 4 tiles in from the cliff
    k.expansion(12, 19, 'arc_w', 'OPEN NATURAL', flip_y=True, energy=[(5, 8), (9, -2)])   # open ground, two energy nodes
    k.expansion(12, 74, 'arc_w', 'POCKET NATURAL')
    k.raise_(rect(27, 72, 29, 95))                   # the pocket's wall: its one opening is 8 wide
    k.expansion(44, 8, 'arc_n', 'NORTH THIRD')
    k.expansion(46, 82, 'row_n', 'SOUTH THIRD', flip_y=True)
    # A base on the line between the two sides, for whoever holds the middle.
    k.block(62, 46, 4, 3, BASE)
    for x in range(60, 64):
        k.put(x, 42, MATTER)
    k.energy(63, 52)
    k.name_spot(62, 46, 'MIDDLE BASE')
    # A hill over each lane, with one ramp toward the middle.
    k.raise_(rect(55, 16, 72, 26))
    k.ramp(61, 25, 6, 4)
    k.raise_(rect(55, 69, 72, 79))
    k.ramp(61, 67, 6, 4)
    # Rocks (high ground with no way up) and two ponds, to break up the middle.
    k.raise_(disc(40.5, 47.5, 3.2))
    k.water(ellipse(49, 37, 5, 3))
    k.water(ellipse(49, 58, 5, 3))
    for (x, y) in [(42, 42), (42, 52), (30, 8), (36, 88), (52, 47)]:
        k.energy(x, y)
    k.label(15, 28, 'north ramp')
    k.label(15, 67, 'south ramp')
    k.note("Two equal ramps: the south one comes down into a walled pocket with one opening, the north one onto open ground")
    k.note("with more energy. A main's matter is at the cliff that faces the middle, in reach of climbers and of fire from below.")
    return k.finish(HERE)


def mesa():
    """One ramp, but the main's plateau stands free of the map's edge: open ground all
    round it, and a base behind it."""
    k = Kit('mesa', 144, 104, title='MESA (open ground)')
    k.raise_(rect(12, 12, 44, 40))                   # 12 tiles of low ground behind it, north and west
    k.ramp(42, 30, 5, 7)                             # the one ramp, east, 7 wide
    k.main(24, 24)
    k.expansion(53, 31, 'row_n', 'NATURAL')
    k.expansion(5, 5, 'row_w', 'BACK BASE')          # in the corner behind the mesa
    k.expansion(22, 56, 'arc_w', 'THIRD')
    k.expansion(78, 9, 'arc_n', 'FOURTH')
    k.expansion(12, 86, 'arc_w', 'FAR BASE')
    k.water(disc(71.5, 51.5, 5.5))                   # a pond in the very middle
    k.raise_(disc(88.5, 36.5, 3.6))                  # rocks
    k.raise_(disc(44.5, 76.5, 3.2))
    k.raise_(rect(60, 58, 70, 66))                   # a hill off the centre on each side, with one ramp
    k.ramp(58, 60, 4, 5)
    for (x, y) in [(62, 18), (50, 48), (36, 66), (100, 20), (6, 44), (30, 92), (58, 84)]:
        k.energy(x, y)
    k.label(44, 38, 'ramp')
    k.note("One way in on foot, but ground on every side of the main: its matter is 5 tiles from the cliff behind it,")
    k.note("where climbers come up. The back base is a long walk round the mesa and a short climb or flight over it.")
    return k.finish(HERE)


def fords():
    """A river between the two sides with three fords; a third base on a shelf."""
    k = Kit('fords', 112, 112, title='FORDS (broken ground)')
    k.raise_(rect(0, 0, 30, 24))
    k.ramp(28, 13, 5, 5)                             # the one ramp, east, 5 wide
    k.main(12, 9)
    k.expansion(36, 22, 'row_w', 'NATURAL', flip_x=True)
    # The river, corner to corner, with a lake at each end.
    k.water(stroke([(-4, 115), (115, -4)], 9))
    k.water(disc(5, 106, 12))
    # Three fords: a narrow one in the middle, and a wider one toward each end.
    k.land(stroke([(47, 47), (64, 64)], 6))
    k.land(stroke([(20, 79), (32, 91)], 11))
    # The shelf: high ground along the top edge, its ramp at the far end from the main.
    k.raise_(rect(47, 0, 73, 15))
    k.ramp(71, 6, 5, 5)
    k.expansion(56, 7, 'row_n', 'SHELF BASE')
    k.expansion(34, 50, 'row_w', 'RIVER BASE')
    k.expansion(8, 68, 'arc_w', 'LAKE BASE')
    # Ridges that pinch the ways to the fords.
    k.raise_(ellipse(52, 34, 7, 2.4))
    k.raise_(ellipse(30, 63, 6, 2.4))
    for (x, y) in [(50, 46), (64, 34), (22, 40), (40, 58), (84, 12), (14, 84)]:
        k.energy(x, y)
    k.label(30, 19, 'ramp')
    k.label(46, 63, 'middle ford')
    k.label(19, 93, 'ford')
    k.note("Walkers and climbers cross the river only at the three fords, and the short way is the narrow middle one; fliers cross anywhere.")
    k.note("The shelf base's ramp is at its far end: a walk right round, or a short climb straight across from the main.")
    return k.finish(HERE)


def canyon():
    """A high massif fills the middle, split by a canyon: the short way is the canyon, 7
    wide and overlooked from both sides; the long ways go round."""
    k = Kit('canyon', 128, 96, title='THE CANYON (broken ground)')
    k.raise_(rect(0, 0, 30, 26))
    k.ramp(28, 14, 5, 5)                             # the one ramp, east, 5 wide
    k.main(12, 10)
    k.expansion(37, 13, 'row_n', 'NATURAL')
    # The shelf below the main, across a gully: its ramp is on its far side.
    k.raise_(rect(0, 30, 22, 50))
    k.ramp(20, 42, 5, 5)
    k.expansion(9, 38, 'row_w', 'SHELF BASE')
    # The massif, and the canyon through it from corner to corner.
    k.raise_(rect(44, 22, 83, 73))
    k.lower(stroke([(40, 17), (87, 78)], 8))
    # Each half of the massif has one ramp, and a base on top that looks down on the canyon.
    k.ramp(42, 50, 5, 5)
    k.expansion(52, 58, 'row_w', 'MESA BASE', energy=[(2, -6)])
    k.expansion(70, 7, 'arc_n', 'THIRD')             # on the north road
    k.expansion(26, 70, 'arc_w', 'FOURTH')
    # A lake on each road round the massif, and a ridge, to narrow them.
    k.water(ellipse(34, 90, 7, 4))
    k.raise_(rect(36, 60, 38, 76))
    for (x, y) in [(50, 12), (38, 34), (30, 82), (98, 10), (47, 40), (100, 30)]:
        k.energy(x, y)
    k.label(30, 20, 'ramp')
    k.label(60, 44, 'canyon')
    k.note("The canyon is the short way and the narrow one, under high ground on both sides. The roads round the massif are longer and wider.")
    k.note("Climbers go straight over everything. The shelf base is a long walk from the main and a short climb.")
    return k.finish(HERE)


def causeways():
    """Land in a lake: lobes joined by causeways, all on one level."""
    k = Kit('causeways', 104, 104, title='CAUSEWAYS (broken ground)')
    k.water(rect(0, 0, 103, 103))
    k.land(rect(0, 0, 24, 24) | ellipse(18, 17, 20, 18))        # the main's lobe, in the corner
    k.land(ellipse(15, 52, 14, 12))                              # the natural's
    k.land(ellipse(52, 14, 13, 11))                              # the third's
    k.land(ellipse(13, 87, 13, 12) | rect(0, 80, 14, 103))      # the pocket's, in the far corner
    k.land(disc(51.5, 51.5, 11.5))                               # the middle island
    front = stroke([(15, 32), (15, 44)], 6)
    back = stroke([(34, 15), (42, 15)], 4)
    k.land(front | back)
    k.gate(rect(12, 36, 18, 37) | rect(37, 13, 38, 17))         # where the two ways leave the main's lobe
    k.land(stroke([(26, 52), (42, 52)], 5))                      # natural to the middle island
    k.land(stroke([(21, 61), (42, 84)], 8))                      # natural to the other side's third
    k.land(stroke([(14, 62), (14, 77)], 5))                      # natural to the pocket
    k.main(11, 10)
    k.expansion(12, 51, 'row_w', 'NATURAL')
    k.expansion(50, 12, 'row_n', 'THIRD')
    k.expansion(10, 88, 'row_w', 'POCKET')
    for (x, y) in [(46, 46), (50, 56), (26, 22), (22, 44)]:
        k.energy(x, y)
    k.label(15, 39, 'front')
    k.label(38, 19, 'back')
    k.note("No high ground: water does the walling, so climbers gain nothing here and fliers go anywhere.")
    k.note("Each third is joined to its own main's back and to the other side's natural: the short way between the mains")
    k.note("goes in by a back causeway, and the way through the middle island comes to a natural and a front one.")
    return k.finish(HERE)


MAPS = [back_door, two_fronts, mesa, fords, canyon, causeways]

def overview(maps, path, scale=4):
    """All six in one picture, three to a row, each under its name."""
    from PIL import Image, ImageDraw, ImageFont
    font = ImageFont.load_default(size=15)
    cells = []
    for m in maps:
        im = m.picture(scale=scale, caption=False)
        cell = Image.new('RGB', (im.width, im.height + 24), (24, 24, 28))
        ImageDraw.Draw(cell).text((4, 3), f"{m.title}  ({m.w}x{m.h})", fill=(255, 255, 255), font=font)
        cell.paste(im, (0, 24))
        cells.append(cell)
    wide = max(c.width for c in cells) + 12
    tall = max(c.height for c in cells) + 12
    out = Image.new('RGB', (3 * wide + 12, ((len(cells) + 2) // 3) * tall + 12), (24, 24, 28))
    for i, c in enumerate(cells):
        out.paste(c, (12 + (i % 3) * wide, 12 + (i // 3) * tall))
    out.save(path)


if __name__ == '__main__':
    wanted = sys.argv[1:]
    made = []
    for make in MAPS:
        if wanted and make.__name__ not in [w.replace('-', '_') for w in wanted]:
            continue
        m = make()
        made.append(m)
        print(m.title)
        print('  ' + '\n  '.join(m.summary()))
    if not wanted:
        overview(made, os.path.join(HERE, 'overview.png'))
