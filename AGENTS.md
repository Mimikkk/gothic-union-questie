# gothic-union-questie

A Union plugin, `zQuestie.dll`: all quests as a web, a grid and a journal, a small map, compass and marks. Gothic I, Gothic II and Archolos.

| Path | What it is |
|---|---|
| `ui\` | Rust: the window, what the player knows, the heroes. Knows nothing of the engine, draws triangles. `src\ffi.rs` and `src\Core.h` belong together |
| `ui\web\*.tsv` | The quests of each game, made by `tools\reader` from the scripts. Never change them by hand |
| `tools\reader` | Rust: follows the byte code of the scripts. `cargo run --release -- report g2` |
| `src\Plugin.cpp` | Engine: journal, window, mouse and keys, a number for the hero next to each save |
| `src\Ready.cpp`, `Script.cpp` | Which quests can begin now. Conditions are never called, their byte code is followed |
| `src\Chart.cpp`, `Relief.cpp`, `Around.cpp` | Small map, its ground, marks and compass |
| `docs\SPEC.md` | What it has to do and why. Keep it true |

- **It must not give anything away.** What the player does not know yet has no title, no place and no message, unless they ask for it. `ui\tests\spoilers.rs`.
- The look of the window (frames, paper, letters of the game) is the crate `paper` of gothic-union-root, shared with the inventory.
- Pictures without a game: `cargo run --release --example sim` in `ui\`.

## Rules

They are the same for all plugins and stand in [gothic-union-root](https://github.com/Mimikkk/gothic-union-root): `AGENTS.md`, `.claude\rules\` (languages of the players, renderers, Rust, C++, tests) and
`.claude\skills\`. Work there when you can, this repository is its `addons\gothic-union-questie`. The most important ones:

- Every text for players in **Polish and English**, in the same commit.
- It has to work with **GD3D11 of SaiyansKing** (the default of Archolos) and with **DXVK**.
- Only Rust, C++ and HLSL. What a script would do is a command of `cargo xtask`, which also works in this folder alone.
- `cargo xtask lint`, `build --strict` (every engine) and `check` before a commit. The game only in test copies, `cargo xtask play`.
