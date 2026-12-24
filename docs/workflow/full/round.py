#!/usr/bin/env python3
"""Joins thespade-milestone.js and the items of a round into one script for the Workflow tool: round.py round-1.json > script.js"""
import json
import pathlib
import sys

here = pathlib.Path(__file__).resolve().parent
items = json.loads(pathlib.Path(sys.argv[1]).read_text())
script = (here.parent / "thespade-milestone.js").read_text()
old = "evidence: null }, args || {})"
assert script.count(old) == 1
script = script.replace(old, "evidence: null }, " + json.dumps(items, ensure_ascii=False, indent=1) + ", args || {})")
script = script.replace("name: 'thespade-milestone'", "name: 'thespade-" + items["milestone"].lower() + "'", 1)
print(script)
