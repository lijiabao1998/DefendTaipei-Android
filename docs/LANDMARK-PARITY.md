# 西門紅樓 and 剝皮寮: two more walk-in landmarks

References: [Web `src/map/landmarks.ts`](https://github.com/lijiabao1998/defendtaipei/blob/b9b0a2736642b37dd45925a4719dfef08b8f36b4/src/map/landmarks.ts) and the landmark placement in [Web `src/map/district.ts`](https://github.com/lijiabao1998/defendtaipei/blob/b9b0a2736642b37dd45925a4719dfef08b8f36b4/src/map/district.ts) (v24.17). Native implementation: [`map/landmarks.rs`](../game/src/map/landmarks.rs); sign atlas: [`tools/generate_landmark_signs.py`](../tools/generate_landmark_signs.py).

## Player-facing behavior

- **西門紅樓** (Ximending, 353, −121): an octagon of red brick banded with white stone, arched windows on two storeys and a steep slate cap with eight dormers, a drum and a finial. The 紅樓 plaque hangs over the porch.
  - The octagon joins a long hall with a cross of arms (十字樓), each arm with a door at its end, under slate gables.
  - Inside are eight craft stalls (文創小店) along the walls, two tables down the middle, and a round tea-room counter (紅樓茶坊) under the octagon.
- **剝皮寮** (−160, 445): nine old shop-houses in a row behind a brick arcade (亭仔腳) of piers and round arches. The taller units have little pediments.
  - Every unit is a room of its own: a counter and shelves, a sign over the door, and a back door to the lane.
  - The nine shops are a herbal medicine shop, an old inn, savoury congee, a corner store, a rice mill, a barber, an old bookshop, a fabric shop and sundries. Shop names are invented or generic, as on the Web.
- The 18 stalls and shops can be searched. Their stock is fixed per shop (tea, coffee, pineapple cakes, cloth, medicine, rice, noodles, batteries…) and keeps its leftovers in the save.
- Walking in, or standing behind a landmark from the camera's side, lowers its walls to a low ring and lifts its roof. The rooms keep the rain off and count as cover from drones and air strikes.

## How it fits the audited world

Like the walk-in temple, both landmarks are runtime overlays. The planned core buildings whose centres lie on their footprints or squares stay in `WorldData` unchanged:

- 西門紅樓: 2 buildings, including the OSM 西門紅樓 footprint.
- 剝皮寮: 4 buildings. Its own plot is a road; the buildings are on the street in front and the lane behind.

They join `WorldData::replaced`, which `landmarks::replaced_ids` builds after all planning. Every runtime system already skips that list: meshes, map, collision, doors, rooms, containers, stairs, rescue, snipers, liaison, banners, and sign and arcade lights.

Planned street objects on a landmark footprint stay in the planned data but are not drawn and do not collide (`landmarks::hides`): two street lamps at the Red House, a lamp and a tree at 剝皮寮, and the wrecks there. Hidden lamps are skipped by the spotlight selection. Wreck collider ids keep their numbers.

Walls, counters and pillars are dynamic colliders in `Obstacles` group 6, with ids from `0x5_0000_0000`.

## Boundaries

The Web's shader cut, which drops every fragment above a height inside the cut box, is simplified to scaling the walls down and hiding roofs and signs. Brick and slate are small procedural textures; the shop signs come from a pre-rendered atlas (Noto Serif CJK TC Bold), not text drawn at runtime.

## Checks

Unit tests cover:

- the replaced buildings on footprints and squares, and that they are in the shared list with the temple's;
- walls stopping movement;
- the Red House front and end doors, and every 剝皮寮 unit opening from the arcade;
- all 18 searchables: clear, outside any planned building, fixed stock with real item ids;
- hidden street objects and roof areas;
- the collider id range.

`exterior_workload` reports the same world fingerprint as `main`, with every feature, commercial, street and budget gate passing.
