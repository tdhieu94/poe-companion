#!/usr/bin/env bash
# Regenerates the item and gem base type lists the loot filter may name.
# A name the game does not know makes the whole filter fail to load.
set -euo pipefail
REF=${1:-master}
SRC=https://raw.githubusercontent.com/PathOfBuildingCommunity/PathOfBuilding/$REF/src/Data
OUT=$(cd "$(dirname "$0")/../../crates/build-guide/data" && pwd)
tmp=$(mktemp -d)
for f in amulet axe belt body boots bow claw dagger fishing flask gloves graft helmet jewel mace quiver ring shield staff sword tincture wand; do
  curl -sf "$SRC/Bases/$f.lua" >> "$tmp/bases.lua"
done
# PoB splits some bases by defence type: "Two-Toned Boots (Armour/Evasion)".
sed -n 's/^itemBases\["\(.*\)"\] = {.*/\1/p' "$tmp/bases.lua" | sed 's/ ([^)]*)$//' | sort -u > "$OUT/item-bases.txt"
curl -sf "$SRC/Gems.lua" | python3 "$(dirname "$0")/gems.py" | sort -u > "$OUT/gem-bases.tsv"
wc -l "$OUT/item-bases.txt" "$OUT/gem-bases.tsv"
