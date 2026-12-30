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
# What Apple asks about a new app. The same text goes into the notes for the reviewer and, with a greeting, into an answer; both hold 4000 letters.
one, other = [(here / 'apple' / f'{name}.txt').read_text().strip().split('\n\n') for name in ('review', 'review-mac')]
for name, parts in (('review', one), ('review-mac', other)):
    length = len('\n\n'.join(parts))
    is_good = [part.split('.')[0] for part in parts] == [str(n + 1) for n in range(7)] and length <= 3700
    wrong += not is_good
    print(f'{"ok   " if is_good else "WRONG"} apple/{name}: {length} of 3700, {len(parts)} answers')
is_good = [n + 1 for n, (a, b) in enumerate(zip(one, other)) if a != b] == [1, 3]
wrong += not is_good
print(f'{"ok   " if is_good else "WRONG"} apple: both answers to the reviewer differ in the recording and the controls only')
sys.exit(1 if wrong else 0)
