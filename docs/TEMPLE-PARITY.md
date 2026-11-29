# 走進廟裡: the walk-in Longshan Temple

References: [Web `src/map/temple.ts`](https://github.com/lijiabao1998/defendtaipei/blob/b9b0a2736642b37dd45925a4719dfef08b8f36b4/src/map/temple.ts) and the landmark placement in [Web `src/map/district.ts`](https://github.com/lijiabao1998/defendtaipei/blob/b9b0a2736642b37dd45925a4719dfef08b8f36b4/src/map/district.ts) (v24.15). Native implementation: [`map/temple.rs`](../game/src/map/temple.rs).

## Player-facing behavior

- The solid block at 龍山寺 (−316, 413) is replaced by a walled complex. A granite temple square (廟埕) runs out to the street with stone lions at the door, three old banyans and an arch (牌樓) at the road.
- The front hall (三川殿) has three open red doors with gold nails and dark granite dragon pillars; side corridors (護龍) run round the courtyard; the free-standing main hall (正殿) sits under a double roof; the rear hall (後殿) closes the back. Bell and drum towers stand at the courtyard's front corners, a bronze incense burner in the middle under strings of red lanterns.
- Roofs are curved terracotta barrel tile with swallowtail ridges, porcelain ridge bands, green eave trim, and on the main roofs two dragons and a pagoda finial with its pearl. Walking inside the walls lifts the roofs and ceilings off, as in every other building.
- Four offering tables and two donation boxes can be searched; their offerings are fixed (mantou, canned fruit, pineapple cakes, rice, peanuts, water, cigarettes, a battery…) and keep their leftovers in the save.
- No lamps, parked cars or wrecks stand on the temple or its square.

## Persistence and compatibility

The core buildings whose centres were on the temple or its square are kept as "ghosts": they consume the same random draws and keep their ids, so every other building, door, container id and Android test fixture is unchanged, but they have no walls, door, collision or footprint. Loading an older save drops saved closed or barricaded doors of those buildings and keeps every other door.

## Boundaries

Shelter from rain under the temple roofs, the Web's per-building wall fade and shader roof cut are simplified to hiding the roofs inside the walls. The temple is four merged meshes plus the lifted roof.

## Checks

Unit tests cover the cleared square and courtyard, the temple's collision in the world, a clear line through the main door, the fixed offerings' item ids, the roof and wall areas, and loading an old save with doors of replaced buildings.
