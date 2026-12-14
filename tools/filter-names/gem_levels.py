"""Reads PoB's Gems.lua (argv[1]) and Skills/*.lua (argv[2:]) and prints
"gem name<TAB>level required at gem level 1" for every gem."""
import re
import sys

req = {}
for path in sys.argv[2:]:
    skill = None
    for line in open(path, encoding="utf-8"):
        m = re.match(r'^skills\["([^"]+)"\] = \{', line)
        if m:
            skill = m.group(1)
            continue
        if skill and re.match(r'^\s*\[1\] = \{', line):
            r = re.search(r'levelRequirement = (\d+)', line)
            if r and skill not in req:
                req[skill] = int(r.group(1))
            skill = None

name = effect = None
for line in open(sys.argv[1], encoding="utf-8"):
    m = re.match(r'^\t\tname = "(.*)",', line)
    if m:
        name = m.group(1)
        continue
    m = re.match(r'^\t\tgrantedEffectId = "(.*)",', line)
    if m and name:
        if m.group(1) in req:
            print(f"{name}\t{req[m.group(1)]}")
        name = None
