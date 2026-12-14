"""A small SDF ray-marcher: renders KodAct's 3D empty-page art and the
opening sphere as transparent PNGs (numpy only)."""
import numpy as np, sys, json
from PIL import Image

def norm(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)

def rot_y(a):
    c, s = np.cos(a), np.sin(a)
    return np.array([[c, 0, s], [0, 1, 0], [-s, 0, c]])
def rot_x(a):
    c, s = np.cos(a), np.sin(a)
    return np.array([[1, 0, 0], [0, c, -s], [0, s, c]])
def rot_z(a):
    c, s = np.cos(a), np.sin(a)
    return np.array([[c, -s, 0], [s, c, 0], [0, 0, 1]])

# --- primitives (p: (...,3)) ---
def sd_sphere(p, c, r):
    return np.linalg.norm(p - c, axis=-1) - r
def sd_rbox(p, c, half, r, R=None):
    q = p - c
    if R is not None:
        q = q @ R  # world->local (R orthonormal, local->world is R)
    q = np.abs(q) - (np.array(half) - r)
    return np.linalg.norm(np.maximum(q, 0), axis=-1) + np.minimum(np.max(q, axis=-1), 0) - r
def sd_cyl(p, c, rad, h, r=0.0, R=None):
    q = p - c
    if R is not None:
        q = q @ R
    d = np.stack([np.linalg.norm(q[..., [0, 2]], axis=-1) - (rad - r), np.abs(q[..., 1]) - (h - r)], -1)
    return np.minimum(np.max(d, -1), 0) + np.linalg.norm(np.maximum(d, 0), axis=-1) - r
def sd_cone(p, c, rad, h, R=None):
    # round-ish cone, base at c (y=0), apex at y=h
    q = p - c
    if R is not None:
        q = q @ R
    r2 = np.linalg.norm(q[..., [0, 2]], axis=-1)
    y = q[..., 1]
    # 2D: distance to triangle (0,0)-(rad,0)-(0,h)
    k = np.array([h, rad]) / np.hypot(h, rad)
    d_side = r2 * k[0] + (y - h) * k[1]  # signed distance to slanted side (approx)
    d = np.maximum(d_side, -y)
    return d - 0.01

class Scene:
    def __init__(self, objs):
        self.objs = objs  # list of (fn, material)
    def dist(self, p):
        ds = np.stack([f(p) for f, _ in self.objs], 0)
        return ds.min(0), ds.argmin(0)

