# 華西街觀光夜市: the covered night market

References: [Web `src/map/huaxi.ts`](https://github.com/lijiabao1998/defendtaipei/blob/b9b0a2736642b37dd45925a4719dfef08b8f36b4/src/map/huaxi.ts) and its placement in [Web `src/core/main.ts`](https://github.com/lijiabao1998/defendtaipei/blob/b9b0a2736642b37dd45925a4719dfef08b8f36b4/src/core/main.ts) (v24.16). Native implementation: [`map/huaxi.rs`](../game/src/map/huaxi.rs); sign atlas: [`tools/generate_huaxi_signs.py`](../tools/generate_huaxi_signs.py).

## Player-facing behavior

- The pedestrian stretch of 華西街 from 桂林路 to 廣州街 (about 184 m, 41 bays of 4.5 m) is covered by a steel-truss arcade. Arched rafters, purlins and a glazed barrel roof span 8.8 m between the shopfronts.
- Each bay has shopfronts on both sides: a wall with a lit window and a half-down shutter, a fascia board, sometimes a blade sign over the walkway, and a fluorescent tube under the eave. Where another road or lane meets the street the row stays open.
- The 16 invented boards: 海產, 當歸鴨, 鱔魚麵, 魯肉飯, 米粉湯, 麵線, 肉粥, 蜜餞, 青草茶, 藥燉排骨, 甜不辣, 足底按摩, 腳底按摩, 古早味, 水果, 金飾.
- Red lanterns hang down the middle. A red and gold gate stands at each end, with the lit 華西街觀光夜市 plaque and a tiered roof built like the temple's.
- A stall stands out front on every other bay: a counter with its goods and two stools. Each one can be searched for food (bento, noodles, oden, congee, tofu, tea…). What a stall holds is fixed and its leftovers stay in the save.
- At night, while there is power, the boards, tubes and lanterns light up and the patterned floor glows a little. Power loss puts them out.
- Walking in, or standing within 2.6 m of the shopfronts, lowers the shopfront row on the camera side and lifts the roof, lanterns and tubes, as on the Web. The far row of lit shops and every board stay up. Standing behind the arcade, where it hides you from the camera, lowers both rows. Under the roof there is no rain, and it counts as cover from the sky.

## How it fits the audited world

The arcade stands on the street, so no planned building is replaced and the world identity is untouched.

- **Hidden street objects:** street lamps (10) and wrecks (52) planned on the walkway, within the half width plus 0.2 m of the street, are neither drawn nor solid. This goes through `landmarks::hides`, so hidden lamps also drop out of the spotlight selection. Furniture in the shops behind the facades is untouched.
- **Colliders:** columns, shopfront walls, counters and gate pillars are dynamic colliders in `Obstacles` group 7, with ids from `0x6_0000_0000`.
- **Patrols:** planned patrols may still walk down the arcade. Only solid landmarks clip routes.
- **Layout:** it replays the Web's random stream draw for draw (`0x48a51`, the same order of draws), so the same stalls stand in the same bays.
- **Vehicles:** the planned vehicle fleet is unchanged.

## Boundaries

The Web's shader cut, which drops every fragment above 1.5 m inside a box along the walkway and the near row, is simplified: the near row is scaled down and the roof layer is hidden. As on the Web, the arcade casts no shadows and has no real lights; it glows through its unlit lamp material and its emissive boards and floor.

## Checks

Unit tests cover:

- the walkway being open from gate to gate;
- the near row being on the camera side, and the cut covering the walkway;
- every stall being reachable and searchable, with real food item ids;
- shopfront walls being solid;
- the layout replaying deterministically, and the frame geometry;
- street objects on the walkway being hidden;
- the collider id range.

`exterior_workload` reports the same world fingerprint as `main`, with every feature, commercial, street and budget gate passing, and `vehicle_workload` matches `main`.
