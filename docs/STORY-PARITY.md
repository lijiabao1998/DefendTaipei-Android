# Native story parity: the four acts and the endings

Reference: Web **v24.47.0**, [`843446d8`](https://github.com/lijiabao1998/defendtaipei/tree/843446d8ec3c21ba664994a8fe1465ea7a34ebda) (劇情補完). Web sources: `src/story/events/act1.ts`–`act4.ts`, `src/story/index.ts`, and `actCard`, `actCardsTick`, `updateStory`, `playStory`, `readEndings`, `endingReached` and `endingsHtml` in `src/core/main.ts`.

The rest of the native game is still pinned to Web v24.42.0 (see the README). Only the story catalog, the act cards and the endings record follow v24.47.0.

## Catalog

`game/src/story.rs` holds the whole catalog as data. Each `StoryEvent` has an act, an optional sender (`who`), radio or phone, the text, and its trigger: `sec` (seconds into the prologue), `at` (game minute), or `sectors` (areas taken back).

| Act | Title | Native events |
|---|---|---|
| 1 前兆 | Warning Signs | `act1_drill_news` (16 s, AM765 drill bulletin), `act1_panic_buying` (30 s, 巷口鄰居群組), `act1_siren_test` (46 s, siren test) |
| 2 警報 | The Alarm | the existing timeline rows `a`, `b`, `c`, `d`, `P`, `e`, `r1`, `r2`, `W` |
| 3 圍城 | The Siege | the existing timeline rows `r3`, `AD`, `r4`, `r5`, `e0`, `e1`, `e2` |
| 4 反攻 | The Counterattack | `act4_stay` (day 9 06:00, also slows time), `act4_five` (5 areas), `act4_ten` (10 areas), `act4_day12`, `act4_day16`, `act4_day20` (08:00); the ending lines `ending_all_clear`, `ending_evac_heli`, `ending_evac_boat` |

The texts are the Web's, word for word. The Web's `act4_posts` comes from the posts on the wider map (camp, HQ, depot, radar); the native game has only Wanhua and no posts, so that event is left out.

## How it plays

- **Prologue (act 1).** The three act-1 events play between the morning's own phone pushes, in time order, even when one long frame passes several of them. Act 1's title card is queued 4.4 s into the commute. The air raid now waits until every push and act-1 event has been shown, and then six more seconds (52 s), or 75 s at most. Before this the raid started in the same frame as the last push (38 s) and covered it at once.
- **Title cards.** A timeline row or act-4 report that is played fresh queues its act's card, once per run (`act_<n>` in the save). One card shows at a time: fade in over 1.4 s, hold until 5.6 s, fade out by 7.2 s. Time counts per frame, at most 0.25 s a frame, and stops while the game is paused or a panel is open. During the prologue only act 1's card shows. A card waits for an area's reclaim title to finish, and goes when the run ends. It is drawn centred 30% down the screen (number, title, subtitle; sizes follow the Web's `clamp()` rules).
- **Late reports.** A timeline row or timed act-4 report that is 120 game minutes late or more (a jump in time) is recorded and its effects run, but it is not shown and opens no card. This matches the Web; before this the native game showed stale timeline rows.
- **Act 4.** The timed reports come after the evacuation window. The progress reports come when 5 and 10 areas have been taken back. `act4_stay` sets the speed back to normal and wakes a sleeping survivor (`time.slow`).
- **Continue.** The first story check after a save is loaded records act-4 reports that are already due without playing them (the Web's `storyQuiet`), so an older save does not get them all at once.
- **Journal.** Act-4 reports are listed with the timeline's reports, at the game minute they came in, latest first.

## Endings

`game/src/endings.rs` keeps the endings reached across games in `endings.json`, next to the device preferences (the run save is deleted at death and at a new game; this file is not). For each ending it stores how many times it was reached and the earliest day. The day is `floor(gameMin / 1440) + 1`, as on the Web. Unknown ids and damaged entries are dropped when the file is read; a file that cannot be read counts as empty. A failed write does not stop the ending screen.

- **Title screen.** A 結局 / Endings chip sits beside the language chips, so the menu buttons keep their places (the emulator smoke test taps Settings at 195, 730 on a 390×844 screen). The page lists each ending: a reached one by name with its day (and count), the others as ？？？ with the Web's hint. The header shows 已達成 n / 3.
- **Ending screen.** The reclaim and evacuation screens add 已達成的結局：n / 3 under the ending's own line. Death is not an ending of the story and is not recorded.

## Checks

- `story::tests::the_four_acts_follow_the_web_catalog` checks the act-1 times, the act split, the act-4 times (after the evacuation window), the slow-time effect, the ending ids, unique ids and the act titles.
- `game_flow::tests` covers the prologue order and the held raid, act-4 by time and by areas, late reports, the quiet first check after loading, and the act card's turn-taking, pause hold and fade.
- `endings::tests` covers counting and the earliest day, and a write and read with unknown and damaged entries.
- `ui::layout` checks that the endings chip fits every test screen without covering the story or the menu buttons, and that Settings stays where the smoke test taps.
- `ui::shelter` checks that an act-4 report appears in the journal at the minute it came in.
- Native visual QA adds two encounter-shard captures (91 in all): `12w10-act-card-landscape` holds act four's card at full opacity over play, and `12w11-endings-portrait` returns to the title and opens the endings page with one ending reached (in memory only; the fixture writes no file).
