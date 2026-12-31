#!/usr/bin/env python3
"""The animals, from their drawings (pets.py: SVG and CSS) to app/data/pets.json:
what each is made of, and how each part moves in each mood. A browser works out
the movement; the app only draws it. Needs playwright. Run it after changing
pets.py."""
import json, os, re, sys
from html.parser import HTMLParser
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pets import CSS_PETS, PETS
from playwright.sync_api import sync_playwright

MOODS = ["awake", "held", "joy", "eating", "asleep", "waking"]
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../app/data/pets.json")
R = lambda x: round(x, 2)


def path(d):
    """A path as absolute moves, lines and cubic curves."""
    tok = re.findall(r"[A-Za-z]|-?(?:\d+\.\d*|\.\d+|\d+)", d)
    i, x, y, sx, sy, cmd, q, out = 0, 0.0, 0.0, 0.0, 0.0, "", None, []
    def n():
        nonlocal i
        i += 1
        return float(tok[i - 1])
    while i < len(tok):
        if tok[i].isalpha():
            cmd = tok[i]; i += 1
            if cmd in "zZ":
                out.append(["Z"]); x, y, q = sx, sy, None
                continue
        r = cmd.islower(); ox, oy = (x, y) if r else (0, 0); c = cmd.upper()
        if c == "M":
            x, y = ox + n(), oy + n(); sx, sy = x, y; out.append(["M", x, y]); cmd = "l" if r else "L"; q = None
        elif c == "L":
            x, y = ox + n(), oy + n(); out.append(["L", x, y]); q = None
        elif c == "H":
            x = ox + n(); out.append(["L", x, y]); q = None
        elif c == "V":
            y = oy + n(); out.append(["L", x, y]); q = None
        elif c in "QT":
            q = (ox + n(), oy + n()) if c == "Q" else ((2 * x - q[0], 2 * y - q[1]) if q else (x, y))
            ex, ey = ox + n(), oy + n()
            out.append(["C", x + 2 / 3 * (q[0] - x), y + 2 / 3 * (q[1] - y), ex + 2 / 3 * (q[0] - ex), ey + 2 / 3 * (q[1] - ey), ex, ey]); x, y = ex, ey
        elif c == "C":
            p = [n() for _ in range(6)]; p = [v + (ox if k % 2 == 0 else oy) for k, v in enumerate(p)]
            out.append(["C", *p]); x, y = p[4:]; q = None
        else:
            raise SystemExit(f"a path command this doesn't know: {cmd} in {d}")
    return [[s[0], *map(R, s[1:])] for s in out]


def oval(cx, cy, rx, ry):
    k = 0.5523
    return [["M", cx + rx, cy], ["C", cx + rx, cy + k * ry, cx + k * rx, cy + ry, cx, cy + ry], ["C", cx - k * rx, cy + ry, cx - rx, cy + k * ry, cx - rx, cy],
            ["C", cx - rx, cy - k * ry, cx - k * rx, cy - ry, cx, cy - ry], ["C", cx + k * rx, cy - ry, cx + rx, cy - k * ry, cx + rx, cy], ["Z"]]


def rect(x, y, w, h, r):
    r = min(r, w / 2, h / 2); k = r * (1 - 0.5523)
    return [["M", x + r, y], ["L", x + w - r, y], ["C", x + w - k, y, x + w, y + k, x + w, y + r], ["L", x + w, y + h - r], ["C", x + w, y + h - k, x + w - k, y + h, x + w - r, y + h],
            ["L", x + r, y + h], ["C", x + k, y + h, x, y + h - k, x, y + h - r], ["L", x, y + r], ["C", x, y + k, x + k, y, x + r, y], ["Z"]]


