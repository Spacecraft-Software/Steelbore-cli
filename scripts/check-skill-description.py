#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
# SPDX-License-Identifier: GPL-3.0-or-later
"""Fails when SKILL.md's description exceeds 1000 rendered characters (§5.6).

Measures the description as a loader renders it: a folded scalar's lines
joined by single spaces. The block runs through blank lines, which keep a
paragraph break in a folded scalar, up to the next top-level key.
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
rendered = " ".join(l for l in lines if l)
print(f"description: {len(rendered)} characters")
if len(rendered) > CAP:
    sys.exit(f"::error::SKILL.md description exceeds {CAP} characters")
