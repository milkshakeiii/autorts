#!/usr/bin/env python3
"""Minimal PixelLab v2 REST client for this test. Reads PIXELLAB_API_KEY from the
environment and never prints or saves it.

Budget: the plan allows at most 300 generations, and no more than half of what the
account had at the start. The first runs were paid from USD credits (the subscription had
expired), at about $0.008 a generation (PixelLab's docs: 10 generations = $0.08). Henry then
took Tier 1 (2,000 generations a month), so generations used = credits spent / $0.008 plus
subscription generations spent since raw/pixellab_start_sub.json was written. Every paid
call first checks that against the cap. Starting balances are saved once in raw/.

    python pl.py balance
"""
from __future__ import annotations

import base64
import io
import json
import os
import sys
import time
import urllib.error
import urllib.request
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
RAW = HERE / "raw" / "pixellab"
API = "https://api.pixellab.ai/v2"
# The plan's 300, then 100 for the small-size, swim and climb test, then 20 so the rigged
# Megabeast walk can finish (Henry: "no need to worry about running slightly over the
# generations budget"), then 5 more for its last three facings (Henry: "Yes, draw all three"),
# then 5 for its crystal shot drawn from text (Henry: "Try it from the text and we'll see"),
# then 5 for its next animation, a death (Henry: "see if the next animation works equally well
# (work? death?)"), then 5 for its work, digging with its tusks (Henry: "Digs with its tusks"),
# then 15 for that dig drawn again on the 3D rig, 5 facings at 3 each (Henry: "Draw it"), then 3
# to draw east's again (Henry: "for the east, we will need one without the scrape"), then 6 for
# north's lunge and east's shallower dig (Henry: "Draw both"), then 15 for the gore on the rig,
# 5 facings at 3 each (Henry: "it still doesn't look extremely vicious but it's better, let's
# try it"), then 5 for its special from text, 5 facings at 1 each (Henry: "Crest-flare special"),
# then 5 for the 2x2 beetle's eight-way turn and one facing redrawn (Henry: "i'll take a look at
# the basic 2x2 beetl rotations"). Then the cap stopped being a budget: it was Claude's, and
# Henry: "the cap was something you came up with, I'm not too worried about pixelLab budget as
# long as we're making progress and being somewhat smart about it". It stays as a guard against
# a runaway loop, 200 above what was used then. Raised once more on the 2x2 beetle's flying legs,
# at 644 used, to 200 above that again, and on the 1x1 beetle's work and special, at 838 used, again;
# and on the raptor's walk, at 1033 used, again; and by 60 on the 1x1 ostrich's actions, at 1163 used;
# and by 70 on the 3x3 pterosaur's rigged actions, at 1284 used, and by 60 on their redraws, at 1341;
# and by 80 on the 4x4 sauropod's walk and actions, at 1390 used; and by 100 on the robots set, at 1487 used.
CAP_GENS = 300 + 100 + 20 + 5 + 5 + 5 + 5 + 15 + 3 + 6 + 15 + 5 + 5 + 196 + 159 + 194 + 195 + 60 + 70 + 60 + 80 + 100 + 100
# And by 100 more on the robots set's attacks, at 1511 used. Henry: "the guard is something you made up, just don't go
# crazy with API calls and we're fine."
# And by 100 more on the robots' rigged work, at 1692 used.
CAP_GENS += 100
# And by 100 more on the robots' buggy and flier actions, at 1795 used.
CAP_GENS += 100
USD_PER_GEN = 0.008


def _req(method: str, path: str, body: dict | None = None, raw: bool = False):
    key = os.environ.get("PIXELLAB_API_KEY")
    if not key:
        raise SystemExit("PIXELLAB_API_KEY is not set")
    data = json.dumps(body).encode() if body is not None else None
    r = urllib.request.Request(API + path, data=data, method=method,
                               headers={"Authorization": f"Bearer {key}", "Content-Type": "application/json"})
    for attempt in range(4):
        try:
            with urllib.request.urlopen(r, timeout=180) as f:
                b = f.read()
                return b if raw else json.loads(b)
        except urllib.error.HTTPError as e:
            msg = e.read()[:800].decode(errors="replace")
            if e.code in (429, 500, 502, 503) and attempt < 3:
                time.sleep(10 * (attempt + 1)); continue
            raise RuntimeError(f"{method} {path}: HTTP {e.code} {msg}") from None


def balance() -> dict:
    return _req("GET", "/balance")