def render(scene, mats, W, H, cam, look, fov=28, light=(-0.55, 0.9, 0.55), ground=0.0, shadow_alpha=0.32, ss=2):
    w, h = W * ss, H * ss
    cam = np.array(cam, float); look = np.array(look, float)
    fwd = norm(look - cam); right = norm(np.cross(fwd, [0, 1, 0])); up = np.cross(right, fwd)
    t = np.tan(np.radians(fov) / 2)
    xs = (np.arange(w) + 0.5) / w * 2 - 1
    ys = 1 - (np.arange(h) + 0.5) / h * 2
    X, Y = np.meshgrid(xs * t * w / h, ys * t)
    rd = norm(X[..., None] * right + Y[..., None] * up + fwd)
    ro = np.broadcast_to(cam, rd.shape).copy()
    tt = np.zeros((h, w)); hit = np.zeros((h, w), bool); mid = np.zeros((h, w), int)
    for _ in range(160):
        p = ro + rd * tt[..., None]
        d, m = scene.dist(p)
        act = ~hit & (tt < 40)
        newhit = act & (d < 1e-3 * (1 + tt))
        hit |= newhit; mid = np.where(newhit, m, mid)
        tt = np.where(act & ~newhit, tt + d * 0.9, tt)
    p = ro + rd * tt[..., None]
    e = 1e-3
    def D(q): return scene.dist(q)[0]
    n = norm(np.stack([D(p + [e, 0, 0]) - D(p - [e, 0, 0]), D(p + [0, e, 0]) - D(p - [0, e, 0]), D(p + [0, 0, e]) - D(p - [0, 0, e])], -1))
    L = norm(np.array(light, float))
    def soft(origin, nrm, k=10.0):
        res = np.ones(origin.shape[:-1]); s = np.full(origin.shape[:-1], 0.02)
        o = origin + nrm * 2e-3
        for _ in range(48):
            dd = D(o + L * s[..., None])
            res = np.minimum(res, k * dd / s)
            s = s + np.clip(dd, 0.01, 0.2)
        return np.clip(res, 0, 1)
    def ao(origin, nrm):
        occ = np.zeros(origin.shape[:-1]); sc = 1.0
        for i in range(1, 6):
            hh = 0.04 * i
            occ += (hh - D(origin + nrm * hh)) * sc; sc *= 0.6
        return np.clip(1 - 2.2 * occ, 0, 1)
    sh = soft(p, n); oc = ao(p, n)
    V = -rd
    col = np.zeros((h, w, 3))
    for i, mt in enumerate(mats):
        sel = hit & (mid == i)
        if not sel.any(): continue
        base = np.array(mt["color"], float)
        nn, vv = n[sel], V[sel]
        dif = np.clip((nn * L).sum(-1), 0, 1) * sh[sel]
        fill = np.clip((nn * norm(np.array([0.7, 0.3, 0.6]))).sum(-1), 0, 1) * 0.25
        sky = 0.5 + 0.5 * nn[:, 1]
        Hh = norm(L + vv)
        spec = np.clip((nn * Hh).sum(-1), 0, 1) ** mt.get("shine", 40) * mt.get("spec", 0.25) * sh[sel]
        fres = (1 - np.clip((nn * vv).sum(-1), 0, 1)) ** 4
        rim = fres * mt.get("rim", 0.25)
        amb = (0.28 * sky + 0.06) * oc[sel]
        c = base * (amb + 0.9 * dif + fill)[:, None] + spec[:, None] + rim[:, None] * np.array(mt.get("rimc", [1, 1, 1]))
        col[sel] = c
    # tone map (gentle) and gamma
    col = 1 - np.exp(-col * 1.6)
    col = np.clip(col, 0, 1) ** (1 / 2.2)
    alpha = hit.astype(float)
    # ground contact shadow
    if shadow_alpha > 0:
        with np.errstate(divide="ignore", invalid="ignore"):
            tg = (ground - ro[..., 1]) / rd[..., 1]
        gp = ro + rd * np.where(tg > 0, tg, 0)[..., None]
        gn = np.zeros_like(gp); gn[..., 1] = 1
        gsh = soft(gp, gn, k=6.0); gao = ao(gp, gn)
        dark = np.clip(1 - np.minimum(gsh, 1) * 0.55 - gao * 0.45, 0, 1)
        dark = (1 - gsh * 0.6) * (1.25 - gao)  # combine
        dark = np.clip(dark - 0.25, 0, 1)
        fade = np.clip(1 - np.linalg.norm(gp[..., [0, 2]] - look[[0, 2]], axis=-1) / 2.2, 0, 1) ** 1.5
        sa = np.where((tg > 0) & ~hit, dark * fade * shadow_alpha, 0)
        alpha = np.where(hit, 1.0, sa)
    rgba = np.concatenate([col * hit[..., None], alpha[..., None]], -1)
    # premultiplied downsample
    rgba = rgba.reshape(H, ss, W, ss, 4).mean((1, 3))
    a = rgba[..., 3:4]
    rgb = np.where(a > 1e-6, rgba[..., :3] / np.maximum(a, 1e-6), 0)
    out = np.concatenate([rgb, a], -1)
    return Image.fromarray((np.clip(out, 0, 1) * 255 + 0.5).astype(np.uint8), "RGBA")
