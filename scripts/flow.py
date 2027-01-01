#!/usr/bin/env python3
"""The tree of every screen, from docs/screens.txt and the golden pictures.

  flow.py check            every golden picture is in the tree, and the other way
  flow.py draw PICS OUT    PICS: unpacked pictures; OUT/pics/*.webp, OUT/tree.json
"""
import fnmatch, json, pathlib, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
W, H = 288, 179          # a picture
COL, ROW = W + 190, H + 74  # from one to the next


def read():
    nodes, same, line = [], [], []
    for l in (ROOT / "docs/screens.txt").read_text().splitlines():
        if not l.strip() or l.startswith("#"):
            continue
        if l.startswith("same:"):
            same += l[5:].split()
            continue
        deep = (len(l) - len(l.lstrip())) // 2
        title, press, pic = [x.strip() for x in l.split(" | ")]
        line = line[:deep]
        if len(line) != deep:
            raise SystemExit(f"too far in: {l.strip()}")
        nodes.append(dict(title=title, press=press, pic=None if pic == "-" else pic, up=line[-1] if line else None, deep=deep))
        line.append(len(nodes) - 1)
    return nodes, same


def check():
    nodes, same = read()
    gold = {p["name"] for p in json.loads((ROOT / "tests/golden/states.json").read_text())["pictures"]}
    here = {n["pic"] for n in nodes if n["pic"]}
    bad = [f"no such picture: {p}" for p in sorted(here - gold)]
    bad += [f"not in docs/screens.txt: {p}" for p in sorted(gold - here) if not any(fnmatch.fnmatch(p, s) for s in same)]
    return bad


def place(nodes):
    """Each screen beside the one it's opened from, level with its own first."""
    kids = {i: [j for j, n in enumerate(nodes) if n["up"] == i] for i in range(len(nodes))}
    at, y = {}, [0]

    def go(i):
        if kids[i]:
            at[i] = y[0]
            for k in kids[i]:
                go(k)
        else:
            at[i] = y[0]
            y[0] += ROW
        if nodes[i]["deep"] == 1:
            y[0] += 40

    go(0)
    return at, kids


def main():
    if sys.argv[1:] == ["check"]:
        bad = check()
        print("\n".join(bad) or "every screen is in the tree")
        return 1 if bad else 0
    from PIL import Image
    pics, out = pathlib.Path(sys.argv[2]), pathlib.Path(sys.argv[3])
    (out / "pics").mkdir(parents=True, exist_ok=True)
    nodes, _ = read()
    at, _ = place(nodes)
    for i, n in enumerate(nodes):
        n.update(x=n["deep"] * COL, y=at[i])
        if n["pic"]:
            im = Image.open(pics / f"{n['pic']}-light.png").convert("RGB")
            im.thumbnail((W * 3, H * 3))
            im.save(out / "pics" / f"{n['pic']}.webp", quality=82)
    (out / "tree.json").write_text(json.dumps(nodes, ensure_ascii=False, indent=1))
    print(len(nodes), "screens,", sum(1 for n in nodes if n["pic"]), "with a picture")
    return 0


if __name__ == "__main__":
    sys.exit(main())
