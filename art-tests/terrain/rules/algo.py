"""A test of building the cliffs by rule (Henry, 2026-12-16): plain ground from the paintings, then every
plateau edge laid the same way everywhere. Faces from a strip cut out of the paintings' straight faces, mapped
along each face; rim stones and the outline drawn along every edge; shadows cast from a sun angle.

    python algo.py MAP TX0,TY0,TX1,TY1 [AZIMUTH ELEVATION]
"""
import sys
sys.path.insert(0, '.')
S = 'C:/Users/User/AppData/Local/Temp/claude/s/783016601331/scratchpad/algo/'
sys.path.insert(0, S)
import math
from pathlib import Path
import numpy as np
from PIL import Image
from scipy.ndimage import label as components, gaussian_filter, binary_dilation, distance_transform_edt
import contourpy
from matplotlib.path import Path as MPath
import view, readback, tbn
from strips import runs

FH = view.FACE_H
L_, H_, F_, E_, R_, W_ = (ord(c) for c in 'LHFERW')
CROSS = np.array([[0, 1, 0], [1, 1, 1], [0, 1, 0]], bool)


def face_strip(seed=0, ov=10):
    """One long strip of cliff face, FH rows from the face's top, chained from the paintings' straight
    faces with a cut where each meets the next, and back round to the first."""
    stems = [p.stem for p in sorted(Path('raw').glob('viewb_pre_*.jpg')) if p.stem not in tbn.LEAVE_OUT]
    pieces, seen = [], set()
    for st in stems:
        for st_, cur in runs(st):
            key = (st_, cur[0][0])
            if key in seen:
                continue
            seen.add(key)
            img = readback.painting(st_).astype(np.float32)
            cols = [img[top + np.minimum((np.arange(FH) * h / FH).astype(int), h - 1), x] for x, top, h in cur]
            pieces.append(np.stack(cols, 1))
    mean = np.concatenate([p.reshape(-1, 3) for p in pieces]).mean(0)
    pieces = [p + 0.6 * (mean - p.reshape(-1, 3).mean(0)) for p in pieces]
    rng = np.random.default_rng(seed)
    pieces = [pieces[i] for i in rng.permutation(len(pieces))]

    def join(a, b):
        err = ((a[:, -ov:] - b[:, :ov]) ** 2).sum(-1)
        cost = err.copy()
        back = np.zeros(err.shape, int)
        for y in range(1, FH):
            for c in range(ov):
                lo, hi = max(c - 1, 0), min(c + 2, ov)
                j = lo + int(np.argmin(cost[y - 1, lo:hi]))
                back[y, c] = j
                cost[y, c] += cost[y - 1, j]
        cut = np.zeros(FH, int)
        cut[-1] = int(np.argmin(cost[-1]))
        for y in range(FH - 1, 0, -1):
            cut[y - 1] = back[y, cut[y]]
        mid = np.where((np.arange(ov)[None, :] < cut[:, None])[..., None], a[:, -ov:], b[:, :ov])
        return np.concatenate([a[:, :-ov], mid, b[:, ov:]], 1)

    strip = pieces[0]
    for p in pieces[1:]:
        strip = join(strip, p)
    strip = join(strip, strip[:, :ov + 1])[:, ov + 1:]  # round to the start: the wrap is a cut too
    return strip


def shift(m, dx, dy):
    out = np.zeros_like(m)
    h, w = m.shape
    ys, yd = (slice(0, h - dy), slice(dy, h)) if dy >= 0 else (slice(-dy, h), slice(0, h + dy))
    xs, xd = (slice(0, w - dx), slice(dx, w)) if dx >= 0 else (slice(-dx, w), slice(0, w + dx))
    out[yd, xd] = m[ys, xs]
    return out


