#!/usr/bin/env python3
"""The little friends for the website, from the same drawings as the app's:
website/friend.js puts one wherever a page has <span data-friend="raven">."""
import json, os, re, sys
sys.dont_write_bytecode = True
here = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, here)
from pets import CSS_PETS, PETS
css = CSS_PETS
svgs = {k: f(110) for k, _, f, *_ in PETS}
names = {k: n for k, n, *_ in PETS}
js = """// The app's little friends, on its website: drag one, click it. Made by scripts/pets/website.py
(function () {
  var homes = document.querySelectorAll("[data-friend]");
  if (!homes.length) return;
  var css = document.createElement("style");
  css.textContent = %s + "[data-friend] button{all:unset;cursor:grab;touch-action:none;display:inline-block;position:relative;z-index:5}[data-friend] button:focus-visible{outline:2px solid var(--gold);outline-offset:4px;border-radius:12px}@media (prefers-color-scheme:dark){[data-friend] svg{filter:drop-shadow(0 0 1.5px rgba(255,255,255,.7))}}";
  document.head.appendChild(css);
  var art = %s, names = %s;
  homes.forEach(function (home) { live(home, home.dataset.friend); });
  function live(home, kind) {
  if (!art[kind]) return;
  var b = document.createElement("button");
  b.setAttribute("aria-label", names[kind] + ". Drag it, or move it with the arrow keys");
  b.innerHTML = '<div>' + art[kind] + '</div>';
  home.appendChild(b);
  var x = 0, y = 0, g = null, right = false, speed = 0, beat, alone, calm;
  var still = matchMedia("(prefers-reduced-motion: reduce)");
  function mood(m) { b.className = m; }
  function put() { b.style.transform = "translate(" + x + "px," + y + "px)"; b.firstChild.style.transform = right ? "scaleX(-1)" : ""; }
  function pace(r) { if (b.getAnimations) b.getAnimations({ subtree: true }).forEach(function (a) { a.playbackRate = r; }); }
  function rest() { clearTimeout(alone); if (still.matches) return; alone = setTimeout(function () { mood("eating"); alone = setTimeout(function () { mood("asleep"); }, 3700); }, 30000); }
  function to(m, ms) { clearTimeout(calm); mood(m); calm = setTimeout(function () { mood(""); }, ms); }
  b.addEventListener("pointerdown", function (e) {
    var slept = b.className === "asleep";
    clearTimeout(alone); b.setPointerCapture(e.pointerId);
    g = { x: e.clientX - x, y: e.clientY - y, sx: e.clientX, sy: e.clientY, lx: e.clientX, ly: e.clientY, t: e.timeStamp, moved: false, slept: slept };
    if (slept) to("waking", 1100);
  });
  b.addEventListener("pointermove", function (e) {
    if (!g) return;
    if (!g.moved && Math.hypot(e.clientX - g.sx, e.clientY - g.sy) < 6) return;
    if (!g.moved) { g.moved = true; clearTimeout(calm); mood("held"); beat = setInterval(function () { speed *= 0.86; pace(Math.max(0.35, Math.min(3, 0.35 + speed * 1.6))); }, 60); }
    var dx = e.clientX - g.lx;
    speed = Math.max(speed * 0.7, Math.hypot(dx, e.clientY - g.ly) / Math.max(1, e.timeStamp - g.t));
    if (Math.abs(dx) > 1.5) right = dx > 0;
    g.lx = e.clientX; g.ly = e.clientY; g.t = e.timeStamp; x = e.clientX - g.x; y = e.clientY - g.y; put();
  });
  function up() { if (!g) return; clearInterval(beat); if (g.moved) mood(""); else if (!g.slept) to("joy", 1050); g = null; rest(); }
  b.addEventListener("pointerup", up);
  b.addEventListener("pointercancel", up);
  b.addEventListener("keydown", function (e) {
    var d = { ArrowLeft: [-16, 0], ArrowRight: [16, 0], ArrowUp: [0, -16], ArrowDown: [0, 16] }[e.key];
    if (!d) return;
    e.preventDefault(); mood(""); x += d[0]; y += d[1]; if (d[0]) right = d[0] > 0; put(); rest();
  });
  rest();
  }
})();
""" % (json.dumps(css), json.dumps(svgs, ensure_ascii=False), json.dumps(names))
open(os.path.join(here, "../../website/friend.js"), "w").write(js)
print(len(js), "bytes")
