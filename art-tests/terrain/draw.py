"""Nano Banana 3 paints terrain over a layout key (layout.py), for picking a look.

    python draw.py JOB [JOB ...]      # see JOBS; writes raw/<job>.png

Calls go through ../nano-banana-sprites/gen.py, so they share its call log.
"""
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "nano-banana-sprites"))
from gen import generate  # noqa: E402

NB3 = "gemini-nano-banana-3"

KEY = ("Image 1 is a layout key for one screen of a 2D real-time strategy game map, seen from above "
       "at a slight angle with south at the bottom, as in late-1990s real-time strategy games. "
       "In the key, mid grey is low ground, light grey is a raised plateau, black is the plateau's "
       "rock cliff face, the striped patch is a ramp from the low ground up onto the plateau, and blue is water. "
       "The key's colours and its square steps are only a key: none of them should show. ")
KEEP = ("Keep the plateau, cliffs, ramp and water where the key puts them, at the same size, "
        "but give their edges a natural, irregular, hand-drawn shape instead of squares. ")
NOT = ("Only terrain: no units, vehicles, buildings, characters, text, labels, interface or frame. "
       "Light from the top left. ")

MOON = ("Paint it as a science-fiction moon: pale grey-blue regolith dust with fine small craters and tracks, "
        "a darker basalt plateau, sharp layered grey rock cliffs with deep shadow, the water a frozen pool of dark "
        "blue-black methane ice with a frosty rim. Decorations scattered sparingly: small impact craters, boulders "
        "and pebbles, a few half-buried violet crystal shards, rusted wreckage of old sci-fi machinery, a toppled "
        "antenna, pipes and metal plates half sunk in the dust. ")
PREHISTORIC = ("Paint it as prehistoric Earth: rich brown earth and patches of short green grass on the low ground, "
               "a mossy plateau of reddish volcanic rock, steep layered red-brown rock cliffs with ferns at their foot, "
               "the water a clear shallow river with muddy banks and reeds. Decorations scattered sparingly: ferns, "
               "cycads and horsetails, fallen logs, boulders, a huge half-buried dinosaur rib cage, a skull, "
               "a small steaming vent, puddles. ")

STYLES = {
    "pix": ("Pixel art, as a 1990s strategy game's tileset: crisp single pixels, a limited palette, careful hand-placed "
            "dithering and texture, beautiful and atmospheric, no blur. "),
    "pre": ("In the look of late-1990s pre-rendered strategy game terrain: richly detailed, slightly gritty, "
            "a 256-colour palette, beautiful and atmospheric, at native low resolution. "),
}

LAYOUTS = {"canyon": HERE / "layouts" / "canyon_14_12.png", "fords": HERE / "layouts" / "fords_44_28.png"}
THEMES = {"moon": MOON, "pre": PREHISTORIC}


def job(name):
    """<theme>_<layout>_<style>_<n>, as moon_canyon_pix_1."""
    theme, layout, style, _ = name.split("_")
    prompt = KEY + THEMES[theme] + STYLES[style] + KEEP + NOT
    return prompt, [LAYOUTS[layout]]


def run(name, size="4K"):
    prompt, inputs = job(name)
    out = HERE / "raw" / name
    m = generate(prompt, out, NB3, "16:9", size, inputs, tag=f"terrain {name}")
    print(name, m.get("out", m), flush=True)


if __name__ == "__main__":
    names = sys.argv[1:]
    with ThreadPoolExecutor(8) as ex:
        list(ex.map(run, names))
