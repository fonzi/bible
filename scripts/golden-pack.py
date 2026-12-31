#!/usr/bin/env python3
"""The golden pictures, between tests/golden's .webp and the .png that's compared.
unpack <golden> <to>          all of them, as .png
keep <new> <golden> <old>     the ones that are new or differ; the rest stay as they are"""
import glob
import os
import sys

from PIL import Image

what, here, to = sys.argv[1:4]
if what == "unpack":
    for f in glob.glob(here + "/*.webp"):
        Image.open(f).convert("RGB").save(f"{to}/{os.path.basename(f)[:-5]}.png", compress_level=1)
else:
    old, n = sys.argv[4], 0
    for f in sorted(glob.glob(here + "/*.png")):
        name = os.path.basename(f)[:-4]
        same = os.path.exists(f"{old}/{name}.png") and not os.path.exists(f"{here}/{name}.differs.png")
        if name.endswith(".differs") or same:
            continue
        Image.open(f).convert("RGB").save(f"{to}/{name}.webp", lossless=True, quality=100, method=4)
        n += 1
    print(f"Kept: {n} pictures")