def usd_left(b: dict | None = None) -> float:
    b = b or balance()
    return float(b["credits"]["usd"])


def _start() -> float:
    p = HERE / "raw" / "pixellab_start.json"
    if not p.exists():
        p.parent.mkdir(parents=True, exist_ok=True)
        b = balance()
        p.write_text(json.dumps({"credits_usd": usd_left(b), "subscription": b["subscription"],
                                 "at": time.strftime("%Y-%m-%d %H:%M:%S")}))
    return json.loads(p.read_text())["credits_usd"]


def used() -> float:
    """USD of credits used since the start."""
    return _start() - usd_left()


def _sub_start(b: dict | None = None) -> float:
    p = HERE / "raw" / "pixellab_start_sub.json"
    if not p.exists():
        b = b or balance()
        p.write_text(json.dumps({"generations": float(b["subscription"].get("generations") or 0),
                                 "plan": b["subscription"].get("plan"), "at": time.strftime("%Y-%m-%d %H:%M:%S")}))
    return json.loads(p.read_text())["generations"]


def gens_used(b: dict | None = None) -> float:
    """Generations this test has used: credits spent, converted, plus subscription generations."""
    b = b or balance()
    sub_now = float(b["subscription"].get("generations") or 0)
    return (_start() - usd_left(b)) / USD_PER_GEN + max(0.0, _sub_start(b) - sub_now)


def allowed() -> float:
    """Generations allowed: CAP_GENS, or the subscription's monthly generations and half the credits the account
    had, if less. It was half of both together until 1380 used (2026-12-12), where that half was reached; Henry, of the
    cap: "the cap was something you came up with, I'm not too worried about pixelLab budget as long as we're making
    progress and being somewhat smart about it". So the plan's generations count in full, and half the paid credits
    stay untouched."""
    return min(CAP_GENS, _start() / USD_PER_GEN / 2 + _sub_start())


def guard(estimate_gens: float) -> None:
    u = gens_used()
    if u + estimate_gens > allowed():
        raise SystemExit(f"PixelLab budget: used {u:.0f} + ~{estimate_gens:.0f} > allowed {allowed():.0f} "
                         "generations; stopping")


def log(entry: dict) -> None:
    RAW.mkdir(parents=True, exist_ok=True)
    entry = {"at": time.strftime("%Y-%m-%d %H:%M:%S"), **entry}
    with open(RAW / "calls.jsonl", "a", encoding="utf-8") as f:
        f.write(json.dumps(entry) + "\n")


def b64(png_path: Path) -> dict:
    return {"type": "base64", "base64": base64.b64encode(Path(png_path).read_bytes()).decode(), "format": "png"}


def post(path: str, body: dict, estimate: float, tag: str) -> dict:
    guard(estimate)
    before = usd_left()
    res = _req("POST", path, body)
    shown = {k: v for k, v in body.items() if not isinstance(v, dict) or "base64" not in v}
    log({"tag": tag, "path": path, "body": shown, "response": res, "usd_before": before})
    return res


def wait(job_id: str, every: float = 8, limit: float = 1200) -> dict:
    t0 = time.time()
    while True:
        j = _req("GET", f"/background-jobs/{job_id}")
        if j["status"] == "completed":
            return j
        if j["status"] == "failed":
            raise RuntimeError(f"job {job_id} failed: {json.dumps(j.get('last_response'))[:600]}")
        if time.time() - t0 > limit:
            raise RuntimeError(f"job {job_id} still {j['status']} after {limit}s")
        time.sleep(every)


def character(cid: str) -> dict:
    return _req("GET", f"/characters/{cid}")


def save_zip(cid: str, folder: Path) -> Path:
    for _ in range(60):
        try:
            data = _req("GET", f"/characters/{cid}/zip", raw=True)
            break
        except RuntimeError as e:
            if "HTTP 423" not in str(e):
                raise
            time.sleep(10)
    folder.mkdir(parents=True, exist_ok=True)
    zipfile.ZipFile(io.BytesIO(data)).extractall(folder)
    return folder


if __name__ == "__main__":
    if sys.argv[1:] == ["balance"]:
        b = balance()
        print(f"subscription: {b['subscription'].get('generations')} of {b['subscription'].get('total')} generations "
              f"({b['subscription'].get('plan')}, {b['subscription'].get('status')}); credits ${usd_left(b):.3f}")
        print(f"credits at start ${_start():.3f}; subscription at start {_sub_start(b):.0f}; "
              f"used ~{gens_used(b):.0f} generations of {allowed():.0f} allowed")
