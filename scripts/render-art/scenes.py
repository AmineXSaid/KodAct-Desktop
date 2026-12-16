import sys, numpy as np
sys.path.insert(0, __import__("os").path.dirname(__file__))
from render import *

def srgb(h):
    v = np.array([(h >> 16) & 255, (h >> 8) & 255, h & 255]) / 255.0
    return v ** 2.2

PAL = {
    "dark": dict(body=srgb(0x3a3a3e), body2=srgb(0x2a2a2e), paper=srgb(0x9a9aa0), accent=srgb(0xb0405f), line=srgb(0x6a6a70), shadow=0.0),
    "light": dict(body=srgb(0xd9d9dc), body2=srgb(0xc6c6ca), paper=srgb(0xf4f4f5), accent=srgb(0x8a2446), line=srgb(0xa9a9ae), shadow=0.30),
}

def docs(m):
    objs, mats = [], []
    def add(f, mat): objs.append((f, None)); mats.append(mat)
    sheet = dict(color=m["paper"], spec=0.15, shine=30, rim=0.18)
    for i, (a, x, z) in enumerate([(0.30, -0.18, -0.05), (0.10, 0.0, 0.0), (-0.12, 0.16, 0.06)]):
        R = rot_y(a)
        y = 0.04 + i * 0.075
        add(lambda p, R=R, y=y, x=x, z=z: sd_rbox(p, np.array([x, y, z]), (0.62, 0.028, 0.80), 0.022, R),
            dict(sheet, color=m["paper"] * (0.78 + 0.11 * i)))
    R = rot_y(-0.12); top = 0.04 + 2 * 0.075 + 0.03
    for j, w in enumerate([0.70, 0.86, 0.80, 0.52]):
        zz = -0.42 + j * 0.2
        add(lambda p, R=R, zz=zz, w=w: sd_rbox(p, np.array([0.16, top, 0.06]) + R @ np.array([-0.32 + w * 0.5 * 0.82 - 0.14, 0, zz]), (w * 0.41, 0.012, 0.035), 0.012, R),
            dict(color=m["accent"] if j == 0 else m["line"], spec=0.2, shine=30, rim=0.1))
    return Scene(objs), mats

def projects(m):
    objs, mats = [], []
    def add(f, mat): objs.append((f, None)); mats.append(mat)
    G = rot_y(-0.42)
    def part(base, half, r, Rl, mat, lift=(0, 1, 0)):
        R = G @ Rl
        c = G @ np.array(base, float) + R @ np.array([0, half[1], 0])
        add(lambda p, c=c, R=R: sd_rbox(p, c, half, r, R), mat)
    body = dict(color=m["body"], spec=0.25, shine=40, rim=0.25)
    back = rot_x(-0.20)
    part([0, 0, -0.16], (0.82, 0.56, 0.035), 0.035, back, dict(body, color=m["body2"]))
    # the tab sits on the back panel's top edge, at its left
    R = G @ back; c = G @ np.array([0, 0, -0.16]) + R @ np.array([-0.50, 1.16, 0])
    add(lambda p, c=c, R=R: sd_rbox(p, c, (0.26, 0.08, 0.035), 0.035, R), dict(body, color=m["body2"]))
    part([0.02, 0.02, -0.10], (0.72, 0.52, 0.012), 0.012, rot_x(-0.12), dict(color=m["paper"] * 0.9, spec=0.15, shine=30, rim=0.15))
    part([-0.06, 0.02, -0.06], (0.70, 0.48, 0.012), 0.012, rot_x(-0.04), dict(color=m["paper"], spec=0.15, shine=30, rim=0.15))
    front = rot_x(0.30)
    part([0, 0, 0.0], (0.84, 0.44, 0.04), 0.04, front, body)
    R = G @ front; c = G @ np.array([0, 0, 0.0]) + R @ np.array([0.46, 0.62, 0.045])
    add(lambda p, c=c, R=R: sd_rbox(p, c, (0.20, 0.035, 0.015), 0.015, R), dict(color=m["accent"], spec=0.4, shine=60, rim=0.2))
    return Scene(objs), mats

def design(m):
    objs, mats = [], []
    def add(f, mat): objs.append((f, None)); mats.append(mat)
    add(lambda p: sd_rbox(p, np.array([-0.42, 0.34, 0.05]), (0.34, 0.34, 0.34), 0.05, rot_y(0.55)), dict(color=m["body"], spec=0.25, shine=40, rim=0.25))
    add(lambda p: sd_sphere(p, np.array([0.40, 0.30, 0.25]), 0.30), dict(color=m["accent"], spec=0.7, shine=90, rim=0.3))
    add(lambda p: sd_cyl(p, np.array([0.18, 0.24, -0.45]), 0.24, 0.24, 0.04), dict(color=m["paper"] * 0.85, spec=0.2, shine=40, rim=0.2))
    return Scene(objs), mats

