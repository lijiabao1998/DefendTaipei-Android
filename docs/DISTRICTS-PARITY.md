# Native district parity: 中正區, 大同區, 大安區, 中山區, 松山區, 信義區, 士林區 and 內湖區

Reference: Web **v24.33.0**, [`4437c614`](https://github.com/lijiabao1998/defendtaipei/commit/4437c6149937f8d0cfb00fd838cfa64ecca824a2) (the map reaches past 萬華: 中正 and 大同), and **v24.34.0**, [`2aae63a9`](https://github.com/lijiabao1998/defendtaipei/commit/2aae63a962c6a58b5057877c5ac7425a0d40c080) (further east and north: 大安 and 中山), and **v24.35.0**, [`006056ba`](https://github.com/lijiabao1998/defendtaipei/commit/006056ba) (east to 松山 and 信義: 松山機場, the woods of the hillsides), and **v24.36.0**, [`f227e837`](https://github.com/lijiabao1998/defendtaipei/commit/f227e8377223bb3e65741a25bf06d9c8b9da9e51) (north and north-east to 士林 and 內湖: 陽明山, 社子島, the hills of 內湖). The data is read from the Web at v24.42.0 ([`b9b0a273`](https://github.com/lijiabao1998/defendtaipei/tree/b9b0a2736642b37dd45925a4719dfef08b8f36b4/public/data/district)), like the rest of the native game. Web sources: `scripts/expand.mjs`, `SECTORS`, `inExtra` / `areaSet`, `sectorOf`, `libN` and the HUD line in `src/core/main.ts`, and `drawOver` in `src/map/map.ts`.

These are eight of the Web's eleven added districts. The others (文山, 南港, 北投, v24.37) come later.

## The map

`tools/bake_districts.py` reads the Web's district index and its 200 m tiles and writes two files:

- `assets/data/taipei-districts.json`: the tiles outside the hand-built core: buildings (floors and footprint), roads (ends, kind, name), parks, woods and 松山機場's pieces. 4,022 tiles, 94,828 buildings, 231,587 road pieces (23.6 MB). With 松山 and 信義 it was 1,666 tiles, 58,785 buildings and 14.5 MB; with 大安 and 中山, 1,174 tiles, 42,971 buildings and 10.7 MB; with 中正 and 大同, 504 tiles and 4.5 MB; before them, 154 tiles and 1.3 MB.
- `assets/data/district-rings.json`: the boundaries of 萬華區, 中正區, 大同區, 大安區, 中山區, 松山區, 信義區, 士林區 and 內湖區, as the Web's index has them (士林's alone is 488 points: a point is tested against a ring only inside its box).

A tile keeps the buildings whose centre is in one of the nine districts, and the road and park pieces whose middle is. Every bake only appends, as the Web's `expand.mjs` does (never recompute a tile):

