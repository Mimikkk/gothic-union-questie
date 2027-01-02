# gothic-union-questie

A new quest log for *Gothic I*, *Gothic II: Night of the Raven* and *The Chronicles of Myrtana: Archolos*. A Union plugin.

[![Questie in Gothic I](docs/demo.webp)](docs/demo.mp4)

- **Five views:** a web of quests that belong together, a grid of places and chapters, a journal, the people who give quests, and your notes
- The web shows places from far away, and their quests when you come closer
- Pull the edge of the paper to make it wider, or give all of the room to one side
- **No spoilers** unless you want them: only what you know, hints, or everything
- **While playing**, each off until you switch it on: a compass, a small map, "!" and "?" above people, sounds
- One quest can be pinned to the screen

## Install

Close the game and unpack the package from the [latest release](https://github.com/Mimikkk/gothic-union-questie/releases/latest) or [Nexus Mods](https://www.nexusmods.com/gothic2/mods/199) into its folder.

| Game | Package |
|---|---|
| Archolos | `-Gothic2-Archolos.zip` |
| Gothic II: Night of the Raven 2.6 with [Union](https://worldofplayers.ru/threads/40376/) | `-Gothic2-Archolos.zip` |
| Gothic I 1.08k_mod with Union | `-Gothic1.zip` |

To uninstall, delete `System\Autorun\zQuestie.dll`. The files of your saves stay as they are.

## Keys

| | |
|---|---|
| Key of the journal, or J | open, close |
| Shift and the key of the journal | the old journal |
| 1 to 5, or Tab | change the view |
| Mouse | drag, zoom with the wheel, choose a quest |
| Arrows, Enter | next quest, pin it to the screen |
| Page up, Page down | scroll the paper |
| + and -, * (number pad) | small map: closer, away, as it was |

| Mark | |
|---|---|
| gold "!" | has a quest for you. Only after you have seen the person |
| silver "?" | you have taken their quest |
| gold "?" | you can finish a quest here |

## Good to know

- Tested on one PC. A gamepad was not tested.
- `System\Gothic.ini`, section `[QUESTIE]`: `ReplaceJournal=0` keeps the journal of the game, `Key` is the second key, `Tracker=0` hides the pinned quest.
- Own sounds: `quest-accept.wav` and `quest-complete.wav` in `System\Questie`.
- Something looks wrong? Open an issue with `System\zQuestie.log`.

## Development

The window is written in Rust (`core/`), everything in the engine in C++ (`src/`). `tools/reader` makes the lists of quests from the scripts of a game. [Specification](docs/SPEC.md)

- Build: `tools/b.sh` for Gothic II and Archolos, `tools/b.sh g1` for Gothic I
- Tests without a game: `cd core; cargo test --release`
- Pictures without a game: `cargo run --release --example sim -- <folder> 1920 1080 shot=web`
- Tests in a copy of a game: `tools/t.sh`, steps in `src/Test.cpp`

## License

[MIT with one added condition](LICENSE): Anthropic may not train models on it. Parts made by others keep their own licenses.
