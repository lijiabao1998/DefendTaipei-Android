# Native district parity: 中正區, 大同區, 大安區 and 中山區

Reference: Web **v24.33.0**, [`4437c614`](https://github.com/lijiabao1998/defendtaipei/commit/4437c6149937f8d0cfb00fd838cfa64ecca824a2) (the map reaches past 萬華: 中正 and 大同), and **v24.34.0**, [`2aae63a9`](https://github.com/lijiabao1998/defendtaipei/commit/2aae63a962c6a58b5057877c5ac7425a0d40c080) (further east and north: 大安 and 中山). The data is read from the Web at v24.42.0 ([`b9b0a273`](https://github.com/lijiabao1998/defendtaipei/tree/b9b0a2736642b37dd45925a4719dfef08b8f36b4/public/data/district)), like the rest of the native game. Web sources: `scripts/expand.mjs`, `SECTORS`, `inExtra` / `areaSet`, `sectorOf`, `libN` and the HUD line in `src/core/main.ts`, and `drawOver` in `src/map/map.ts`.

These are four of the Web's eleven added districts. The others (信義, 松山, 內湖, 南港, 士林, 北投, 文山, v24.35–v24.37) come later, two at a time.

## The map

`tools/bake_districts.py` reads the Web's district index and its 200 m tiles and writes two files:

- `assets/data/taipei-districts.json`: the tiles outside the hand-built core: buildings (floors and footprint), roads (ends, kind, name) and parks. 1,174 tiles, 42,971 buildings, 100,920 road pieces (10.7 MB). With 中正 and 大同 it was 504 tiles, 19,488 buildings and 4.5 MB; before them, 154 tiles and 1.3 MB.
- `assets/data/district-rings.json`: the boundaries of 萬華區, 中正區, 大同區, 大安區 and 中山區, as the Web's index has them.

A tile keeps the buildings whose centre is in one of the five districts, and the road and park pieces whose middle is. Every bake only appends, as the Web's `expand.mjs` does (never recompute a tile):

1. The first bake cut a box out of 萬華 (x −1800…600, z −600…2800). Its pieces are taken again first, from the same source tiles and in the same order.
2. Then what that box had cut off (萬華's north tip between 西門 and 北門, its east, south and west edges) and 中正 and 大同, from the source tiles the v24.33 bake read (`BOUNDS_33`).
3. Then 大安 and 中山.

So each tile starts with exactly what it had in the bake before: of 中正's and 大同's tiles along the new boundaries, 50 got more buildings, 58 more roads and 21 more parks, all after their own. Park pieces are appended per bake too: a tile cut in two by the core's seam lines can have one half in 中正 and the other in 中山.

The world is now x −2000…6800, z −5800…3800 (`districts::MIN` / `MAX`). Tiles stream in round the player as before; the fog hides the edge.

## The areas

`sectors::SECTORS` has 50 areas. The first 15 are 萬華's, the campaign (`NSEC`). Then, in the Web's order:

| District | Areas |
|---|---|
| 中正區 | 台北車站, 博愛特區, 華山, 東門, 南門, 植物園, 古亭, 廈門街, 水源 |
| 大同區 | 北門, 後車站, 大稻埕, 雙連, 民權西路, 大橋頭, 大龍峒 |
| 大安區 | 永康街, 大安森林公園, 師大路, 溫州街, 光華, 東區, 敦南, 復興南路, 通化街, 六張犁 |
| 中山區 | 條通, 晴光, 松江路, 行天宮, 遼寧街, 民生東路, 濱江, 大直, 劍南 |

- **Which area a place is in.** In any of the four added districts (outside the core), the nearest of their 35 anchors (`in_extra`). This is the Web's second set of areas (`areaSet` 1: the districts of v24.33 to v24.36), so a corner of 中正 can be 永康街's, as on the Web. Anywhere else, the nearest of 萬華's 15, as before: no point of 萬華 ever belongs to a new area.
- **Guards and supplies.** Each new area gets five posts and a neighbourhood supply box, found the same way as 萬華's nine outer areas, with one rule more for the added districts: an area's garrison stands in its own district, on that district's streets (a road is in the district its middle is in, as the bake has it), on a tile with enough of them. 雙連's anchor is by 中山北路, the line between 大同 and 中山; the 中山 streets across it are 雙連's land, but its guards stay on the 大同 side. This is the Web's rule for the areas of v24.37 (they take their own district's land only). Their ids come after the others' (100125–100219), so the older areas keep theirs. Every tile also gets up to three street crates, as before.
- **Taking one back** works as in 萬華: kill its guards and the neighbours come out, with the title, the gift and the dawn supplies. The war level and the dawn supplies count every area taken back, as the Web's `liberated.size` does.
- **An outer area is its garrison.** As in the Web's `checkSectors`, only an outer area's own five posts count for it. The hand-built map reaches past the core box into 中正 east of 中華路: one of its patrols (id 62) starts in 博愛特區 and counts for no area. The streets of the hand-built map there (and its tip in 大同 by 北門) carry the banners and flags of 博愛特區, 植物園 and 北門. No street of the hand-built map is in 大安 or 中山.
- **Not part of the campaign.** The act-4 reports at 5 and 10 areas and the ending count only 萬華's fifteen (the Web's `libN`). The HUD shows `已奪回街區 3 / 15（外區 1）` (`Reclaimed 3 / 15 (+1 beyond)`), as the Web does.

## The paper map

- The grid is 880 × 960 cells of 10 m, the whole world. A cell keeps the id it had in a save: each grid the map has had (the core's, 萬華's, the v24.33 one of 560 × 800) keeps numbering its own cells, and only the cells outside all of them take new ids (from 2²¹). An old save's explored streets stay where they were.
- The five districts' boundaries are drawn dashed over the fog, and each district's name large and faint across it (`drawOver`).
- Which areas are held was a 32-bit mask; it is now a list (the Web ends with 133 areas).
- The UI font subset also covers the new street names and the new areas' and districts' names (`tools/subset_ui_font.py`, 66 more characters).
- The Web now fetches the paper map's footprints when the map is first opened. Here the map draws from the tiles the street already loaded, and only the tiles near explored cells, so there is nothing to put off.

## Saves

- `campaign.reclaimed` may now hold any of the 50 areas' names; a save with a name that is not an area is still refused.
- Posts, supply boxes and street crates keep their ids. Those of the first bake also keep their places (`the_first_bakes_posts_caches_and_supplies_stay_where_they_were`, against `game/tests/fixtures/outer-layout-wanhua.json`).
- 中正's and 大同's 80 posts and 16 supply boxes keep their places too (`zhongzheng_and_datong_keep_their_guards_and_crates`, against `game/tests/fixtures/outer-layout-zhongzheng-datong.json`, written by the build before this one). Without the rule above, 雙連's and 民權西路's would have moved onto the new streets beside them. Their street crates keep theirs, except in two tiles on the new boundaries where a building of 大安 or 中山 now stands on one (east of 華山 and by 水源): those two tiles' five crates are placed again.
- **Continuing out past the hand-built map.** The loading screen after Continue waits until the streets near the survivor are on screen: the hand-built map's chunks, and the outer tiles within the same 60 m (`district_view::near_counts`). A test walks the whole map every 50 m to check there is always something to wait for.

## Cost

Six boots each of a debug build on the development laptop (Windows, real GPU), to the end of the loading screen, taking turns with the build before (中正 and 大同, `ad250aa`):

| | 中正 + 大同 | + 大安 + 中山 |
|---|---|---|
| Reading and placing the district tiles | 177 ms | 385 ms |
| Whole boot (median; single boots range 4.3–5.4 s) | 4.7 s | 5.0 s |
| Private memory at the end of loading | about 1,426 MB | about 1,488 MB |
| Peak working set | about 1,965 MB | about 2,020 MB |

So about 0.2 s more boot and about 60 MB more memory; 中正 and 大同 had cost 0.12 s and 36 MB. The loading bar's districts step went from 3.6% to 8.1% of the bar (`boot::PARTS`, re-timed from the same boots). The tiles file is compiled into the game, 6.2 MB more of it than before.

On real-GPU captures at 永康街, 東區, 行天宮 and 濱江 the streets load and draw as in 萬華's outer areas: the see-through circle round the survivor among 東區's towers, an area's guards on watch round its supply box at 濱江.

## Not in this step

- **The rivers.** The Web draws 淡水河 west of 萬華 and 大同 and 新店溪 south of 中正 as water, and from v24.34 基隆河 through the middle of 中山, with walled banks open under the bridges, so it can only be crossed on a bridge. The native game has no water yet: the riverbeds are open ground without buildings. The three rivers are one step of their own.
- **The metro.** The Web's 33 stations belong to its metro, which the native game does not have. Its move of the off-map spaces (station interiors, upstairs floors) out to 20 km does not apply either: native upstairs floors are at their real height over the street.
- **The city edge.** The Web keeps the player inside the boundary from v24.34. Here the player is held to the world box only.
- **Doors and rooms.** As in 萬華's outer tiles, the new buildings are solid blocks: you walk round them, not into them.
- **The hillsides.** The Web leaves 大安's south-east and 中山's north empty too (no terrain, no trees).
- **The skyline and the posts.** The Web's hand-built landmarks in these districts are only street labels; its skyline, 台北101 and the other landmarks, and the camp/HQ/depot/radar posts (v24.43–v24.46) are a later step.