class Tree(HTMLParser):
    """The SVG as nested parts; `i` numbers them in the order of the page."""
    def __init__(s):
        super().__init__(); s.root = None; s.stack = []; s.n = -1; s.paint = []
    def handle_starttag(s, tag, a):
        a = dict(a); s.n += 1
        # a group's colours are its parts'
        s.paint.append({**(s.paint[-1] if s.paint else {}), **{k: a[k] for k in ("fill", "stroke", "stroke-width") if k in a}})
        a = {**s.paint[-1], **a} if tag != "svg" else a
        f = lambda k, d=0: float(a.get(k, d)); p = {"i": s.n}
        sh = {"path": lambda: path(a["d"]), "circle": lambda: oval(f("cx"), f("cy"), f("r"), f("r")), "ellipse": lambda: oval(f("cx"), f("cy"), f("rx"), f("ry")),
              "rect": lambda: rect(f("x"), f("y"), f("width"), f("height"), f("rx"))}
        if tag == "text":  # a "z", drawn, so it needs no font
            k = float(a["font-size"]) / 15; x, y = f("x"), f("y")
            p["d"] = [["M", x, y - 8 * k], ["L", x + 7 * k, y - 8 * k], ["L", x, y], ["L", x + 7 * k, y]]; p.update(stroke=a["fill"], width=2.2 * k)
        elif tag in sh:
            p["d"] = [[c[0], *map(R, c[1:])] for c in sh[tag]()]
            if a.get("fill", "#000") != "none": p["fill"] = a.get("fill", "#000")
            if "stroke" in a: p.update(stroke=a["stroke"], width=float(a.get("stroke-width", 1)))
        if "opacity" in a: p["alpha"] = float(a["opacity"])
        if a.get("transform"):
            m = re.match(r"(\w+)\((.*)\)", a["transform"]); v = [float(z) for z in re.split(r"[ ,]+", m[2])]
            p["at"] = v if m[1] == "matrix" else [1, 0, 0, 1, *v]
        (s.stack[-1].setdefault("in", []).append(p)) if s.stack else setattr(s, "root", p)
        s.stack.append(p)
    def handle_endtag(s, tag):
        s.stack.pop(); s.paint.pop()


JS = """(mood) => {
  const svg = document.querySelector('svg'), all = [svg, ...svg.querySelectorAll('*')], out = {};
  const plain = document.createElement('style'); plain.textContent = '*{animation:none!important;transition:none!important;display:inline!important}svg *{transform:none!important}';
  document.head.append(plain);
  // (a class's transform hides the attribute's; the boxes are the drawing's own)
  const box = all.map((e) => { try { const b = e.getBBox(); return [b.x, b.y, b.width, b.height]; } catch (x) { return [0, 0, 0, 0]; } });
  plain.remove();
  const still = document.createElement('style'); still.textContent = '*{animation:none!important;transition:none!important}'; document.head.append(still);
  const rest = all.map((e) => { const c = getComputedStyle(e); return { hide: c.display === 'none', alpha: +c.opacity, to: c.transform, attr: !!e.getAttribute('transform') }; });
  still.remove();
  all.forEach((e, i) => {
    if (i === 0) return;
    const c = getComputedStyle(e), o = c.transformOrigin.split(' ').map(parseFloat), b = box[i], r = rest[i], own = {};
    if (r.hide) own.hide = true;
    if (r.alpha !== 1 && !e.getAttribute('opacity')) own.alpha = r.alpha;
    if (r.to !== 'none' && !r.attr) own.to = r.to;
    const a = e.getAnimations().filter((a) => a.animationName);
    if (a.length) {
      const t = a[0].effect.getTiming();
      own.anim = { name: a[0].animationName, dur: t.duration, delay: t.delay, loop: t.iterations === Infinity, hold: t.fill === 'both', frames: a[0].effect.getKeyframes().map((k) => ({ at: k.computedOffset, ease: k.easing, to: k.transform, alpha: k.opacity })) };
    }
    if (own.anim || own.to) own.origin = [b[0] + o[0], b[1] + o[1]];
    if (Object.keys(own).length) out[i] = own;
  });
  return out;
}"""


