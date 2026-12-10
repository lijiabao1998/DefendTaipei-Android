"""Bake the offline outer district tiles from the Web game's ODbL district tiles.

萬華 outside the hand-built core, and the districts the Web added next to it
(v24.33: 中正區 and 大同區). A tile keeps the buildings whose centre lies in one
of those districts and the road and park pieces whose middle does.

The first bake only cut a box out of 萬華 (`FIRST_BOX`). Everything it took is
taken again first and in the same order, so every one of its tiles starts with
exactly what it had: the street supplies, posts and caches the game derives
from them stay where they were. What the box had cut off (萬華's north tip by
西門, its south and east edges) and the new districts come after.

Writes the tiles and, next to them, the district boundaries (`district-rings.json`).
"""
import argparse
import io
import json
import math
import subprocess
import tarfile
from collections import defaultdict
from pathlib import Path

SOURCE = "b9b0a2736642b37dd45925a4719dfef08b8f36b4"
PREFIX = "public/data/district/"
SIZE = 200
# The districts baked, in the Web index's order, with their English names.
DISTRICTS = {"萬華區": "Wanhua", "中正區": "Zhongzheng", "大同區": "Datong"}
# The world: every chosen ring, out to whole tiles. Mirrors `districts::MIN` / `MAX`.
BOUNDS = (-2000, -4400, 3600, 3600)
# The first bake's box and the source tiles it read (x -11..4, z -5..15).
FIRST_BOX = (-1800, -600, 600, 2800)
FIRST_KEYS = ((-11, 4), (-5, 15))
CORE = (-555, -497, 555, 497)
MARKET = (-40, 610)


def inside(p, box):
    return box[0] <= p[0] <= box[2] and box[1] <= p[1] <= box[3]


def footprint(p, ring):
    x, y = p
    odd = False
    for (a, b), (c, d) in zip(ring, ring[1:] + ring[:1]):
        if (b > y) != (d > y) and x < (c - a) * (y - b) / (d - b) + a:
            odd = not odd
    return odd


def tile(p):
    return math.floor(p[0] / SIZE), math.floor(p[1] / SIZE)


def point(p):
    return tuple(round(v, 1) for v in p)


def clip(poly, axis, limit, sign):
    out = []
    for a, b in zip(poly[-1:] + poly[:-1], poly):
        ai = (a[axis] - limit) * sign >= 0
        bi = (b[axis] - limit) * sign >= 0
        if ai != bi:
            t = (limit - a[axis]) / (b[axis] - a[axis])
            out.append(point((a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1]))))
        if bi:
            out.append(point(b))
    return out


