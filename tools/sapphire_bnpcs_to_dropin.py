#!/usr/bin/env python3
"""Convert a Sapphire bnpc spawn file into a Kawari dropin.

Usage:
    python3 tools/sapphire_bnpcs_to_dropin.py <sapphire data/bnpcs/<zone>/<zone>.json> <lgb path> <output.json>

Example:
    python3 tools/sapphire_bnpcs_to_dropin.py s1f1.json bg/ffxiv/sea_s1/fld/s1f1/level/planmap.lgb \
        resources/dropins/s1f1_planmap.json

Only the normal field mob layers (LVD_BNPC_*) are converted. FATE, quest and
guild leve layers are skipped because they need their own logic to spawn.
"""

import json
import sys
from collections import Counter, defaultdict

LAYER_PREFIXES = ("LVD_BNPC_",)

# Sapphire's linkData is empty for field mobs, keep the values we already used.
DEFAULT_MAX_LINKS = 4
DEFAULT_LINK_RANGE = 20


def convert(sapphire, appends):
    # Some entries have level 0, use the most common level of the same mob instead.
    levels = defaultdict(Counter)
    for layer_name, layer in sapphire.items():
        if not layer_name.startswith(LAYER_PREFIXES):
            continue
        for bnpc in layer["bnpcs"].values():
            info = bnpc["baseInfo"]
            if info["level"] > 0:
                levels[info["nameId"]][info["level"]] += 1

    layers = []
    for layer_name in sorted(sapphire):
        if not layer_name.startswith(LAYER_PREFIXES):
            continue
        objects = []
        for bnpc in sorted(
            sapphire[layer_name]["bnpcs"].values(),
            key=lambda b: b["baseInfo"]["instanceId"],
        ):
            info = bnpc["baseInfo"]
            link = bnpc.get("linkData", {})
            pop = bnpc.get("popInfo", {})
            level = info["level"]
            if level == 0:
                common = levels[info["nameId"]].most_common(1)
                level = common[0][0] if common else 1
            x, y, z = info["position"]
            objects.append(
                {
                    "data": {
                        "base_id": info["baseId"],
                        "gimmick_id": 0,
                        # activeType 1 = passive, anything else attacks on sight.
                        "hostile": info["activeType"] != 1,
                        "hp": None,
                        "level": level,
                        "link_family": link.get("linkFamily", 0),
                        "link_range": link.get("linkRange") or DEFAULT_LINK_RANGE,
                        "max_links": link.get("linkCountLimit") or DEFAULT_MAX_LINKS,
                        "name_id": info["nameId"],
                        "nonpop": pop.get("nonpop", 0) != 0,
                        "type": "battle_npc",
                    },
                    "layout_id": info["instanceId"],
                    "position": {"x": x, "y": y, "z": z},
                    "rotation": info["rotation"],
                }
            )
        if objects:
            layers.append({"name": layer_name, "objects": objects})

    return {"appends": appends, "layers": layers}


def main():
    if len(sys.argv) != 4:
        print(__doc__)
        sys.exit(1)
    with open(sys.argv[1], encoding="utf-8") as f:
        sapphire = json.load(f)
    dropin = convert(sapphire, sys.argv[2])
    with open(sys.argv[3], "w", encoding="utf-8", newline="\n") as f:
        json.dump(dropin, f, indent=4)
        f.write("\n")

    mobs = [o["data"] for l in dropin["layers"] for o in l["objects"]]
    hostile = sum(1 for m in mobs if m["hostile"])
    print(
        f"{sys.argv[3]}: {len(mobs)} mobs, {len({m['name_id'] for m in mobs})} types, "
        f"{hostile} aggressive, {len(mobs) - hostile} passive"
    )


if __name__ == "__main__":
    main()
