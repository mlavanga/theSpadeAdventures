# ADR-002: the large world is 700 m wide and planned at the start

- **Date:** 2026-12-24. **Status:** accepted. It replaces the numbers *(initial)* of plan §5.4 and §9 (M2): 1 km × 1 km, loaded in pieces.
- **Evidence:** `docs/design/world.md` §1 and §2, measured with throw-away programs in native code on a busy laptop, so indicative. The map itself was
  laid out by the code of the base game. W5 and W7 measure again in Chrome.

| # | Decision | Why |
|---|---|---|
| 1 | 700 m × 700 m with five zones, 22 places, 16 altars and three arenas | The next place is 90 to 160 m away: something new every 15 to 27 seconds of running. 1 km with the same density needs 45 places. The story becomes three times as long (1 310 m on foot instead of about 400) |
| 2 | Ground, ways, trees and solids are planned at the start, as in the base game. Not in pieces, not baked | With lists of what is near it takes 0.46 s instead of 0.21 s today. Camera, hero, materials and enemies read one `Realm` that never changes. Baked, the leaves alone are 19 MB |
| 3 | The leaves of a block are planned when it is drawn for the first time | They are almost half of the time and a third of the memory |
| 4 | Meshes are kept 150 m around the camera (was: all of them) | The view ends at 117 m |
| 5 | Water is at most 0.9 m deep, one wades. No swimming | Nothing becomes unreachable, enemies and their ways need no new rule |
| 6 | The size stays a number in `world.ron`, and the tests with 1 000 m stay | The world can grow later without other code |

| Side, places | Code | Ground | Ways | Whole forest | Solids | Grid for ways | Memory |
|---|---|---|---|---|---|---|---|
| 280 m, 5 | base game | 72 ms | 1 ms | 214 ms | 21 ms | 6 ms | 17 MB |
| 700 m, 22 | base game | 1 438 ms | 144 ms | 2 739 ms | 118 ms | 25 ms | 78 MB |
| 700 m, 22 | with 2 and 3 | 108 ms | 12 ms | **460 ms** | 124 ms | 25 ms | **46 MB** |
| 1 000 m, 22 | with 2 and 3 | 209 ms | 27 ms | 723 ms | 246 ms | 47 ms | 91 MB |

**Consequence for the loading time** (limits: 8 s with a full cache, 20 s with an empty one; the base game needs 5.9 s and 12.4 s): the world may use 1.0 s
of what is left, nobody else more than 0.5 s. If the title comes later than 7.6 s after W5, the ways out of `docs/design/world.md` §11 are taken in their order.