def compose(m, region, azimuth=35.0, elevation=50.0, seed=1):
    tx0, ty0, tx1, ty1 = region
    T = tbn.T
    lab = view.view_labels(m)[ty0 * T:ty1 * T, tx0 * T:tx1 * T].copy()
    ramp = lab == R_
    raised = (lab == H_) | (lab == E_) | (lab == F_)
    # a wobble of a pixel or two along every edge, the same wherever the map is built from
    nrng = np.random.default_rng(12345)
    full = view.view_labels(m).shape
    noise = gaussian_filter(nrng.standard_normal(full).astype(np.float32), 5)[ty0 * T:ty1 * T, tx0 * T:tx1 * T]
    noise /= noise.std() + 1e-6
    # (a ramp counts as raised here, so the wobble leaves alone where a ramp meets its plateau)
    g = gaussian_filter((raised | ramp).astype(np.float32), 2)
    band = np.exp(-((g - 0.5) / 0.3) ** 2)   # only near an edge: none inside a plateau or out on the plain
    from scipy.ndimage import binary_fill_holes, binary_opening
    up = binary_opening(binary_fill_holes(g + 0.22 * noise * band > 0.5), CROSS) | ramp
    raised = up & ~ramp
    low = ~up
    hh = raised.shape[0]
    run = np.zeros(raised.shape, np.int32)
    below_low = np.zeros(raised.shape, bool)
    for y in range(hh - 1, -1, -1):
        if y == hh - 1:
            run[y] = raised[y]
        else:
            run[y] = np.where(raised[y], run[y + 1] + 1, 0)
            below_low[y] = np.where(raised[y], np.where(raised[y + 1], below_low[y + 1], low[y + 1]), False)
    face = raised & below_low & (run <= FH)
    top = raised & ~face
    lab = np.where(ramp, R_, np.where(face, F_, np.where(top, H_, L_))).astype(np.uint8)
    lowimg = np.array(Image.open(S + f'ground_{m}_L.png').convert('RGB')).astype(np.float32)
    topimg = np.array(Image.open(S + f'ground_{m}_H.png').convert('RGB')).astype(np.float32)
    raw = np.array(Image.open(f'bakes/pre_{m}_raw.png').convert('RGB')).astype(np.float32)[ty0 * T:ty1 * T, tx0 * T:tx1 * T]
    h, w = lab.shape
    img = np.where(top[..., None], topimg, lowimg)
    # ramps: steps from the top's ground down to the low ground's, a step every 6 px of the way
    if ramp.any():
        dtop = distance_transform_edt(~top)
        dlow = distance_transform_edt(~low)
        frac = np.clip(dtop / (dtop + dlow + 1e-6), 0, 1)
        sm = (frac * frac * (3 - 2 * frac))[..., None]
        rimg = topimg * (1 - sm) + lowimg * sm
        rlum = rimg @ np.array([0.3, 0.59, 0.11], np.float32)
        rimg = rimg + 0.5 * (gaussian_filter(rlum, 2) - rlum)[..., None]  # a smoother, trodden surface
        # steps straight across each ramp, square to the way it runs down
        rc, rn = components(ramp)
        yy_, xx_ = np.mgrid[0:h, 0:w]
        gy_, gx_ = np.gradient(gaussian_filter(frac, 4))
        stepc = np.zeros((h, w), np.float32)
        for i in range(1, rn + 1):
            mm = rc == i
            d = np.array([gx_[mm].mean(), gy_[mm].mean()]); d /= np.linalg.norm(d) + 1e-9
            ang = math.atan2(d[1], d[0])
            ang = round(ang / (math.pi / 4)) * (math.pi / 4)   # square to the map's eight ways
            d = np.array([math.cos(ang), math.sin(ang)])
            c = xx_ * d[0] + yy_ * d[1]
            stepc[mm] = c[mm] - c[mm].min()
        ph = stepc % 7   # along each 7 px step down: the tread, lit at its edge, then the riser
        riser = ramp & (ph >= 5)
        tread = ramp & (ph < 1.2)
        rimg[riser] *= 0.74
        rimg[tread] *= 1.10
        img[ramp] = rimg[ramp]
        rampfrac = frac
    # the sun: light travelling (dx, dy) across the screen, a height of FH casting a shadow so long
    dl = np.array([math.cos(math.radians(azimuth)), math.sin(math.radians(azimuth))])
    reach = FH / math.tan(math.radians(elevation))

    # cliff faces: the strip mapped along each face, its columns upright
    strip = face_strip()
    sl = strip.shape[1]
    rng = np.random.default_rng(seed)
    comp, n = components(face)
    for i in range(1, n + 1):
        ys, xs = np.nonzero(comp == i)
        cols = np.unique(xs)
        top_of = {}
        bot_of = {}
        for x in cols:
            yy = ys[xs == x]
            top_of[x], bot_of[x] = yy.min(), yy.max()
        yb = np.array([bot_of[x] for x in cols], np.float32)
        u = np.zeros(len(cols))
        for j in range(1, len(cols)):
            dy = yb[j] - yb[j - 1] if cols[j] == cols[j - 1] + 1 else 0
            u[j] = u[j - 1] + min(math.hypot(1, dy), 2.0)
        u += rng.integers(sl)
        slope = np.gradient(gaussian_filter(yb, 3)) if len(cols) > 2 else np.zeros(len(cols))
        for j, x in enumerate(cols):
            nrm = np.array([-slope[j], 1.0]); nrm /= np.linalg.norm(nrm)
            lit = max(0.0, -float(nrm @ dl))
            f = 0.86 + 0.32 * lit
            yy = ys[xs == x]
            v = np.minimum(yy - top_of[x], FH - 1)
            img[yy, x] = strip[v, int(u[j]) % sl] * f

    # shadows: the plateau tops' footprints swept away from the sun, on whatever lies lower
    base = shift(top, 0, FH)
    sweep = np.zeros_like(top)
    rh = (1 - rampfrac) if ramp.any() else np.zeros(top.shape)   # a ramp's height, its plateau's at its top
    for t in range(0, int(reach) + 1):
        sweep |= shift(base | (ramp & (rh * reach >= t)), int(round(t * dl[0])), int(round(t * dl[1])))
    shadow = sweep & ~top & ~face & ~ramp
    img[shadow] *= np.array([0.64, 0.66, 0.78], np.float32)

    # rim stones along every edge of every top, but where a ramp comes up
    rock = np.median(topimg[top].reshape(-1, 3), 0)
    lum = topimg @ np.array([0.3, 0.59, 0.11], np.float32)
    detail = (lum - gaussian_filter(lum, 3)) / 255.0
    stone = np.zeros((h, w), np.int32)
    gen = contourpy.contour_generator(z=gaussian_filter(top.astype(np.float32), 0.8))
    sid = 0
    for line in gen.lines(0.5):
        seg = np.diff(line, axis=0)
        d = np.concatenate([[0], np.cumsum(np.hypot(seg[:, 0], seg[:, 1]))])
        if d[-1] < 6:
            continue
        s = np.arange(0, d[-1], 1.0)
        px, py = np.interp(s, d, line[:, 0]), np.interp(s, d, line[:, 1])
        tx_, ty_ = np.gradient(px), np.gradient(py)
        nn = np.hypot(tx_, ty_) + 1e-6
        nx, ny = -ty_ / nn, tx_ / nn
        probe = top[np.clip((py + 2 * ny).round().astype(int), 0, h - 1), np.clip((px + 2 * nx).round().astype(int), 0, w - 1)]
        if probe.mean() < 0.5:
            nx, ny = -nx, -ny  # (nx, ny) points into the top
        ox = np.clip((px - 3 * nx).round().astype(int), 0, w - 1)
        oy = np.clip((py - 3 * ny).round().astype(int), 0, h - 1)
        below = lab[oy, ox]
        keep = (below != R_) & (px > 1) & (px < w - 2) & (py > 1) & (py < h - 2)
        k = 0
        lrng = np.random.default_rng(int(px[0] * 7919 + py[0] * 104729) % (2 ** 31))
        while k < len(s):
            wd = int(lrng.integers(9, 18))
            j = np.arange(k, min(k + wd, len(s)))
            k += wd
            if len(j) < 3 or not keep[j].all():
                continue
            on_face = (below[j] == F_).mean() > 0.5
            t = (j - j[0] + 0.5) / len(j)
            prof = np.sqrt(np.clip(1 - (2 * t - 1) ** 2, 0, 1))
            skew = lrng.uniform(0.7, 1.4)
            prof = np.sqrt(np.clip(1 - (2 * t ** skew - 1) ** 2, 0, 1))
            bulge = (lrng.uniform(0.3, 1.0) if on_face else lrng.uniform(0.8, 2.2)) * prof
            depth = lrng.uniform(5.0, 8.5) * np.maximum(prof, 0.3) ** 0.6
            outer = np.stack([px[j] - nx[j] * bulge, py[j] - ny[j] * bulge], 1)
            inner = np.stack([px[j] + nx[j] * depth, py[j] + ny[j] * depth], 1)[::-1]
            poly = np.concatenate([outer, inner])
            x0, y0 = np.floor(poly.min(0)).astype(int)
            x1, y1 = np.ceil(poly.max(0)).astype(int) + 1
            gx, gy = np.meshgrid(np.arange(x0, x1), np.arange(y0, y1))
            inside = MPath(poly).contains_points(np.stack([gx.ravel() + 0.5, gy.ravel() + 0.5], 1) - 0.5).reshape(gx.shape)
            sid += 1
            yy, xx = gy[inside], gx[inside]
            ok = (yy >= 0) & (yy < h) & (xx >= 0) & (xx < w)
            yy, xx = yy[ok], xx[ok]
            stone[yy, xx] = sid
            tint = lrng.uniform(0.90, 1.06)
            img[yy, xx] = np.clip(rock * 1.0 * tint * (1 + 1.4 * detail[yy, xx, None]), 0, 255)
    # each stone lit from the sun's side, shaded on the far side, a crack where it meets the next
    has = stone > 0
    sx, sy = int(round(dl[0])), int(round(dl[1]))
    toward = shift(stone, sx, sy)   # the stone one step toward the sun, at each pixel
    away = shift(stone, -sx, -sy)
    lit = has & (toward != stone)
    dark = has & (away != stone)
    crack = np.zeros_like(has)
    for dx, dy in ((1, 0), (0, 1)):
        nb = shift(stone, dx, dy)
        crack |= has & (nb > 0) & (nb != stone)
    img[lit & ~dark] *= 1.14
    img[dark] *= 0.80
    img[crack] *= 0.70
    behind = top & ~has & (shift(stone, sx, sy) > 0)   # the top just past a stone, away from the sun
    img[behind] *= 0.86
    # the outline: a pixel round every top and its stones, but where a ramp comes up
    solid = top | has
    outline = ~solid & binary_dilation(solid, CROSS) & ~ramp
    if ramp.any():
        side = ramp & (rampfrac < 0.8)
        outline |= ~solid & ~ramp & binary_dilation(side, CROSS)
    ink = np.array([62, 34, 34], np.float32)
    img[outline] = ink
    return np.clip(img, 0, 255).astype(np.uint8)


if __name__ == '__main__':
    m = sys.argv[1]
    region = tuple(int(v) for v in sys.argv[2].split(','))
    az, el = (float(sys.argv[3]), float(sys.argv[4])) if len(sys.argv) > 4 else (35.0, 50.0)
    out = compose(m, region, az, el)
    Image.fromarray(out).save(S + f'algo_{m}.png')
    print('ok', out.shape)
