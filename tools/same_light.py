#!/usr/bin/env python3
"""Compare the light of a scene on Android with the same scene on a computer.

    tools/same_light.py COMPUTER.png ANDROID.png

Fails if the whole picture or its lower half, where the land is, differs by
more than a tenth in its mean brightness, or a twelfth of the picture by more
than a fourth. Needs Pillow.
"""
import sys

from PIL import Image

ACROSS, DOWN = 4, 3


def brightness(path):
    """Mean brightness of each part, row by row, from 0 to 1."""
    # Each point of this small picture is the mean of its part.
    picture = Image.open(path).convert("L").resize((ACROSS * 2, DOWN * 2), Image.BOX)
    return [v / 255 for v in picture.tobytes()]


def mean(values):
    return sum(values) / len(values)


def off(a, b):
    # Nearly black parts differ by little that anybody could see.
    return abs(a - b) / max(a, 0.08)


def main():
    computer, android = map(brightness, sys.argv[1:3])
    half = len(computer) // 2
    whole, land = off(mean(computer), mean(android)), off(mean(computer[half:]), mean(android[half:]))
    wide = ACROSS * 2
    parts = []
    for y in range(DOWN):
        for x in range(ACROSS):
            at = [(2 * y + i) * wide + 2 * x + k for i in (0, 1) for k in (0, 1)]
            parts.append(off(mean([computer[i] for i in at]), mean([android[i] for i in at])))
    print(f"brightness off by {whole:.1%}, land {land:.1%}, worst part {max(parts):.1%}")
    if whole > 0.1 or land > 0.1 or max(parts) > 0.25:
        sys.exit("the light is not the same")


if __name__ == "__main__":
    main()
