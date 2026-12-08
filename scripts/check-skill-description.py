#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Fails when SKILL.md's description exceeds 1000 rendered characters (§5.6).

Measures the description as a loader renders it: a folded scalar's lines
joined by single spaces, and each blank line kept as a newline. The block
runs through blank lines up to the next top-level key.
CI and contributors run this same file.
"""
import re
import sys

CAP = 1000

text = open("SKILL.md", encoding="utf-8").read()
front = text.split("---", 2)[1]
m = re.search(r"^description: >-\n((?:(?:  .*)?\n)+)", front, re.M)
if not m:
    sys.exit("::error::SKILL.md has no folded `description: >-`")
lines = [l.strip() for l in m.group(1).splitlines()]
# Fold as YAML does: a break between two text lines becomes a space; a run
# of n blank lines becomes n newlines and swallows the break before it.
# Leading blank lines are kept as newlines; `>-` strips trailing ones.
parts = []
blanks = 0
for line in lines:
    if not line:
        blanks += 1
        continue
    if parts:
        parts.append("\n" * blanks if blanks else " ")
    elif blanks:
        parts.append("\n" * blanks)
    parts.append(line)
    blanks = 0
rendered = "".join(parts)
print(f"description: {len(rendered)} characters")
if len(rendered) > CAP:
    sys.exit(f"::error::SKILL.md description exceeds {CAP} characters")