def plan(m):
    """A clipboard with a task list: three ticks to do, the first in burgundy."""
    objs, mats = [], []
    def add(f, mat): objs.append((f, None)); mats.append(mat)
    R = rot_y(0.12)
    def at(x, y, z): return R @ np.array([x, y, z], float)
    body = dict(color=m["body"], spec=0.25, shine=40, rim=0.25)
    add(lambda p: sd_rbox(p, at(0, 0.05, 0), (0.66, 0.05, 0.86), 0.05, R), body)
    add(lambda p: sd_rbox(p, at(0, 0.12, 0.04), (0.56, 0.02, 0.74), 0.02, R), dict(color=m["paper"], spec=0.15, shine=30, rim=0.18))
    # the clip, across the board's far edge
    add(lambda p: sd_rbox(p, at(0, 0.17, -0.80), (0.24, 0.06, 0.10), 0.05, R), dict(body, color=m["body2"]))
    top = 0.155
    for j, w in enumerate([0.66, 0.52, 0.60]):
        zz = -0.40 + j * 0.34
        box = dict(color=m["accent"], spec=0.5, shine=70, rim=0.2) if j == 0 else dict(color=m["line"], spec=0.2, shine=30, rim=0.1)
        add(lambda p, zz=zz: sd_rbox(p, at(-0.34, top + 0.02, zz), (0.09, 0.03, 0.09), 0.03, R), box)
        add(lambda p, zz=zz, w=w: sd_rbox(p, at(-0.18 + w * 0.5, top, zz), (w * 0.5, 0.012, 0.035), 0.012, R),
            dict(color=m["line"], spec=0.2, shine=30, rim=0.1))
    return Scene(objs), mats

def agents(m):
    """A burgundy hub with three grey agents, joined by rods."""
    objs, mats = [], []
    def add(f, mat): objs.append((f, None)); mats.append(mat)
    hub = np.array([0.0, 0.44, 0.0])
    nodes = [np.array([-0.66, 0.19, 0.40]), np.array([0.50, 0.19, -0.62]), np.array([0.42, 0.19, 0.62])]
    for n in nodes:
        d = n - hub; L = np.linalg.norm(d); mid = (hub + n) / 2
        # a rod along d: a cylinder's y axis turned onto d
        y = d / L; x = norm(np.cross(y, [0, 0, 1])); z = np.cross(x, y)
        Rr = np.stack([x, y, z], 1)
        add(lambda p, mid=mid, Rr=Rr, L=L: sd_cyl(p, mid, 0.035, L / 2, 0.0, Rr), dict(color=m["line"], spec=0.2, shine=30, rim=0.15))
    add(lambda p: sd_sphere(p, hub, 0.27), dict(color=m["accent"], spec=0.7, shine=90, rim=0.3))
    for i, n in enumerate(nodes):
        add(lambda p, n=n: sd_sphere(p, n, 0.19), dict(color=(m["body"] if i == 0 else m["paper"] * 0.85), spec=0.3, shine=50, rim=0.25))
    return Scene(objs), mats

def browser(m):
    """A browser window leaning back: its bar, an address pill and a page."""
    objs, mats = [], []
    def add(f, mat): objs.append((f, None)); mats.append(mat)
    G = rot_y(-0.30) @ rot_x(-0.30)
    base = np.array([0.0, 0.58, 0.0])
    def at(x, y, z): return base + G @ np.array([x, y, z], float)
    body = dict(color=m["body"], spec=0.25, shine=40, rim=0.25)
    add(lambda p: sd_rbox(p, at(0, 0, 0), (0.86, 0.62, 0.045), 0.045, G), body)
    add(lambda p: sd_rbox(p, at(0, -0.10, 0.04), (0.78, 0.46, 0.012), 0.012, G), dict(color=m["paper"], spec=0.15, shine=30, rim=0.18))
    for k, x in enumerate([-0.70, -0.60, -0.50]):
        col = dict(color=m["accent"], spec=0.6, shine=80, rim=0.2) if k == 0 else dict(color=m["line"], spec=0.2, shine=30, rim=0.1)
        add(lambda p, x=x: sd_rbox(p, at(x, 0.48, 0.05), (0.035, 0.035, 0.02), 0.02, G), col)
    add(lambda p: sd_rbox(p, at(0.08, 0.48, 0.05), (0.46, 0.05, 0.015), 0.015, G), dict(color=m["body2"], spec=0.2, shine=30, rim=0.1))
    # the page: a heading, a picture and lines
    line = dict(color=m["line"], spec=0.2, shine=30, rim=0.1)
    add(lambda p: sd_rbox(p, at(-0.36, 0.18, 0.06), (0.32, 0.04, 0.015), 0.015, G), line)
    add(lambda p: sd_rbox(p, at(0.40, -0.12, 0.06), (0.28, 0.24, 0.015), 0.015, G), dict(color=(m["paper"] + m["line"]) / 2, spec=0.2, shine=30, rim=0.1))
    for j, w in enumerate([0.36, 0.30, 0.34]):
        add(lambda p, j=j, w=w: sd_rbox(p, at(-0.64 + w, 0.0 - j * 0.15, 0.06), (w, 0.025, 0.012), 0.012, G), line)
    return Scene(objs), mats

