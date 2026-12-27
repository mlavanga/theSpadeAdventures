#!/usr/bin/env python3
"""Counts the texts for the stores and compares them with the limits of Google and Apple: python3 store/check.py"""
import pathlib
import sys

LIMITS = {
    'google': {'title': 30, 'short': 80, 'full': 4000, 'new': 500},
    'apple': {'name': 30, 'subtitle': 30, 'promotion': 170, 'description': 4000, 'keywords': 100, 'new': 4000},
}
here = pathlib.Path(__file__).parent
wrong = 0
for store, limits in LIMITS.items():
    for folder in sorted((here / store).iterdir()):
        if not folder.is_dir():
            continue
        for name, limit in limits.items():
            text = (folder / f'{name}.txt').read_text().rstrip('\n')
            is_good = 0 < len(text) <= limit and text == text.strip()
            wrong += not is_good
            print(f'{"ok   " if is_good else "WRONG"} {store}/{folder.name}/{name}: {len(text)} of {limit}')
sys.exit(1 if wrong else 0)