def main(repo, dest):
    def git(*args):
        return subprocess.check_output(["git", "-C", repo, *args])
    index = json.loads(git("show", SOURCE + ":" + PREFIX + "index.json"))
    assert index["T"] == SIZE
    rings = [r for n, r in zip(index["districts"], index["boundary"]) if n in DISTRICTS]
    names = [n for n in index["districts"] if n in DISTRICTS]
    assert names == list(DISTRICTS), names
    for r in rings:
        assert all(inside(p, BOUNDS) for p in r), "a district leaves BOUNDS"

    def in_city(p):
        return any(footprint(p, r) for r in rings)

    def first(k):
        x, z = (int(v) for v in k.split("_"))
        return FIRST_KEYS[0][0] <= x <= FIRST_KEYS[0][1] and FIRST_KEYS[1][0] <= z <= FIRST_KEYS[1][1]

    # Read neighbouring owners too: the source assigns whole ways to tiles.
    keys = [k for k in index["tiles"]
            if BOUNDS[0] - SIZE <= int(k.split("_")[0]) * SIZE <= BOUNDS[2]
            and BOUNDS[1] - SIZE <= int(k.split("_")[1]) * SIZE <= BOUNDS[3]]
    archive = git("archive", SOURCE, *(PREFIX + k + ".json" for k in sorted(keys)))
    sources = {}
    pack = tarfile.open(fileobj=io.BytesIO(archive))
    for member in pack:
        if member.isfile():
            sources[member.name[len(PREFIX):-len(".json")]] = json.load(pack.extractfile(member))

    tiles = defaultdict(lambda: {"b": [], "r": [], "p": []})
    unique_roads, unique_buildings = set(), set()
    bx = list(range(BOUNDS[0], BOUNDS[2] + 1, SIZE))
    bz = list(range(BOUNDS[1], BOUNDS[3] + 1, SIZE))

    def road(a, b, kind, name, keep):
        if a == b:
            return
        ts = {0, 1}
        for i, bounds in enumerate(([*bx, CORE[0], CORE[2]], [*bz, CORE[1], CORE[3]])):
            if a[i] != b[i]:
                ts.update(t for v in bounds if 0 < (t := (v - a[i]) / (b[i] - a[i])) < 1)
        ts = sorted(ts)

        def at(t):
            return point((a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t))
        for s, t in zip(ts, ts[1:]):
            mid, u, v = at((s + t) / 2), at(s), at(t)
            if u == v or inside(mid, CORE) or not keep(mid):
                continue
            key = (min(u, v), max(u, v))
            if key not in unique_roads:
                unique_roads.add(key)
                tiles[tile(mid)]["r"].append([u, v, kind, name])

    def building(b, keep):
        p = [point(v) for v in b["p"]]
        if p and p[-1] == p[0]:
            p.pop()
        if len(p) < 3 or any(inside(v, CORE) for v in p) or not keep(p):
            return
        key = tuple(sorted(p))
        if key in unique_buildings or any(footprint((MARKET[0] + dx, MARKET[1] + dz), p)
                                          for dx in (-4, 0, 4) for dz in (-4, 0, 4)):
            return
        unique_buildings.add(key)
        center = tuple(sum(v[i] for v in p) / len(p) for i in (0, 1))
        tiles[tile(center)]["b"].append([min(24, max(1, b.get("l", 3))), p])

    def centre(p):
        return tuple(sum(v[i] for v in p) / len(p) for i in (0, 1))

    # Pass 1: the first bake, unchanged (its box, its source tiles, its order).
    for k in sorted(k for k in sources if first(k)):
        data = sources[k]
        for b in data["b"]:
            building(b, lambda p: all(inside(v, FIRST_BOX) for v in p))
        for r in data["r"]:
            for a, b in zip(r["p"], r["p"][1:]):
                road(a, b, r["t"], r.get("n", ""), lambda m: inside(m, FIRST_BOX))
    first_counts = {k: (len(t["b"]), len(t["r"])) for k, t in tiles.items()}
    # Pass 2: the rest of the chosen districts, appended.
    for k in sorted(sources):
        data = sources[k]
        for b in data["b"]:
            building(b, lambda p: in_city(centre(p)))
        for r in data["r"]:
            for a, b in zip(r["p"], r["p"][1:]):
                road(a, b, r["t"], r.get("n", ""), in_city)

    xs = sorted(set(bx + [CORE[0], CORE[2]]))
    zs = sorted(set(bz + [CORE[1], CORE[3]]))
    for park in index["park"]:
        poly = park["p"]
        if len(poly) < 3:
            continue
        border = [min(p[0] for p in poly), min(p[1] for p in poly),
                  max(p[0] for p in poly), max(p[1] for p in poly)]
        # Split polygons at the core and tile seams. Only the owning tile draws them.
        for x, x1 in zip(xs, xs[1:]):
            if border[2] <= x or border[0] >= x1:
                continue
            for z, z1 in zip(zs, zs[1:]):
                mid = ((x + x1) / 2, (z + z1) / 2)
                if inside(mid, CORE) or border[3] <= z or border[1] >= z1:
                    continue
                # The first bake drew every park piece in its box; outside it only the districts'.
                if not inside(mid, FIRST_BOX) and not in_city(mid):
                    continue
                p = clip(clip(clip(clip(poly, 0, x, 1), 0, x1, -1), 1, z, 1), 1, z1, -1)
                if len(set(p)) >= 3:
                    tiles[tile(mid)]["p"].append(p)
    output = [[x, z, d["b"], d["r"], d["p"]] for (x, z), d in sorted(tiles.items())]
    dest.write_text(json.dumps(output, ensure_ascii=False, separators=(",", ":")) + "\n",
                    encoding="utf-8", newline="\n")
    rings_out = [{"zh": n, "en": DISTRICTS[n], "ring": [point(p) for p in r]}
                 for n, r in zip(names, rings)]
    (dest.parent / "district-rings.json").write_text(
        json.dumps(rings_out, ensure_ascii=False, separators=(",", ":")) + "\n",
        encoding="utf-8", newline="\n")
    print(len(output), "tiles;", len(unique_buildings), "buildings;", len(unique_roads),
          "road segments;", len(first_counts), "tiles from the first bake")


if __name__ == "__main__":
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("web_checkout")
    args.add_argument("output", type=Path)
    paths = args.parse_args()
    main(paths.web_checkout, paths.output)
