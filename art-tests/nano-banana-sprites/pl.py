#!/usr/bin/env python3
"""Minimal PixelLab v2 REST client for this test. Reads PIXELLAB_API_KEY from the
environment and never prints or saves it.

Budget: the plan allows at most 300 generations, and no more than half of what the
account had at the start. The account's subscription has expired, so generations are paid
from its USD credits, at about $0.008 a generation (PixelLab's docs: 10 generations = $0.08).
So the cap is min(300 x $0.008, half the starting credits). The starting balance is saved
once in raw/pixellab_start.json; every paid call first checks the credits used so far
(start minus now) against it.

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
CAP_GENS = 300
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


def allowed() -> float:
    return min(CAP_GENS * USD_PER_GEN, _start() / 2)


def guard(estimate_gens: float) -> None:
    u, est = used(), estimate_gens * USD_PER_GEN
    if u + est > allowed():
        raise SystemExit(f"PixelLab budget: used ${u:.3f} + ~${est:.3f} > allowed ${allowed():.2f}; stopping")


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
        print(f"start ${_start():.3f}; used ${used():.3f} (~{used() / USD_PER_GEN:.0f} generations); allowed ${allowed():.2f}")
