"""Reads PoB's Data/Gems.lua on stdin, prints "PoB gem name<TAB>in-game base type".

Transfigured gems ("Arc of Surging") share the base type of their original
gem in game; support gems are named "<name> Support" in game.
"""
import re
import sys

text = sys.stdin.read()
entries = []
for block in re.split(r'\n\t\["Metadata/', text)[1:]:
    def field(k):
        m = re.search(r'\n\t\t' + k + r' = "([^"]*)"', block)
        return m.group(1) if m else None
    name, game_id, variant, base = field("name"), field("gameId"), field("variantId"), field("baseTypeName")
    if name and game_id:
        entries.append((name, game_id, variant or "", base))

original = {}
for name, game_id, variant, base in entries:
    if base and "Alt" not in variant:
        original.setdefault(game_id, base)
for name, game_id, variant, base in sorted(set(entries)):
    if base:
        game = original.get(game_id, base)
    else:
        game = name if name.endswith(" Support") else name + " Support"
    print(f"{name}\t{game}")
