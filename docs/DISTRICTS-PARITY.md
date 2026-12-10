# Native district parity: 中正區 and 大同區

Reference: Web **v24.33.0**, [`4437c614`](https://github.com/lijiabao1998/defendtaipei/commit/4437c6149937f8d0cfb00fd838cfa64ecca824a2) (the map reaches past 萬華). The data is read from the Web at v24.42.0 ([`b9b0a273`](https://github.com/lijiabao1998/defendtaipei/tree/b9b0a2736642b37dd45925a4719dfef08b8f36b4/public/data/district)), like the rest of the native game. Web sources: `scripts/expand.mjs`, `SECTORS`, `inExtra`, `sectorOf`, `libN` and the HUD line in `src/core/main.ts`, and `drawOver` in `src/map/map.ts`.

This is the first of the Web's eleven added districts. The others (大安, 信義, 松山, 中山, 內湖, 南港, 士林, 北投, 文山, v24.34–v24.38) come later, two at a time.

## The map

`tools/bake_districts.py` reads the Web's district index and its 200 m tiles and writes two files:

- `assets/data/taipei-districts.json`: the tiles outside the hand-built core: buildings (floors and footprint), roads (ends, kind, name) and parks. 504 tiles, 19,488 buildings, 42,872 road pieces (4.5 MB; it was 154 tiles and 1.3 MB).
- `assets/data/district-rings.json`: the boundaries of 萬華區, 中正區 and 大同區, as the Web's index has them.

A tile keeps the buildings whose centre is in one of the three districts, and the road and park pieces whose middle is. The first bake cut a box out of 萬華 (x −1800…600, z −600…2800). Its pieces are taken again first, from the same source tiles and in the same order, so each of its tiles starts with exactly what it had. Only then come what the box had cut off (萬華's north tip between 西門 and 北門, its east, south and west edges) and the two new districts. This is the Web's rule in `expand.mjs` (append only, never recompute a tile).

The world is now x −2000…3600, z −4400…3600 (`districts::MIN` / `MAX`). Tiles stream in round the player as before; the fog hides the edge.

## The areas

`sectors::SECTORS` has 31 areas. The first 15 are 萬華's, the campaign (`NSEC`). Then, in the Web's order:

| District | Areas |
|---|---|
| 中正區 | 台北車站, 博愛特區, 華山, 東門, 南門, 植物園, 古亭, 廈門街, 水源 |
| 大同區 | 北門, 後車站, 大稻埕, 雙連, 民權西路, 大橋頭, 大龍峒 |

- **Which area a place is in.** In 中正 or 大同 (outside the core), the nearest of their 16 anchors (`in_extra`, the Web's `inExtra`). Anywhere else, the nearest of 萬華's 15, as before. So no point of 萬華 ever belongs to a new area, however near its anchor.
- **Guards and supplies.** Each new area gets five posts and a neighbourhood supply box, found the same way as 萬華's nine outer areas. Their ids come after 萬華's (100045–100124), so 萬華's keep theirs. Every tile also gets up to three street crates, as before.
- **Taking one back** works as in 萬華: kill its guards and the neighbours come out, with the title, the gift and the dawn supplies. The war level and the dawn supplies count every area taken back, as the Web's `liberated.size` does.
- **An outer area is its garrison.** As in the Web's `checkSectors`, only an outer area's own five posts count for it. The hand-built map reaches past the core box into 中正 east of 中華路: one of its patrols (id 62) starts in 博愛特區 and now counts for no area. Before this it counted for 中華路, so 中華路 now falls without it. The streets of the hand-built map there (and its tip in 大同 by 北門) carry the banners and flags of 博愛特區, 植物園 and 北門.
- **Not part of the campaign.** The act-4 reports at 5 and 10 areas and the ending count only 萬華's fifteen (the Web's `libN`). The HUD shows `已奪回街區 3 / 15（外區 1）` (`Reclaimed 3 / 15 (+1 beyond)`), as the Web does.

## The paper map

- The grid grew from 240 × 340 to 560 × 800 cells of 10 m, to cover the whole world. A cell keeps the id it had in a save: the core's ids (0–11199) and 萬華's (from 65536) are unchanged, and only the new cells take new ids (from 1048576). An old save's explored streets stay where they were.
- The three districts' boundaries are drawn dashed over the fog, and each district's name large and faint across it (`drawOver`).
- The UI font subset now also covers the district tiles' street names and the districts' names (`tools/subset_ui_font.py`, 99 more characters). Before this, 69 of the 649 street names in 萬華's outer tiles (三元街, 大埔街, 富民路 and others) had characters the font did not have.
- The map is drawn from one snapshot of the explored cells, and tiles with nothing explored in or next to them are skipped (the fog would cover them), so the larger map does not cost more to draw at the same view. Polygons and lines are now filled only over the rows and columns they cover (`Canvas::fill_poly`, pixel for pixel the same; a test checks it against the old fill). Drawing the whole map once in a test went from 103 ms to 24 ms, a close view from 18 ms to 9 ms.

## Saves

- `campaign.reclaimed` may now hold any of the 31 areas' names; a save with a name that is not an area is still refused.
- Posts, supply boxes and street crates of the first bake keep their ids and places (`the_first_bakes_posts_caches_and_supplies_stay_where_they_were`, against `game/tests/fixtures/outer-layout-wanhua.json`, written by the build before this one). A dead guard or an emptied crate in an old save is the same one.

- **Continuing out past the hand-built map.** The loading screen after Continue waits until the streets near the survivor are on screen, and it counted only the hand-built map's chunks. The chunks reach only about 830 m from the centre, so past them nothing was ever wanted and the screen never went away. On main that was already so in all nine of 萬華's outer areas (西園路 to 雙園); here it would also be most of 中正 and 大同. It now also counts the outer tiles within the same 60 m (`district_view::near_counts`), and a test walks the whole map every 50 m to check there is always something to wait for.

## Cost

Six boots each of a debug build on the development laptop (Windows, real GPU), to the end of the loading screen, against main `0726bff`:

| | main | 中正 + 大同 |
|---|---|---|
| Reading and placing the district tiles | 46 ms | 166 ms |
| Whole boot (median; single boots range 3.7–6.2 s) | 4.8 s | 4.4 s |
| Private memory at the end of loading | about 1,394 MB | about 1,430 MB |
| Peak working set | about 1,933 MB | about 1,976 MB |

So about 0.12 s more boot (inside the noise of a whole boot) and about 36 MB more memory. The loading bar's shares (`boot::PARTS`) were re-timed from the same boots: the districts' step went from 1% to 3.6% of the bar, and steps that main's newer models made slower (people and vehicles, street wreckage) got their share too.

## Not in this step

- **The metro.** The Web's eleven new stations (小南門, 中正紀念堂, 古亭, 公館, 善導寺, 台北車站, 北門, 大橋頭, 民權西路, 雙連, 圓山) belong to its metro, which the native game does not have.
- **The rivers.** The Web draws 淡水河 west of 大同 and 新店溪 south of 中正 as water with banks. The native game has no river yet, in 萬華 either; the land past the boundary is open ground.
- **The city edge.** The Web keeps the player inside the boundary from v24.34. Here the player is held to the world box only.
- **Doors and rooms.** As in 萬華's outer tiles, the new buildings are solid blocks: you walk round them, not into them.
- **The skyline and the posts.** The Web's hand-built landmarks in 中正 and 大同 are only street labels; its skyline, 台北101 and the other landmarks, and the camp/HQ/depot/radar posts (v24.43–v24.46) are a later step.
