#!/usr/bin/env python3
"""Runs the generation calls of PLAN.md, one test at a time.

    python run_tests.py P0            # or P1, P2, P2b, P3, P3g, P3c, P4, P5, PRO_P1, PRO_P2, PRO_P3
    python run_tests.py P3 --dry-run  # print the prompts and inputs, make no calls

Raw outputs go to raw/<test>/. A call whose output already exists is skipped, so a
rerun never pays twice. Tests after P1 need reference images made by check.py
(work/refs/*.png): the master, and each facing's direction sprite.
"""
from __future__ import annotations

import argparse
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from gen import BUDGET, billed_calls, generate

HERE = Path(__file__).resolve().parent
RAW = HERE / "raw"
REFS = HERE / "work" / "refs"
TPL = HERE / "work" / "templates"
NB21 = "gemini-nano-banana-2.1"
PRO = "gemini-3-pro-image"

S = ("Style: pixel art sprite for a late-1990s real-time strategy game. Hard-edged square pixels on one "
     "uniform grid, 1-pixel dark outline, flat shading lit from the upper left, at most 16 colours on the unit, "
     "no anti-aliasing, no gradients, no ground shadow, no text, no grid lines. One flat solid #FF00FF magenta "
     "background outside the unit.")
U = ("Unit: an original clockwork soldier: brass body, dark brown leather straps, a round glass dome for a head "
     "with a glowing yellow filament inside, carrying a long-barrelled lightning rifle in both hands. Team-colour "
     "parts (both shoulder plates and a sash across the chest) are saturated pure blue; no other blue anywhere.")
C = "Camera: fixed high three-quarter overhead view looking down at about 50 degrees, orthographic, identical in every image."

# Facing codes, in P2's cell order, with the plan's wording.
FACINGS = {
    "S": "toward the viewer (down)",
    "SE": "toward the lower right",
    "E": "to the right",
    "NE": "toward the upper right",
    "N": "away from the viewer (up)",
    "SW": "toward the lower left",
}

WALK_POSES = [
    "contact, right foot forward: right heel just touching the ground ahead, left foot behind on its toes",
    "down: weight sinks onto the bent right leg, body at its lowest, left foot lifting",
    "passing: standing on the straight right leg, left leg swinging forward past it",
    "up: pushing off the right foot, body at its highest, left leg reaching forward",
    "contact, left foot forward: left heel just touching the ground ahead, right foot behind on its toes",
    "down: weight sinks onto the bent left leg, body at its lowest, right foot lifting",
    "passing: standing on the straight left leg, right leg swinging forward past it",
    "up: pushing off the left foot, body at its highest, right leg reaching forward",
]

P2_PROMPT = (
    "Image 1 is the finished unit. Image 2 is the layout: a 3×2 grid with a red cross in each cell where the feet "
    "touch. Draw the unit from image 1 once per cell, standing at ease, feet on the cross, turned to face: top row "
    "toward the viewer (down), lower-right, right; bottom row upper-right, away from the viewer (up), lower-left. "
    "Same design, proportions, colours, size and pixel size as image 1 in every cell; the rifle stays in the same "
    f"hands. Do not draw grid lines or crosses. {C} {S}")

WALK_FRAMES = ("Frames: 1 contact, right foot forward; 2 down; 3 passing; 4 up; 5 contact, left foot forward; "
               "6 down; 7 passing; 8 up.")
WALK_SAME = ("Same design, proportions, colours, size, pixel size and facing as image 1 in every cell; planted foot "
             "on the cross; no sideways drift. Do not draw grid lines or crosses.")
P3_PROMPT = (
    "Image 1 is the unit. Image 2 is the layout: equal square cells in one row, a red cross in each where the "
    "planted foot touches. Draw the unit once per cell, walking in place, so the cells loop as a walk cycle. "
    f"{WALK_FRAMES} {WALK_SAME} {C} {S}")
