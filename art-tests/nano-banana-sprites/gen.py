#!/usr/bin/env python3
"""Stand-in for `gemini-api image`, which isn't installed on this computer.

Same shape as the stand-in in naibihpma-arcade (creature-fitter/web/nb/gemini-api),
plus what this test needs: reference images (-i, repeatable, sent before the prompt
in the order given, so the prompt's "image 1", "image 2" match), --image-size, a
call log and a hard budget cap.

    python gen.py image PROMPT -i ref1.png -i ref2.png -m MODEL \
        --aspect-ratio 3:2 --image-size 1K --out raw/x.png

Reads the key from GEMINI_API_KEY; never stores or prints it. Every successful
(billed) call is appended to raw/calls.jsonl; past BUDGET calls it refuses, a guard against a
runaway loop, not a budget.
"""
from __future__ import annotations

import argparse
import base64
import json
import mimetypes
import os
import sys
import threading
import time
import urllib.error
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
LOG = HERE / "raw" / "calls.jsonl"
# Only a guard against a runaway loop, as pl.py's CAP_GENS is. Henry (2026-12-07): "the guard is
# something you made up, just don't go crazy with API calls and we're fine." Raise it when needed:
# by 100 for the robots set, at 368 used.
BUDGET = 500
_lock = threading.Lock()


def billed_calls() -> int:
    if not LOG.exists():
        return 0
    return sum(1 for line in LOG.read_text().splitlines() if line.strip() and json.loads(line).get("ok"))


def _log(entry: dict) -> None:
    LOG.parent.mkdir(parents=True, exist_ok=True)
    with _lock, LOG.open("a") as f:
        f.write(json.dumps(entry) + "\n")


def generate(prompt: str, out: Path, model: str = "gemini-nano-banana-2.1", aspect_ratio: str = "1:1",
             image_size: str | None = "1K", inputs: list[Path] = (), tag: str = "") -> dict:
    """One generation call. Writes the image to `out` (extension fixed to the returned
    MIME type) and returns metadata. Raises RuntimeError on failure."""
    key = os.environ.get("GEMINI_API_KEY")
    if not key:
        raise RuntimeError("GEMINI_API_KEY not set")
    with _lock:
        if billed_calls() >= BUDGET:
            raise RuntimeError(f"budget of {BUDGET} calls reached")

    parts = []
    for p in inputs:
        mime = mimetypes.guess_type(str(p))[0] or "image/png"
        parts.append({"inlineData": {"mimeType": mime, "data": base64.b64encode(Path(p).read_bytes()).decode()}})
    parts.append({"text": prompt})
    image_config = {"aspectRatio": aspect_ratio}
    if image_size:
        image_config["imageSize"] = image_size
    body = {
        "contents": [{"role": "user", "parts": parts}],
        "generationConfig": {"responseModalities": ["IMAGE"], "imageConfig": image_config},
    }
    url = f"https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"
    t0 = time.time()
    d = None
    last_err = ""
    for attempt in range(5):
        req = urllib.request.Request(url, data=json.dumps(body).encode(), method="POST",
                                     headers={"Content-Type": "application/json", "x-goog-api-key": key})
        try:
            with urllib.request.urlopen(req, timeout=300) as r:
                d = json.load(r)
            break
        except urllib.error.HTTPError as e:
            last_err = f"HTTP {e.code}: {e.read().decode(errors='replace')[:600]}"
            if e.code in (429, 500, 502, 503, 504) and attempt < 4:
                time.sleep(10 * (attempt + 1))
                continue
            break
        except (urllib.error.URLError, TimeoutError) as e:
            last_err = f"network: {e}"
            if attempt < 4:
                time.sleep(10 * (attempt + 1))
                continue
            break
    entry = {"t": time.strftime("%Y-%m-%dT%H:%M:%S"), "tag": tag, "model": model, "aspect": aspect_ratio,
             "size": image_size, "inputs": [str(Path(p).name) for p in inputs], "out": str(out),
             "secs": round(time.time() - t0, 1)}
    if d is None:
        entry.update(ok=False, error=last_err)
        _log(entry)
        raise RuntimeError(last_err)

    entry["usage"] = d.get("usageMetadata", {})
    texts, image = [], None
    for c in d.get("candidates", []):
        entry["finish"] = c.get("finishReason")
        for part in c.get("content", {}).get("parts", []):
            if part.get("thought"):
                continue  # Pro can return draft "thought" images; keep only the final one
            inl = part.get("inlineData") or part.get("inline_data")
            if inl and inl.get("data"):
                image = inl
            elif part.get("text"):
                texts.append(part["text"])
    entry["ok"] = True  # a 200 response is a billed call, with or without an image
    if image is None:
        entry.update(image=False, error="no image: " + json.dumps(d)[:600])
        _log(entry)
        raise RuntimeError(entry["error"])
    ext = {"image/png": ".png", "image/jpeg": ".jpg", "image/webp": ".webp"}.get(image.get("mimeType"), ".png")
    out = Path(out).with_suffix(ext)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_bytes(base64.b64decode(image["data"]))
    from PIL import Image  # only needed for the size in the log
    with Image.open(out) as im:
        entry["px"] = f"{im.width}x{im.height}"
    entry.update(out=str(out), image=True, text=" ".join(texts)[:300])
    _log(entry)
    meta = dict(entry, prompt=prompt)
    out.with_suffix(".json").write_text(json.dumps(meta, indent=2))
    return meta


def main() -> int:
    p = argparse.ArgumentParser(prog="gen.py")
    p.add_argument("cmd", choices=["image"])
    p.add_argument("prompt")
    p.add_argument("-m", "--model", default="gemini-nano-banana-2.1")
    p.add_argument("-i", "--input", action="append", default=[], help="reference image (repeatable, in order)")
    p.add_argument("--aspect-ratio", default="1:1")
    p.add_argument("--image-size", default="1K", help="1K, 2K, 4K, or '' to omit")
    p.add_argument("--out", required=True)
    a = p.parse_args()
    try:
        meta = generate(a.prompt, Path(a.out), a.model, a.aspect_ratio, a.image_size or None, [Path(x) for x in a.input])
    except RuntimeError as e:
        print(e, file=sys.stderr)
        return 1
    print(f"{meta['out']} {meta['px']} ({meta['secs']}s, {billed_calls()}/{BUDGET} calls)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