def files(m):
    """A file tree: a folder, and under it two files on their guide, the
    one KodAct changed in burgundy."""
    objs, mats = [], []
    def add(f, mat): objs.append((f, None)); mats.append(mat)
    R = rot_y(0.10)
    def at(x, y, z): return R @ np.array([x + 0.08, y, z], float)
    guide = dict(color=m["line"], spec=0.2, shine=30, rim=0.12)
    # the guide: down from under the folder, then across to each file
    gx = -0.50
    add(lambda p: sd_cyl(p, at(gx, 0.03, -0.05), 0.026, 0.45, 0.0, R @ rot_x(np.pi / 2)), guide)
    for z in (-0.02, 0.40):
        add(lambda p, z=z: sd_cyl(p, at(gx + 0.12, 0.03, z), 0.026, 0.12, 0.0, R @ rot_z(np.pi / 2)), guide)
    # the folder: a slab with a tab on its back edge
    body = dict(color=m["body"], spec=0.25, shine=40, rim=0.25)
    add(lambda p: sd_rbox(p, at(-0.30, 0.05, -0.50), (0.38, 0.05, 0.17), 0.035, R), body)
    add(lambda p: sd_rbox(p, at(-0.52, 0.07, -0.66), (0.15, 0.05, 0.06), 0.03, R), dict(body, color=m["body2"]))
    sheet = dict(color=m["paper"], spec=0.15, shine=30, rim=0.18)
    for z, acc in ((-0.02, False), (0.40, True)):
        add(lambda p, z=z: sd_rbox(p, at(0.16, 0.035, z), (0.40, 0.035, 0.14), 0.03, R), sheet)
        add(lambda p, z=z: sd_rbox(p, at(0.02, 0.075, z), (0.20, 0.008, 0.028), 0.008, R),
            dict(color=m["accent"], spec=0.4, shine=60, rim=0.2) if acc else dict(color=m["line"], spec=0.2, shine=30, rim=0.1))
    return Scene(objs), mats

def sphere(m, dark):
    acc = srgb(0xe0889f) if dark else srgb(0x7a1f3d)
    return Scene([(lambda p: sd_sphere(p, np.array([0, 0, 0]), 1.0), None)]), [dict(color=acc, spec=0.9, shine=120, rim=0.35)]

LOOKY = {"projects": 0.52, "browser": 0.47, "agents": 0.26, "files": 0.10}
FOV = {"projects": 22, "docs": 18.5, "design": 17, "plan": 18.5, "agents": 18, "files": 17, "browser": 23}
out = sys.argv[1]
which = sys.argv[2:] or ["docs", "projects", "design", "plan", "agents", "files", "browser", "sphere"]
for mode in ("dark", "light"):
    m = PAL[mode]
    for name in which:
        if name == "sphere":
            sc, mt = sphere(m, mode == "dark")
            img = render(sc, mt, 48, 48, cam=(0, 0.6, 7.0), look=(0, 0, 0), fov=17.5, light=(-0.5, 0.8, 0.6), shadow_alpha=0, ss=8)
        else:
            sc, mt = {"docs": docs, "projects": projects, "design": design, "plan": plan, "files": files, "agents": agents, "browser": browser}[name](m)
            img = render(sc, mt, 480, 224 * 3 // 2, cam=(2.6, 2.4, 3.6), look=(0, LOOKY.get(name, 0.18), 0), fov=FOV.get(name, 20), shadow_alpha=m["shadow"] or 0.0, ss=2)
        img.save(f"{out}/{name}-{mode}.png")
        print(name, mode, img.size)
