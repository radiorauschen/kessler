#!/usr/bin/env python3
"""The animated logo in the README: the icon in the colours of every scheme,
each once, in a random order, each held a moment and crossfaded into the
next — and from the last back into the first, so it loops without a seam.

The frames come from the window's own drawing, one icon per scheme:

    KESSLER_ICON_FRAMES=/tmp/icon-frames cargo test --bin kessler icon_frames -- --ignored
    bundle/make-logo-animation.py /tmp/icon-frames

It writes `docs/screenshots/logo.webp` (240 px, 15 frames a second, for the
README) and, beside the frames, `kessler-icons-zufall-transparent.webm`
(634 px, 30 frames a second, VP9 with alpha, if ffmpeg is there) — the large
one stays out of the repository.
"""

import pathlib
import random
import shutil
import subprocess
import sys
import tempfile

from PIL import Image

HERE = pathlib.Path(__file__).resolve().parent
WEBP = HERE.parent / "docs" / "screenshots" / "logo.webp"

HOLD = (0.4, 1.0)
FADE = 5
RATE = 30
CUT = 888
LARGE = 634
SMALL = 240
SMALL_RATE = 15

def main() -> None:
    folder = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "/tmp/icon-frames")
    icons = sorted(folder.glob("*.png"))
    if not icons:
        sys.exit(f"no frames in {folder} — see the top of this file")
    icons = [p for p in icons if "Eigenes" not in p.name]
    margin = (1024 - CUT) // 2
    pictures = [Image.open(p).convert("RGBA").crop((margin, margin, margin + CUT, margin + CUT)).resize((LARGE, LARGE), Image.LANCZOS) for p in icons]

    luck = random.Random(1969)
    order = [(i, luck.uniform(*HOLD)) for i in luck.sample(range(len(pictures)), len(pictures))]

    frames: list[tuple[Image.Image, int]] = []
    for n, (i, hold) in enumerate(order):
        after = order[(n + 1) % len(order)][0]
        frames.append((pictures[i], max(1, round(hold * RATE) - FADE)))
        for f in range(FADE):
            frames.append((Image.blend(pictures[i], pictures[after], (f + 1) / (FADE + 1)), 1))

    small, durations, carry = [], [], 0
    step = RATE // SMALL_RATE
    for picture, ticks in frames:
        carry += ticks
        if carry >= step:
            small.append(picture.resize((SMALL, SMALL), Image.LANCZOS))
            durations.append(round(1000 * (carry - carry % step) / RATE))
            carry %= step
    small[0].save(WEBP, save_all=True, append_images=small[1:], duration=durations, loop=0, lossless=False, quality=88, method=6)
    seconds = sum(durations) / 1000
    print(f"wrote {WEBP.relative_to(HERE.parent)}: {len(small)} frames, {len(order)} schemes, {seconds:.1f} s")

    if shutil.which("ffmpeg"):
        with tempfile.TemporaryDirectory() as scratch:
            n = 0
            for picture, ticks in frames:
                for _ in range(ticks):
                    picture.save(pathlib.Path(scratch) / f"{n:05}.png")
                    n += 1
            out = folder / "kessler-icons-zufall-transparent.webm"
            subprocess.run(
                ["ffmpeg", "-loglevel", "error", "-y", "-framerate", str(RATE), "-i", f"{scratch}/%05d.png",
                 "-c:v", "libvpx-vp9", "-pix_fmt", "yuva420p", "-b:v", "0", "-crf", "30", str(out)],
                check=True,
            )
            print(f"wrote {out}")

if __name__ == "__main__":
    main()
