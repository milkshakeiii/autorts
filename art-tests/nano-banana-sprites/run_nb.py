#!/usr/bin/env python3
"""Nano Banana calls for the revised plan. After the soldier test only the standing
masters are made: P0 (calibration, Dinosaur), P1 (3 per unit) and Pro's P1 (Megabeast x2).

    python run_nb.py P0|P1|PRO_P1|P2 [--dry-run]

P2 is the Megabeast facing east, with six clear legs and no tail, to turn and rig from.

Raw outputs go to raw/<test>/. A call whose output already exists is skipped.
"""
from __future__ import annotations

import argparse
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from gen import BUDGET, billed_calls, generate

HERE = Path(__file__).resolve().parent
RAW = HERE / "raw"
TPL = HERE / "work" / "templates"
NB21, PRO = "gemini-nano-banana-2.1", "gemini-3-pro-image"

UNITS = {
    "megabeast": ("Unit: a huge six-legged armoured beast, low and wide like a rhinoceros crossed with a beetle, with "
                  "thick overlapping bone-white plates on its back, a crest of glowing violet crystal spines and two great "
                  "curved tusks. Team-colour part: a stripe along its back plates, saturated pure blue; no other blue anywhere."),
    "dinosaur": ("Unit: an armoured tyrant dinosaur: a huge two-legged predator with its heavy tail held level, olive-green "
                 "scaly hide, riveted brass armour plates on its skull and back, and a small lightning cannon mounted on its "
                 "shoulders. Team-colour part: banner cloths hanging from the armour, saturated pure blue; no other blue anywhere."),
    "airship": ("Unit: a gunship airship: a cigar-shaped ribbed canvas balloon, with a wooden gondola slung beneath it, two "
                "spinning propellers at the back and a cannon at the front. Team-colour part: a broad stripe around the "
                "balloon, saturated pure blue; no other blue anywhere."),
}
S = ("Style: pixel art sprite for a late-1990s real-time strategy game. Hard-edged square pixels on one uniform grid, "
     "1-pixel dark outline, flat shading lit from the upper left, at most 24 colours on the unit, no anti-aliasing, no "
     "gradients, no ground shadow, no text, no grid lines. One flat solid #FF00FF magenta background outside the unit.")
C = "Camera: fixed high three-quarter overhead view looking down at about 50 degrees, orthographic, identical in every image."


def p0_prompt(n: int) -> str:
    return f"{UNITS['dinosaur']} Standing, facing toward the lower right, on a {n}×{n} pixel canvas. {C} {S}"


def p1_prompt(unit: str) -> str:
    pose = "hovering" if unit == "airship" else "standing"
    return ("Image 1 is the canvas; the red cross marks where the unit touches the ground. Draw the unit "
            f"{pose}, facing toward the lower right, about 80 pixels across on a 96×96 pixel canvas, on the cross. "
            f"Do not draw the cross. {UNITS[unit]} {C} {S}")


# P2: the Megabeast again, facing east, as one clear picture to turn and rig from. Henry
# rejected the first turns ("I can't even tell how many legs it has"), and its tail-like
# bone ("let's just get rid of the bony tail appentage"). So this text pins the body down:
# six legs placed as a rig needs them, each with a knee, and no tail.
MEGABEAST_SIDE = (
    "Unit: a huge armoured beast, low and wide like a rhinoceros crossed with a beetle, with thick overlapping "
    "bone-white plates on its back, a crest of glowing violet crystal spines and two great curved tusks. It has exactly "
    "six legs, three on each side: a front pair under its shoulders, a middle pair under the middle of its body and a "
    "hind pair under its rump, evenly spaced. The legs are thick and straight, each with a clear knee and a broad "
    "flat foot, and stand straight down under the body. It has no tail: its body ends at the back in rounded plates, "
    "and nothing sticks out behind it. Team-colour part: a stripe along its back plates, saturated pure blue; no other "
    "blue anywhere.")


def p2_prompt() -> str:
    return ("Image 1 is the canvas; the red cross marks where the unit touches the ground. Draw the unit standing still, "
            "facing straight to the right, so its whole near side is seen and its head points right. All three legs on "
            "the near side are drawn in full and apart from each other; the three far-side legs show just behind them, "
            "so six feet touch the ground. About 80 pixels across on a 96×96 pixel canvas, on the cross. Do not draw the "
            f"cross. {MEGABEAST_SIDE} {C} {S}")


def jobs(test: str) -> list[tuple]:
    if test == "P2":
        return ([(f"P2_megabeast_e_{i}", p2_prompt(), [TPL / "t_1x1.png"], "1:1", NB21) for i in (1, 2, 3, 4)]
                + [(f"P2_megabeast_e_pro_{i}", p2_prompt(), [TPL / "t_1x1.png"], "1:1", PRO) for i in (1, 2)])
    if test == "P0":
        return [(f"P0_dinosaur_n{n}", p0_prompt(n), [], "1:1", NB21) for n in (128, 96, 64)]
    if test == "P1":
        return [(f"P1_{u}_{i}", p1_prompt(u), [TPL / "t_1x1.png"], "1:1", NB21) for u in UNITS for i in (1, 2, 3)]
    if test == "PRO_P1":
        return [(f"PRO_P1_megabeast_{i}", p1_prompt("megabeast"), [TPL / "t_1x1.png"], "1:1", PRO) for i in (1, 2)]
    raise SystemExit(f"unknown test {test}")


def existing(stem: str, folder: Path) -> Path | None:
    return next((folder / f"{stem}{e}" for e in (".png", ".jpg", ".webp") if (folder / f"{stem}{e}").exists()), None)


def run_job(test: str, job: tuple) -> str:
    stem, prompt, inputs, aspect, model = job
    folder = RAW / test
    if (p := existing(stem, folder)):
        return f"skip {p.name} (exists)"
    try:
        m = generate(prompt, folder / stem, model, aspect, "1K", inputs, tag=test)
        return f"ok   {Path(m['out']).name} {m['px']} {m['secs']}s"
    except RuntimeError as e:
        return f"FAIL {stem}: {e}"


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("test")
    ap.add_argument("--dry-run", action="store_true")
    a = ap.parse_args()
    js = jobs(a.test)
    if a.dry_run:
        for stem, prompt, inputs, aspect, model in js:
            print(f"{stem} [{model} {aspect}] inputs={[Path(p).name for p in inputs]}\n  {prompt}\n")
        return 0
    if billed_calls() + len(js) > BUDGET:
        print(f"would exceed the budget: {billed_calls()} made + {len(js)} > {BUDGET}")
        return 1
    with ThreadPoolExecutor(5) as ex:
        for line in ex.map(lambda j: run_job(a.test, j), js):
            print(line, flush=True)
    print(f"calls so far: {billed_calls()}/{BUDGET}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
