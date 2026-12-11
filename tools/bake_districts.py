"""Bake the offline outer district tiles from the Web game's ODbL district tiles.

萬華 outside the hand-built core, and the districts the Web added next to it
(v24.33: 中正區 and 大同區; v24.34: 大安區 and 中山區; v24.35: 松山區 and 信義區;
v24.36: 士林區 and 內湖區, with 陽明山 and 社子島; v24.37: 文山區, 南港區 and
北投區, the last three of Taipei's twelve).
A tile keeps the buildings whose centre lies in one of those districts and the
road, park and wood pieces whose middle does, and the pieces of 松山機場 (its
lawns, paving and runway paint, v24.35) that lie on it.

Each bake only appends, as the Web's `expand.mjs` does. The first bake cut a
box out of 萬華 (`FIRST_BOX`): everything it took is taken again first and in
the same order. Then what the box had cut off (萬華's north tip by 西門, its
south and east edges) and 中正 and 大同, exactly as the bake of v24.33 read
them (its world, `BOUNDS_33`). Then 大安 and 中山 (`BOUNDS_34`), then 松山 and
信義 (`BOUNDS_35`), then 士林 and 內湖 (`BOUNDS_36`), then 文山, 南港 and 北投.
So every tile starts with exactly what it had: the street supplies, posts and
caches the game derives from them stay where they were. The woods and the
airfield come after a tile's buildings, roads and parks, in fields of their own;
the woods of the last bake's districts after those of the districts before.
A tile can hold only woods: the Web made 181 of them for 陽明山's deep hills
(v24.36) and 253 more for the hills of 文山, 南港 and 北投 (v24.37).

Writes the tiles and, next to them, the district boundaries (`district-rings.json`).
"""
import argparse
import json
import math
import subprocess
from collections import defaultdict
from pathlib import Path

SOURCE = "b9b0a2736642b37dd45925a4719dfef08b8f36b4"
PREFIX = "public/data/district/"
SIZE = 200
# The districts baked, in the Web index's order, with their English names.
DISTRICTS = {"萬華區": "Wanhua", "中正區": "Zhongzheng", "大同區": "Datong",
             "大安區": "Da'an", "中山區": "Zhongshan", "松山區": "Songshan", "信義區": "Xinyi",
             "士林區": "Shilin", "內湖區": "Neihu", "文山區": "Wenshan", "南港區": "Nangang",
             "北投區": "Beitou"}
# The districts each bake added, in order (the first is 萬華 outside FIRST_BOX).
ADDED = (("萬華區", "中正區", "大同區"), ("大安區", "中山區"), ("松山區", "信義區"), ("士林區", "內湖區"),
         ("文山區", "南港區", "北投區"))
