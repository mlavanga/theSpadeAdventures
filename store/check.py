#!/usr/bin/env python3
"""Counts the texts for the stores and compares them with the limits of Google and Apple: python3 store/check.py"""
import pathlib
import sys

LIMITS = {
    'google': {'title': 30, 'short': 80, 'full': 4000, 'new': 500},
    'apple': {'name': 30, 'subtitle': 30, 'promotion': 170, 'description': 4000, 'description-mac': 4000, 'keywords': 100, 'new': 4000},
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
        if 'description-mac' in limits:
            # Nobody plays with the fingers on a Mac. Everything else is the same there, so whoever changes one text has to change both.
            one, other = [(folder / f'{name}.txt').read_text().split('\n') for name in ('description', 'description-mac')]
            is_good = len(one) == len(other) and sum(a != b for a, b in zip(one, other)) == 1
            wrong += not is_good
            print(f'{"ok   " if is_good else "WRONG"} {store}/{folder.name}: both descriptions differ in the line about the controls only')
sys.exit(1 if wrong else 0)
