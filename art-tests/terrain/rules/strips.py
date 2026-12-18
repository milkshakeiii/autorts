"""Straight runs of cliff face in the paintings, as read back: per column, where the face starts and how tall it is."""
import sys
from pathlib import Path as _P
sys.path.insert(0, str(_P(__file__).resolve().parent.parent))
import numpy as np
from pathlib import Path
from PIL import Image
from scipy.ndimage import label as components
import readback, tbn
S = 'C:/Users/User/AppData/Local/Temp/claude/s/783016601331/scratchpad/algo/'
F, H, E, L = ord('F'), ord('H'), ord('E'), ord('L')

def runs(stem, min_len=40):
    lab = readback.labels(stem)
    out = []
    comp, n = components(lab == F)
    for i in range(1, n + 1):
        m = comp == i
        cols = np.nonzero(m.any(0))[0]
        rec = []
        for x in cols:
            ys = np.nonzero(m[:, x])[0]
            top, bot = ys.min(), ys.max()
            ok = (len(ys) == bot - top + 1 and 28 <= bot - top + 1 <= 48 and top >= 4 and bot < lab.shape[0] - 3
                  and lab[top - 1, x] in (H, E) and lab[bot + 1, x] == L)
            rec.append((x, top, bot - top + 1, ok))
        cur = []
        for x, top, h, ok in rec + [(None, 0, 0, False)]:
            if ok and (not cur or (x == cur[-1][0] + 1 and abs(top - cur[-1][1]) <= 1)):
                cur.append((x, top, h))
            else:
                if len(cur) >= min_len:
                    out.append((stem, cur))
                cur = [(x, top, h)] if ok else []
    return out

if __name__ == '__main__':
    stems = [p.stem for p in sorted(Path('raw').glob('viewb_pre_*.jpg')) if p.stem not in tbn.LEAVE_OUT]
    allr = []
    for st in stems:
        allr += runs(st)
    allr.sort(key=lambda r: -len(r[1]))
    print(len(allr), 'runs;', sum(len(r[1]) for r in allr), 'columns')
    # show the 16 longest, each squeezed to its face plus a few rows above and below
    rows = []
    for st, cur in allr[:16]:
        img = readback.painting(st)
        cols = []
        for x, top, h in cur:
            ys = np.clip(np.arange(top - 8, top + 48), 0, img.shape[0] - 1)
            cols.append(img[ys, x])
        strip = np.stack(cols, 1)
        rows.append((st, cur, strip))
        print(st, len(cur), 'cols, heights', int(np.median([c[2] for c in cur])), min(c[2] for c in cur), max(c[2] for c in cur))
    W = max(r[2].shape[1] for r in rows)
    sheet = np.full((len(rows) * 60, W, 3), 255, np.uint8)
    for i, (_, _, st_) in enumerate(rows):
        sheet[i * 60:i * 60 + 56, :st_.shape[1]] = st_
    Image.fromarray(sheet).resize((W * 3, len(rows) * 180), Image.NEAREST).save(S + 'strips.png')
