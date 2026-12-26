#!/usr/bin/env python3
"""Compares a language of assets/i18n with the Italian original: python3 tools/compare_texts.py en

Names what is missing or superfluous, texts that use other values, lines of conversations that are too long, and numbers that have lost the
space that keeps them beside their unit. The tests of ts_i18n check the same names and values again for the game itself."""
import re
import sys
from pathlib import Path

FOLDER = Path(__file__).resolve().parent.parent / "assets" / "i18n"
# Longest texts, by the beginning of their names. The first that fits counts.
LONGEST = [("dialogo-mirta-signori", 140), ("dialogo-mirta-mapinguari", 140), ("dialogo-mirta-colosso", 140), ("dialogo-mirta-re-", 140),
           ("dialogo-", 160), ("storia-mapinguari", 100), ("storia-colosso", 100), ("storia-re-", 100), ("storia-signori", 100)]


def texts(language):
    """Every text of a language with its name and file."""
    found = {}
    for path in sorted((FOLDER / language).glob("*.ftl")):
        name = None
        for line in path.read_text(encoding="utf-8").split("\n"):
            start = re.match(r"([a-z][a-z0-9_-]*) =(.*)", line)
            if start:
                name = start.group(1)
                found[name] = (path.name, start.group(2).strip())
            elif name and re.match(r"[ }]", line):
                found[name] = (path.name, found[name][1] + "\n" + line.strip())
            else:
                name = None
    return found


def main(language):
    original, other = texts("it"), texts(language)
    problems = []
    for name in original.keys() - other.keys():
        problems.append(f"missing: {original[name][0]}: {name}")
    for name in other.keys() - original.keys():
        problems.append(f"nobody asks for it: {other[name][0]}: {name}")
    values = lambda text: set(re.findall(r"\$([a-z_]+)", text))
    same = []
    for name in sorted(original.keys() & other.keys()):
        (file, text), (place, new) = original[name], other[name]
        if file != place:
            problems.append(f"{name} stands in {place}, not in {file}")
        # A language may leave out a choice by the hero, never a number or a key.
        lost, added = values(text) - values(new) - {"eroe"}, values(new) - values(text)
        if lost or added:
            problems.append(f"{name}: without {sorted(lost)}, with unknown {sorted(added)}")
        if text.count("\u00a0") and not new.count("\u00a0"):
            problems.append(f"{name}: the space U+00A0 is gone")
        limit = next((most for begin, most in LONGEST if name.startswith(begin)), None)
        if limit and len(new) > limit:
            problems.append(f"{name}: {len(new)} characters, at most {limit}")
        if text == new:
            same.append(name)
    print("\n".join(problems) or "all texts are there, with the same values")
    print(f"{len(other)} texts; the same as in Italian: {', '.join(same)}")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