# The world: every chosen ring, out to whole tiles. Mirrors `districts::MIN` / `MAX`.
BOUNDS = (-4800, -18800, 16600, 9000)
# The world of each bake before (v24.33: 萬華, 中正, 大同; v24.34: and 大安, 中山; v24.35: and 松山,
# 信義; v24.36: and 士林, 內湖): the tiles it read.
BOUNDS_33 = (-2000, -4400, 3600, 3600)
BOUNDS_34 = (-2000, -5800, 6800, 3800)
BOUNDS_35 = (-2000, -5800, 9000, 3800)
BOUNDS_36 = (-4800, -17200, 12800, 3800)
# What an airfield's pieces are, in the tiles' `a` field.
AIR = ("lawn", "paved", "marks")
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
    by_name = dict(zip(names, rings))
    for r in (by_name[n] for n in ADDED[0]):
        assert all(inside(p, BOUNDS_33) for p in r), "a v24.33 district leaves BOUNDS_33"
    for r in (by_name[n] for n in ADDED[1]):
        assert all(inside(p, BOUNDS_34) for p in r), "a v24.34 district leaves BOUNDS_34"
    for r in (by_name[n] for n in ADDED[2]):
        assert all(inside(p, BOUNDS_35) for p in r), "a v24.35 district leaves BOUNDS_35"
    for r in (by_name[n] for n in ADDED[3]):
        assert all(inside(p, BOUNDS_36) for p in r), "a v24.36 district leaves BOUNDS_36"

    def within(added):
        chosen = [by_name[n] for n in added]
        return lambda p: any(footprint(p, r) for r in chosen)

    def first(k):
        x, z = (int(v) for v in k.split("_"))
        return FIRST_KEYS[0][0] <= x <= FIRST_KEYS[0][1] and FIRST_KEYS[1][0] <= z <= FIRST_KEYS[1][1]

    # Read neighbouring owners too: the source assigns whole ways to tiles.
    def read(k, box):
        return (box[0] - SIZE <= int(k.split("_")[0]) * SIZE <= box[2]
                and box[1] - SIZE <= int(k.split("_")[1]) * SIZE <= box[3])
    keys = [k for k in index["tiles"] if read(k, BOUNDS)]
    # One `cat-file` for all of them: the paths no longer fit on a Windows command line.
    wanted = sorted(keys)
    out = subprocess.run(["git", "-C", repo, "cat-file", "--batch"], check=True, capture_output=True,
                         input="".join(f"{SOURCE}:{PREFIX}{k}.json\n" for k in wanted).encode()).stdout
    sources, at = {}, 0
    for k in wanted:
        head = out.index(b"\n", at)
        _, kind, size = out[at:head].split()
        assert kind == b"blob", k
        sources[k] = json.loads(out[head + 1:head + 1 + int(size)])
        at = head + 2 + int(size)

    tiles = defaultdict(lambda: {"b": [], "r": [], "p": [], "w": [], "a": []})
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
    # Then each later bake's districts, appended: the v24.33 one over the tiles it read.
    for added, box in zip(ADDED, (BOUNDS_33, BOUNDS_34, BOUNDS_35, BOUNDS_36, BOUNDS)):
        keep = within(added)
        for k in sorted(k for k in sources if read(k, box)):
            data = sources[k]
            for b in data["b"]:
                building(b, lambda p: keep(centre(p)))
            for r in data["r"]:
                for a, b in zip(r["p"], r["p"][1:]):
                    road(a, b, r["t"], r.get("n", ""), keep)

    xs = sorted(set(bx + [CORE[0], CORE[2]]))
    zs = sorted(set(bz + [CORE[1], CORE[3]]))
    # The first bake drew every park piece in its box; outside it only the districts'. A tile is
    # cut in two by the core's seams, and its halves can lie in districts of different bakes: each
    # bake's pieces are appended after the last one's.
    def first_parks(mid):
        return inside(mid, FIRST_BOX) or within(ADDED[0])(mid)

    def cut(poly, keep):
        """The pieces of a polygon in each cell between the core and tile seams, by cell."""
        border = [min(p[0] for p in poly), min(p[1] for p in poly),
                  max(p[0] for p in poly), max(p[1] for p in poly)]
        for x, x1 in zip(xs, xs[1:]):
            if border[2] <= x or border[0] >= x1:
                continue
            for z, z1 in zip(zs, zs[1:]):
                mid = ((x + x1) / 2, (z + z1) / 2)
                if inside(mid, CORE) or border[3] <= z or border[1] >= z1 or not keep(mid):
                    continue
                p = clip(clip(clip(clip(poly, 0, x, 1), 0, x1, -1), 1, z, 1), 1, z1, -1)
                if len(set(p)) >= 3:
                    yield tile(mid), p
    passes = [first_parks]
    for added in ADDED[1:]:
        passes.append(lambda mid, done=tuple(passes), keep=within(added):
                      not any(f(mid) for f in done) and keep(mid))
    for keep in passes:
        for park in index["park"]:
            if len(park["p"]) >= 3:
                # Only the owning tile draws a piece.
                for k, p in cut(park["p"], keep):
                    tiles[k]["p"].append(p)
    # The woods (v24.35; cut into the source tiles since v24.36): a piece whose middle is in one
    # of the districts, in the order of the source tiles. Those of the districts up to v24.36 in
    # one pass, as the bake of v24.36 took them; then the last bake's.
    for kept in (within([n for added in ADDED[:-1] for n in added]), within(ADDED[-1])):
        for k in sorted(sources):
            for w in sources[k].get("w", []):
                w = [point(v) for v in w]
                if len(set(w)) >= 3 and kept(centre(w)) and not inside(centre(w), CORE):
                    tiles[tile(centre(w))]["w"].append(w)
    # 松山機場: its lawns, what is paved and the runway's paint, whole, wherever it lies.
    for kind, name in enumerate(AIR):
        for poly in index["air"][name]:
            if len(poly) >= 3:
                for k, p in cut([point(v) for v in poly], lambda mid: True):
                    tiles[k]["a"].append([kind, p])
    output = [[x, z, d["b"], d["r"], d["p"], d["w"], d["a"]] for (x, z), d in sorted(tiles.items())]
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