P3G_PROMPT = (
    "Image 1 is the unit. Image 2 is the layout: a 4×2 grid of equal cells, read left to right, top to bottom, "
    "a red cross in each where the planted foot touches. Draw the unit once per cell, walking in place, so the "
    f"cells loop as a walk cycle. {WALK_FRAMES} {WALK_SAME} {C} {S}")
P4_PROMPT = (
    "Image 1 is the unit. Image 2 is the layout: equal square cells in one row, a red cross in each where the "
    "feet touch. Draw the unit once per cell, standing in place, as a 4-frame rifle attack. Frames: 1 raise rifle; "
    "2 aim; 3 fire, a yellow-white lightning flash at the muzzle; 4 recoil. Same design, proportions, colours, "
    "size, pixel size and facing as image 1 in every cell; feet on the cross; no sideways drift. Do not draw grid "
    f"lines or crosses. {C} {S}")
P5_PROMPT = (
    "Image 1 is the unit. Image 2 is the layout: a 3×2 grid with a red cross in each cell where the feet touch. "
    "Six frames, left to right, top to bottom, of the unit from image 1 being destroyed: hit, stagger, falling, "
    "on the ground, dome cracking, a pile of brass parts. Do not draw grid lines or crosses. "
    f"{C} {S}")


def p0_prompt(n: int) -> str:
    return f"{U} Standing at ease, facing toward the lower right, on a {n}×{n} pixel canvas. {C} {S}"


P1_PROMPT = (
    "Image 1 is the canvas; the red cross marks where the feet touch the ground. Draw the unit standing at ease, "
    "facing toward the lower right, feet on the cross, about 40 pixels tall on a 64×64 pixel canvas. Do not draw "
    f"the cross. {U} {C} {S}")


def p2b_prompt(facing: str) -> str:
    return (
        "Image 1 is the finished unit. Image 2 is the canvas; the red cross marks where the feet touch the ground. "
        f"Draw the unit from image 1 standing at ease, feet on the cross, turned to face {FACINGS[facing]}. Same "
        "design, proportions, colours, size and pixel size as image 1; the rifle stays in the same hands. Do not "
        f"draw the cross. {C} {S}")


def p3c_prompt(k: int) -> str:
    before = ("Image 2 is the unit's standing pose, just before the cycle starts." if k == 1
              else "Image 2 is the frame before.")
    return (
        f"Image 1 is the unit. {before} Image 3 is the canvas; the red cross marks where the planted foot touches. "
        f"Draw frame {k} of 8 of a walk-in-place cycle: {WALK_POSES[k - 1]}. Same unit, facing, size and pixel size "
        f"as image 1. Feet on the cross. Do not draw the cross. {C} {S}")


def t(name: str) -> Path:
    return TPL / f"{name}.png"


def ref(name: str) -> Path:
    return REFS / f"{name}.png"