def turn(css):
    """A CSS transform as [tx, ty, degrees, sx, sy]: moved, turned, stretched."""
    import math
    if not css or css == "none": return [0, 0, 0, 1, 1]
    m = [1, 0, 0, 1, 0, 0]; deg = 0
    mul = lambda a, b: [a[0] * b[0] + a[2] * b[1], a[1] * b[0] + a[3] * b[1], a[0] * b[2] + a[2] * b[3], a[1] * b[2] + a[3] * b[3], a[0] * b[4] + a[2] * b[5] + a[4], a[1] * b[4] + a[3] * b[5] + a[5]]
    sx = sy = 1
    for f, v in re.findall(r"(\w+)\(([^)]*)\)", css):
        v = [float(re.sub(r"[a-z%]+$", "", z.strip())) for z in v.split(",")]
        if f == "translate": m = mul(m, [1, 0, 0, 1, v[0], v[1] if len(v) > 1 else 0])
        elif f == "translateX": m = mul(m, [1, 0, 0, 1, v[0], 0])
        elif f == "translateY": m = mul(m, [1, 0, 0, 1, 0, v[0]])
        elif f == "rotate": deg += v[0]; r = math.radians(v[0]); m = mul(m, [math.cos(r), math.sin(r), -math.sin(r), math.cos(r), 0, 0])
        elif f in ("scale", "scaleX", "scaleY"):
            a = v[0] if f != "scaleY" else 1; b = (v[1] if len(v) > 1 else v[0]) if f != "scaleX" else 1; sx *= a; sy *= b; m = mul(m, [a, 0, 0, b, 0, 0])
        elif f == "matrix":
            deg = math.degrees(math.atan2(v[1], v[0])); sx = math.hypot(v[0], v[1]); sy = (v[0] * v[3] - v[1] * v[2]) / (sx or 1); m = v
        else: raise SystemExit(f"a transform this doesn't know: {f}")
    return [R(m[4]), R(m[5]), R(deg), round(sx, 3), round(sy, 3)]


EASE = {"linear": 0, "ease": 1, "ease-in": 2, "ease-out": 3, "ease-in-out": 4}
out = {}
with sync_playwright() as p:
    pg = p.chromium.launch().new_page()
    for id_, name, draw, *_ in PETS:
        t = Tree(); svg = draw(120); t.feed(svg); moods = {}
        for mood in MOODS:
            pg.set_content(f"<style>{CSS_PETS}</style><div class='{mood}'>{svg}</div>")
            pg.wait_for_timeout(40)
            got = {}
            for i, o in pg.evaluate(JS, mood).items():
                q = {}
                if o.get("hide"): q["hide"] = True
                if "alpha" in o: q["alpha"] = o["alpha"]
                if "to" in o: q["to"] = turn(o["to"])
                if "origin" in o: q["o"] = [R(v) for v in o["origin"]]
                a = o.get("anim")
                if a:
                    q["ms"] = R(a["dur"]); q["wait"] = R(a["delay"])
                    if a["loop"]: q["loop"] = True
                    if a["hold"]: q["hold"] = True
                    st = lambda e: 5 if "step" in e else EASE[e]
                    tr = [[round(k["at"], 3), st(k["ease"]), *turn(k["to"])] for k in a["frames"] if k.get("to") is not None]
                    al = [[round(k["at"], 3), st(k["ease"]), float(k["alpha"])] for k in a["frames"] if k.get("alpha") is not None]
                    if any(f[2:] != [0, 0, 0, 1, 1] for f in tr): q["turns"] = tr
                    if any(f[2] != 1 for f in al): q["fades"] = al
                got[i] = q
            moods[mood] = got
        out[id_] = {"art": t.root, "moods": moods}
json.dump(out, open(OUT, "w"), separators=(",", ":"))
print(os.path.getsize(OUT), "bytes;", ", ".join(out))
