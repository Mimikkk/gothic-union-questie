# gothic-union-questie

A Union plugin for *Gothic II: Night of the Raven*, *Gothic I* and *The Chronicles of Myrtana: Archolos*. It shows your quests as a web, as a grid of places and chapters, and as a journal. Not released yet.

It opens instead of the journal of the game and stops the game meanwhile.

| | |
|---|---|
| Key of the journal, or J | open, close |
| Shift and the key of the journal | the old journal |
| Mouse | drag the web, zoom with the wheel, choose a quest |
| Arrows, Enter, Tab | next quest, track it on the screen, next view |

**Spoilers** has three levels. *None* shows what you know. *Hints* also says in which places you can begin something now, without names, and how many quests are left for each faction. *Full* shows everything.

**Heroes:** each playthrough is kept apart and can be looked at later. All of them are in `System\Questie\heroes.json`. A save only gets the number of its hero, in `QUESTIE.SAV`. The files of the game stay as they are.

## Settings

`System\Gothic.ini`, section `[QUESTIE]`, after the first start:

| Entry | Default | |
|---|---|---|
| `Enabled` | `1` | `0` = off |
| `ReplaceJournal` | `1` | `0` = only the second key opens Questie |
| `Key` | `J` | the second key, one letter or digit |
| `Messages` | `1` | a short message about each new entry |
| `PlaceHints` | `1` | a message in places where something can begin, only with *Hints* |
| `Tracker` | `1` | the tracked quest on the screen |
| `MouseSpeed` | `1.0` | |

A gamepad was not tested.

## Development

| Folder | |
|---|---|
| `core/` | Rust: everything except the engine. State, layout, drawing as triangles |
| `src/` | C++: hooks, input, drawing, and what can begin now |
| `tools/reader/` | Rust: reads quests, places, chapters, factions and threads from the scripts of a game |
| `data/` | names of places, corrections by hand |
| `docs/SPEC.md` | what it should do, and what is still open |

- Build: `tools/b.sh` for Gothic II and Archolos, `tools/b.sh g1` for Gothic I
- Tests without a game: `cd core; cargo test --release`
- Pictures without a game: `cargo run --release --example sim -- <folder> 1920 1080 shot=web`
- Tests in a copy of a game: `tools/t.sh`, steps in `src/Test.cpp`
- New lists from the scripts: `cd tools/reader; cargo run --release -- report g2`