1. The first bake cut a box out of 萬華 (x −1800…600, z −600…2800). Its pieces are taken again first, from the same source tiles and in the same order.
2. Then what that box had cut off (萬華's north tip between 西門 and 北門, its east, south and west edges) and 中正 and 大同, from the source tiles the v24.33 bake read (`BOUNDS_33`).
3. Then 大安 and 中山 (`BOUNDS_34`).
4. Then 松山 and 信義 (`BOUNDS_35`).
5. Then 士林 and 內湖.

So each tile starts with exactly what it had in the bake before. Checked against the last one: of its 1,666 tiles, every one's buildings, roads and parks come first and unchanged, and its airfield pieces and woods are all still there; 27 got more buildings, 61 more roads, 18 more parks and 18 more woods after their own (on the lines 士林 and 內湖 share with 大同, 中山 and 松山). With 松山 and 信義 it had been 49, 60 and 12 of 1,174. Park pieces are appended per bake too: a tile cut in two by the core's seam lines can have one half in 中正 and the other in 中山.

Two new kinds of ground, each a field of its own at the end of a tile:

- **Woods** (v24.35, the Web's `w` of each source tile): the hillsides of 信義 (象山, 虎山 and the rest of 四獸山), and the smaller woods of 大安 and 中山 the Web planted at the same time; since v24.36, 陽明山 and the hills of 內湖 (the Web cuts its woods to its 200 m tiles since then, and makes tiles of woods alone for the hills with no street or house: 159 of them here). 2,909 pieces in 2,090 tiles (with 松山 and 信義, 566 in 333), kept whole by their middle like the parks. Their floor is grass in the Web's wood green under the parks, and their trees come from the Web's own stream for the tile (`seeded('wood:' + key)`): the same places, the same mix of park trees and shrubs, off the paths, the parks and the houses. The Web makes 260 tries a tile on a desktop and the first 110 of them on a phone; seen from straight above, 110 is a lawn with trees on it, so here it is the desktop's 260 (in the thickest tile, on 四獸山's east side, every one of them plants a tree or a shrub).
- **松山機場** (v24.35, the Web's `air`): its lawns, what is paved (the 2.6 km runway, taxiways, aprons) and the runway's paint, cut to tiles: 357 pieces in 63 tiles. Nothing is planted on it: no park tree stands on a piece of the airfield. The paving has an asphalt of its own (the Web's paving grey, fine aggregate and a few tyre streaks, none of the city streets' patched blotches, which repeat into a pattern across a runway), the paint is the streets' paint, and lights stand along the runway's and the taxiways' long lines every 30 m (glowing at night; the Web has none).

The trees are the Web's (`game/src/map/forest.rs`, after `trees.ts`): 榕樹 with a buttressed foot, three limbs, a wide flat crown and aerial roots, a few reaching the ground; 樟樹; 大王椰子 with its grey column, green crownshaft and fourteen drooping fronds; 茄苳; 欒樹, some in yellow flower; 小葉欖仁 in flat tiers; 黑板樹 in whorls; shrubs. A crown is many small lumpy clumps over a dark heart, lit on top and dark beneath, each kind built once and copied into a tile at its turn, size and tint, like the Web's one geometry per kind. The clumps are the Web's 20-sided ones, so a tile of 260 trees is about 60,000 vertices. The outer tiles' parks plant the same mix now (on their 25 m grid, from a stream of the tile's own, `park:<tile>`), and they, the woods and the airfield's lawns are grass (one texture in the Web's lawn green, tinted for each). The see-through circle round the survivor opens the canopy as it opens a building.

The world is now x −4800…12800, z −17200…3800, 17.6 by 21 km (`districts::MIN` / `MAX`; with 松山 and 信義, x −2000…9000, z −5800…3800). Tiles stream in round the player as before; the fog hides the edge.

## The areas

`sectors::SECTORS` has 95 areas. The first 15 are 萬華's, the campaign (`NSEC`). Then, in the Web's order:

| District | Areas |
|---|---|
| 中正區 | 台北車站, 博愛特區, 華山, 東門, 南門, 植物園, 古亭, 廈門街, 水源 |
| 大同區 | 北門, 後車站, 大稻埕, 雙連, 民權西路, 大橋頭, 大龍峒 |
| 大安區 | 永康街, 大安森林公園, 師大路, 溫州街, 光華, 東區, 敦南, 復興南路, 通化街, 六張犁 |
| 中山區 | 條通, 晴光, 松江路, 行天宮, 遼寧街, 民生東路, 濱江, 大直, 劍南 |
| 松山區 | 敦化北路, 小巨蛋, 八德路, 三民路, 民生社區, 松山機場, 撫遠街, 饒河街 |
| 信義區 | 國父紀念館, 信義計畫區, 世貿, 吳興街, 象山, 虎山, 永春, 虎林街, 五分埔, 福德街, 崇德街 |
| 士林區 | 士林夜市, 後港, 社子, 社子島, 士林官邸, 芝山, 蘭雅, 天母, 外雙溪, 內雙溪, 山仔后, 平等里, 菁山, 擎天崗 |
| 內湖區 | 西湖, 港墘, 內湖科學園區, 舊宗路, 潭美, 文德, 內湖路, 大湖, 葫洲, 東湖, 內溝, 碧山 |

- **Which area a place is in.** In any of the eight added districts (outside the core), the nearest of their 80 anchors (`in_extra`). This is the Web's second set of areas (`areaSet` 1: the districts of v24.33 to v24.36), so a corner of 中正 can be 永康街's, as on the Web, and a corner of 中山 by the 基隆河 can be one of 士林's or 內湖's. Anywhere else, the nearest of 萬華's 15, as before: no point of 萬華 ever belongs to a new area.
- **Guards and supplies.** Each new area gets five posts and a neighbourhood supply box, found the same way as 萬華's nine outer areas, with one rule more for the added districts: an area's garrison stands in its own district, on that district's streets (a road is in the district its middle is in, as the bake has it), on a tile with enough of them. 雙連's anchor is by 中山北路, the line between 大同 and 中山; the 中山 streets across it are 雙連's land, but its guards stay on the 大同 side. This is the Web's rule for the areas of v24.37 (they take their own district's land only). Their ids come after the others' (大安 and 中山 100125–100219, 松山 and 信義 100220–100314, 士林 and 內湖 100315–100444), so the older areas keep theirs. The rule also keeps every older post where it was though the new areas are of the same set: none of them takes an old post's spot as its own land. 陽明山's areas have few streets wide enough, so their garrisons stand a little off on the nearest mountain roads (內雙溪's about 270 m from its anchor, 平等里's 160 m, 菁山's 110 m, 擎天崗's 80 m; every other new area's within about 110 m). Every tile also gets up to three street crates, as before.
- **Taking one back** works as in 萬華: kill its guards and the neighbours come out, with the title, the gift and the dawn supplies. The war level and the dawn supplies count every area taken back, as the Web's `liberated.size` does.
- **An outer area is its garrison.** As in the Web's `checkSectors`, only an outer area's own five posts count for it. The hand-built map reaches past the core box into 中正 east of 中華路: one of its patrols (id 62) starts in 博愛特區 and counts for no area. The streets of the hand-built map there (and its tip in 大同 by 北門) carry the banners and flags of 博愛特區, 植物園 and 北門. No street of the hand-built map is in the districts after 中正 and 大同.
- **Not part of the campaign.** The act-4 reports at 5 and 10 areas and the ending count only 萬華's fifteen (the Web's `libN`). The HUD shows `已奪回街區 3 / 15（外區 1）` (`Reclaimed 3 / 15 (+1 beyond)`), as the Web does.

## The paper map

- The grid is 1,760 × 2,100 cells of 10 m, the whole world. A cell keeps the id it had in a save: each grid the map has had (the core's, 萬華's, the v24.33 one of 560 × 800, the v24.34 one of 880 × 960 from 2²¹, the v24.35 one of 1,100 × 960 from 2²²) keeps numbering its own cells, and only the cells outside all of them take new ids (from 2²³). An old save's explored streets stay where they were.
- The nine districts' boundaries are drawn dashed over the fog, and each district's name large and faint across it (`drawOver`). The names are sized to the ground as the Web paints them on its paper (84 px of 3,072 over the city's 21 km: about 570 m tall), at most the size they have close up, and left out below 8 px: on the whole city the nine names fit their districts instead of piling up over 萬華 and its neighbours. They no longer give way to the survivor's marker (they have no backing to hide it).
- The whole city on a phone is about 150 ms to draw in a debug build (`the_whole_map_shows_the_nine_districts_and_their_boundaries`).
- Which areas are held was a 32-bit mask; it is now a list (the Web ends with 133 areas).
- The UI font subset also covers the new street names and the new areas' and districts' names (`tools/subset_ui_font.py`: 66 more characters for 中正 to 中山, 32 more for 松山 and 信義, 99 more for 士林 and 內湖).
- The paper map draws the woods a little darker than the parks, and 松山機場's lawns, paving and paint in the map's own paper tones.
- The Web now fetches the paper map's footprints when the map is first opened. Here the map draws from the tiles the street already loaded, and only the tiles near explored cells, so there is nothing to put off.

## Saves

- `campaign.reclaimed` may now hold any of the 95 areas' names; a save with a name that is not an area is still refused.
- Posts, supply boxes and street crates keep their ids. Those of the first bake also keep their places (`the_first_bakes_posts_caches_and_supplies_stay_where_they_were`, against `game/tests/fixtures/outer-layout-wanhua.json`).
- 中正's and 大同's 80 posts and 16 supply boxes keep their places too (`zhongzheng_and_datong_keep_their_guards_and_crates`, against `game/tests/fixtures/outer-layout-zhongzheng-datong.json`, written by the build before this one). Without the rule above, 雙連's and 民權西路's would have moved onto the new streets beside them. Their street crates keep theirs, except in two tiles on the new boundaries where a building of 大安 or 中山 now stands on one (east of 華山 and by 水源): those two tiles' five crates are placed again.
- 大安's and 中山's (and again 中正's and 大同's) 220 posts, 44 supply boxes and 3,110 street crates all keep their places (`daan_and_zhongshan_keep_their_guards_and_crates`, against `game/tests/fixtures/outer-layout-daan-zhongshan.json`, written by `f244e26`). No new area takes a post away from an older one, and no building of 松山 or 信義 stands on an old crate.
- 松山's and 信義's (and again every older district's) 315 posts, 63 supply boxes and 4,323 street crates all keep their places (`songshan_and_xinyi_keep_their_guards_and_crates`, against `game/tests/fixtures/outer-layout-songshan-xinyi.json`, written by `e83b98b`). No building of 士林 or 內湖 stands on an old crate.
- **Continuing out past the hand-built map.** The loading screen after Continue waits until the streets near the survivor are on screen: the hand-built map's chunks, and the outer tiles within the same 60 m (`district_view::near_counts`). A test walks the whole map every 50 m to check there is always something to wait for (over 60,000 points in the nine districts; every 200 m square of the world has its ground, the woods-only tiles of 陽明山 their trees too).

## Cost

Six boots each of a debug build on the development laptop (Windows, real GPU), to the end of the loading screen, taking turns with the build before (松山 and 信義 with the trees in detail, `e83b98b`):

| | 松山 + 信義 | + 士林 + 內湖 |
|---|---|---|
| Reading and placing the district tiles | 523 ms | 1,001 ms |
| Whole boot (median; single boots range 4.6–6.2 s) | 5.33 s | 5.68 s |
| Private memory at the end of loading | about 1,516 MB | about 1,609 MB |
| Peak working set | about 2,059 MB | about 2,139 MB |

So about half a second more to read and place the tiles (0.35 s more on the whole boot, inside its own spread) and 93 MB more memory at the end of loading (80 MB more at the peak), for 2,356 more tiles and 36,000 more buildings: 中正 and 大同 had cost 0.12 s and 36 MB, 大安 and 中山 0.2 s and 60 MB, 松山 and 信義 0.19 s and 13 MB. The loading bar's districts step went from 12.6% to 18.3% of the bar (`boot::PARTS`, re-timed from the same boots). The tiles file is compiled into the game, 9.2 MB more of it than before.

On real-GPU captures at the east end and the middle of 松山機場's runway (by day and by night), in 象山's woods and deep in the woods by 虎山, at 大安森林公園, at 信義計畫區 and at 饒河街, the runway draws with its edge lines, centreline and lights between the lawns, the woods with their trees and shrubs, and the streets, blocks and guards as in the other outer areas. With 士林 and 內湖: at 天母, at 士林夜市 by night, at 社子島, at 內湖科學園區 and 東湖, on 菁山's road at the edge of the woods, at 擎天崗 and deep in a woods-only tile of 陽明山, the same holds, and the guards of the mountain areas stand on their mountain roads.

## Not in this step

- **The rivers.** The Web draws 淡水河 west of 萬華 and 大同 and 新店溪 south of 中正 as water, and from v24.34 基隆河 through the middle of 中山 (from v24.35 on along 松山's north, from v24.36 on down past 士林 to 社子島, with 淡水河 on its west, and 外雙溪 in 士林 and 碧湖 in 內湖), with walled banks open under the bridges, so it can only be crossed on a bridge. The native game has no water yet: the riverbeds are open ground without buildings, and 社子島 is not an island. The rivers are one step of their own.
- **The metro.** The Web's 52 stations (9 more in 松山 and 信義, 10 more in 士林 and 內湖) belong to its metro, which the native game does not have. Its move of the off-map spaces (station interiors, upstairs floors) out to 20 km does not apply either: native upstairs floors are at their real height over the street.
- **The city edge.** The Web keeps the player inside the boundary from v24.34. Here the player is held to the world box only.
- **Doors and rooms.** As in 萬華's outer tiles, the new buildings are solid blocks: you walk round them, not into them.
- **The ground of the hills.** Outside the woods and the parks the ground is the Web's paving everywhere, 擎天崗's meadows too, as on the Web (one paved ground under the whole map). The outer roads are straight pieces, so on 陽明山's winding roads their joints show the same notches at every bend as elsewhere, only more of them.
- **Walking into a tree.** The Web's wood trees have trunks you bump into; here, as with the parks' trees, they are only drawn. The ground stays flat on the hills, 陽明山 too, as on the Web.
- **The skyline and the posts.** The Web's hand-built landmarks in these districts are only street labels; its skyline, 台北101 and the other landmarks, and the camp/HQ/depot/radar posts (v24.43–v24.46) are a later step.