# Each job: (output stem, prompt, inputs, aspect ratio, model)
def jobs(test: str) -> list[tuple]:
    if test == "P0":
        return [(f"P0_n{n}", p0_prompt(n), [], "1:1", NB21) for n in (64, 48, 32)]
    if test == "P1":
        return [(f"P1_{i}", P1_PROMPT, [t("t_1x1")], "1:1", NB21) for i in range(1, 5)]
    if test == "P2":
        return [(f"P2_{i}", P2_PROMPT, [ref("master_x6"), t("t_3x2")], "3:2", NB21) for i in range(1, 4)]
    if test == "P2b":
        return [(f"P2b_{f}_{i}", p2b_prompt(f), [ref("master_x6"), t("t_1x1")], "1:1", NB21)
                for f in FACINGS for i in (1, 2)]
    if test == "P3":
        return [(f"P3_{d}_{i}", P3_PROMPT, [ref(f"dir_{d}_x6"), t("t_8x1")], "8:1", NB21)
                for d in ("SE", "E") for i in (1, 2, 3)]
    if test == "P3g":
        return [(f"P3g_SE_{i}", P3G_PROMPT, [ref("dir_SE_x6"), t("t_4x2")], "16:9", NB21) for i in (1, 2, 3)]
    if test == "P4":
        return [(f"P4_SE_{i}", P4_PROMPT, [ref("dir_SE_x6"), t("t_4x1")], "4:1", NB21) for i in (1, 2, 3)]
    if test == "P5":
        return [(f"P5_{i}", P5_PROMPT, [ref("master_x6"), t("t_3x2")], "3:2", NB21) for i in (1, 2, 3)]
    if test == "PRO_P1":
        return [(f"PRO_P1_{i}", P1_PROMPT, [t("t_1x1")], "1:1", PRO) for i in range(1, 5)]
    if test == "PRO_P2":
        return [(f"PRO_P2_{i}", P2_PROMPT, [ref("pro_master_x6"), t("t_3x2")], "3:2", PRO) for i in (1, 2, 3)]
    if test == "PRO_P3":
        return [(f"PRO_P3_SE_{i}", P3_PROMPT, [ref("pro_master_x6"), t("t_8x1")], "8:1", PRO) for i in (1, 2, 3)]
    if test == "PRO_P3g":  # fallback if Pro rejects 8:1
        return [(f"PRO_P3g_SE_{i}", P3G_PROMPT, [ref("pro_master_x6"), t("t_4x2")], "16:9", PRO) for i in (1, 2, 3)]
    raise SystemExit(f"unknown test {test}")


def existing(stem: str, folder: Path) -> Path | None:
    for ext in (".png", ".jpg", ".webp"):
        if (folder / f"{stem}{ext}").exists():
            return folder / f"{stem}{ext}"
    return None


def run_job(test: str, job: tuple) -> str:
    stem, prompt, inputs, aspect, model = job
    folder = RAW / test
    if (p := existing(stem, folder)):
        return f"skip {p.name} (exists)"
    for i in inputs:
        if not Path(i).exists():
            return f"FAIL {stem}: missing input {i}"
    try:
        m = generate(prompt, folder / stem, model, aspect, "1K", inputs, tag=test)
        return f"ok   {Path(m['out']).name} {m['px']} {m['secs']}s"
    except RuntimeError as e:
        return f"FAIL {stem}: {e}"


def run_p3c(dry: bool) -> None:
    """Chained frames: each call gets the previous frame (made by check.py's ref step) as image 2."""
    import check  # local: builds a reference image from the previous raw frame
    folder = RAW / "P3c"
    prev = ref("dir_SE_x6")
    for k in range(1, 9):
        stem = f"P3c_SE_f{k}"
        inputs = [ref("dir_SE_x6"), prev, t("t_1x1")]
        if dry:
            print(stem, [p.name for p in inputs], "\n ", p3c_prompt(k))
            prev = ref(f"p3c_f{k}_x6")
            continue
        print(run_job("P3c", (stem, p3c_prompt(k), inputs, "1:1", NB21)), flush=True)
        out = existing(stem, folder)
        if out is None:
            raise SystemExit("chain broken; stopping")
        prev = check.make_ref_from_raw(out, f"p3c_f{k}_x6")


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("test")
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--workers", type=int, default=4)
    a = ap.parse_args()
    if a.test == "P3c":
        run_p3c(a.dry_run)
    else:
        js = jobs(a.test)
        if a.dry_run:
            for stem, prompt, inputs, aspect, model in js:
                print(f"{stem} [{model} {aspect}] inputs={[Path(p).name for p in inputs]}\n  {prompt}\n")
            return 0
        if billed_calls() + len(js) > BUDGET:
            print(f"would exceed the budget: {billed_calls()} made + {len(js)} > {BUDGET}")
            return 1
        with ThreadPoolExecutor(a.workers) as ex:
            for line in ex.map(lambda j: run_job(a.test, j), js):
                print(line, flush=True)
    print(f"calls so far: {billed_calls()}/{BUDGET}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
