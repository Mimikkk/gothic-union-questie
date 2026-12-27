# gothic-union-questie: specification

Status: draft, 2026-12-27. Nothing is built yet. The look and the behaviour are shown in the [mock-up](mockup.html).

## 1. What it is

A Union plugin that shows the quests of a game as a web of thoughts, as a grid of chapters and places, and as a journal. It answers four questions:

1. What was I doing? (after a week without the game)
2. What belongs together, and what leads where?
3. What do I lose if I choose this?
4. How much is there still to find? Only for players who want to know.

| Game | Engine | Quests | Notes |
|---|---|---|---|
| The Chronicles of Myrtana: Archolos | Gothic II, `-DENGINE=G2A` | 198 | 42 |
| Gothic II: Night of the Raven 2.6 | Gothic II, `-DENGINE=G2A` | 198 | 25 |
| Gothic I 1.08k_mod | Gothic I, `-DENGINE=G1` | 46 | 15 |

Counted in the scripts on this PC. Other mods are read in the same way, without anything made for them.

**Not a goal:** changing quests, scripts or saves. Written guides for each quest. A quest log for several players.

## 2. Words

| Word | Meaning |
|---|---|
| Quest | A topic of the journal in the section *missions* |
| Note | A topic in the section *notes*, for example a list of teachers. It is in the journal, not in the web |
| Thought | One entry of a topic. The text is that of the game |
| Thread | A link between two quests: *leads to*, *excludes*, or one that the player has made |
| Certain, likely | How a thread was found, see 5.3 |

### State of a quest

| State | When |
|---|---|
| In progress | The game says *running* |
| Done, failed | The game says *success*, *failure* |
| Closed | Another choice excludes it, or its chapter is over. Found by the plugin |
| Unknown | The player has no entry yet |

*Obsolete* in the game is shown as closed.

## 3. The window

It opens with a key of its own (`Key`, default `J`) and stops the game, as the journal does. The same key, `Esc` and the right mouse button close it. It opens where it was closed: same view, same quest, same place in the web.

The journal of the game stays as it is. `ReplaceJournal=1` opens Questie with the key of the journal instead.

### 3.1 Web

- Each quest is a circle of the same size. No difference between main and side quests.
- Color and shape of the ring show the state. Small beads above it are its thoughts, the newest one is bright.
- Threads: solid = certain, dashed = likely, red with a cross = excludes, blue = made by the player.
- Failed and closed quests stay visible.
- Dragging moves the web, the wheel zooms at the cursor, *Whole* fits everything that is visible.
- Selecting a quest dims all others except those that a thread leads to.
- **A quest never moves.** Its place is the same in each game and after each new entry.

### 3.2 Grid

Rows are places, columns are chapters, each quest is a tile with its state. Without spoilers there are no columns for later chapters, and no rows for places without a known quest.

### 3.3 Journal

Topics in the order of their newest entry: in progress, done, failed, closed, notes. Each line has the last thought and the number of thoughts.

### 3.4 Page of a quest

Title, state, place, chapter, who gave it, all thoughts from the oldest to the newest, threads as links, warnings (3.6). Buttons: track, reveal only this quest, add a thread, show in the web.

### 3.5 Where was I?

The last five thoughts across all quests, and what is in progress. The web shows only those. The game does not store when an entry was made, so the plugin writes it down itself (6.2). Entries from before the plugin was installed have no time and are left out.

### 3.6 Warnings

A quest that excludes others says so before it is done.

| Spoilers | Text |
|---|---|
| None | Names of the known quests that would close, and "something you do not know yet" |
| Full | All names |

A warning from a *likely* thread begins with "Probably".

### 3.7 While playing

- **Tracked quest:** title and last thought in a corner. At most one. It ends when the quest does.
- **New thought:** a short message. Opening Questie within ten seconds shows that quest. In a talk the message waits until the talk is over.

### 3.8 Filters and search

By state, and by text in titles and thoughts. Search never says that something hidden was found.

## 4. Spoilers

| | None (default) | Hints | Full |
|---|---|---|---|
| Known quests | all | all | all |
| Unknown quests | nothing, not even their number | `???` with place and chapter, if a thread leads there from a known quest, up to the next chapter | all, with names |
| Threads | between known quests | also to `???` | all |
| How to start, what follows | no | no | yes |
| Number of quests | no | no | yes |

- Full spoilers ask once for each start of the game.
- *Reveal only this quest* shows one quest completely. It stays revealed.
- Empty space in the web can hint that something is there. So *Whole* fits the known quests, and the web does not show an edge.

**Rule for the code:** all views get their quests from one function that applies the level. No view reads the full list itself.

## 5. Where the data comes from

### 5.1 From the running game

`oCLogManager::GetLogManager()` exists in both engines (`0x0072E540`, `0x00663370`). It has all topics with title, section, status and entries, for the vanilla scripts and for Archolos.

`oCLogTopic::AddEntry` (`0x0072EA60`, `0x00663870`) is hooked to see new thoughts.

### 5.2 From the scripts

The compiled scripts are in memory (`parser`). The plugin reads the byte code once and looks for:

| What | How |
|---|---|
| All quests and notes | `Log_CreateTopic`, with its section |
| Thoughts | `B_LogEntry`, `Log_AddEntry`, in Archolos also `AI_LogEntry` |
| Ends | `Log_SetTopicStatus`, `B_CloseTopic`, in Archolos `LOG_SETSTATUS` |
| Who gives it | The person of the dialog in which the topic is created |
| Place | Where that person is put into the world |
| Chapter | Conditions on `Kapitel` in the same dialog, otherwise that of the quest before it |

Helper functions are found by what they call, not by a list of names, so that other mods work as well.

### 5.3 Threads

| Kind | Found by | |
|---|---|---|
| Leads to | A dialog of quest B needs a dialog of quest A (`Npc_KnowsInfo`), or a variable that only quest A sets | certain |
| Leads to | The variable is set by two quests | likely |
| Excludes | The end of A sets a value (guild, choice) that the conditions of B rule out | certain, if all ways to B are closed |

Variables that say something about the player in general do not make a *leads to* thread. A first test linked 30 quests to "one of the mercenaries" because they all ask for the guild.

A file `System\Questie\<name>.txt` can add, correct and remove threads, places and chapters. One for each of the three games comes with the plugin. Gothic I needs it most: the test found only 12 threads there, against 138 in Gothic II and 70 in Archolos.

### 5.4 Places in the web

Calculated once from **all** quests, whatever the spoiler level: groups by place, chapters from left to right, threads short, circles and titles never on top of each other. The same input always gives the same web.

## 6. Files

### 6.1 Settings

`System\Gothic.ini`, section `[QUESTIE]`:

| Entry | Default | |
|---|---|---|
| `Enabled` | `1` | |
| `Key` | `J` | |
| `ReplaceJournal` | `0` | |
| `Spoilers` | `0` | 0 none, 1 hints, 2 full |
| `Messages` | `1` | the message about a new thought |
| `Tracker` | `1` | the tracked quest on the screen |

The language is that of the scripts: Polish or English.

### 6.2 Own data

In `System\Questie\`, **never in a save**:

- `web-<hash of the scripts>.bin`: what was read from the scripts. Can be deleted.
- `player-<game>.json`: threads of the player, revealed quests, the tracked quest, when each thought came. One file for each game, not for each save. A second hero shares it.

## 7. Limits

| | |
|---|---|
| Closed | at most 0.1 ms of each picture |
| Open | at most 3 ms of each picture, with all quests visible |
| First start | reading the scripts in a thread of its own, without a stutter. Until it is ready the journal view works |
| Memory | at most 20 MB. The game has only 32 bits |
| Renderers | DXVK and GD3D11, drawn like the interface of the game |
| Screens | from 1280 x 720, and 21:9 |
| Other plugins | tested with zFastSaveLoad, zLockpick, zVisuals, zUtilities, Hedin Quick Loot, ItemMap |

## 8. When it is done (version 0.1)

1. Every topic of the journal of the game is in Questie with the same status and the same entries. Compared by a test in all three games, with an early and a late save.
2. In the level *None* no title, number, place or chapter of an unknown quest can be found in any view, message or search. Tested by comparing everything that is drawn with what the player knows.
3. 50 threads of each game (in Gothic I all) are checked by hand. Of the *certain* ones at least 95 % are right. Otherwise they are called *likely*.
4. No two circles or titles overlap in the web with all quests.
5. A save made with the plugin is the same as one made without it.
6. 30 loads and level changes with the window open and closed, without a crash.
7. The limits of section 7 are measured, not estimated.

## 9. Order of work

| Step | Result to look at |
|---|---|
| 1. Reader | A list of all quests and threads of the three games as a text file. **Decides whether the threads are good enough for a web** |
| 2. Window | Journal and grid in the game, mouse and keys, settings |
| 3. Web | Places, moving, zoom, page of a quest |
| 4. Spoilers and warnings | The three levels, revealing, "Where was I?" |
| 5. Playing | Tracked quest, messages, own threads |
| 6. Tests and release 0.1 | GitHub and Nexus, after an OK |

**Later:** places of quests on the map, marks above people, quests that end with the chapter, notes of the player, the web as a picture.

## 10. Risks

| Risk | What then |
|---|---|
| Too few or wrong threads | Known after step 1. The additions by hand grow, or the web shows only groups by place |
| A web of 198 quests is hard to read | It opens around the current quest. Names appear when zoomed in |
| Archolos does things in its own way (LeGo, script hooks) | Its calls to `Log_CreateTopic` and `LOG_SETSTATUS` were found. Texts put together while playing are only known when they appear |
| Mouse in a game without a cursor | The plugin draws one and keeps the input to itself while open. Everything also works with keys |
| The key is taken by another plugin | It can be changed. A conflict is written to the log |

## 11. Open questions

1. `J` as the key. Is it free in your setup?
2. One file for all heroes (6.2), or one for each hero? Each hero is cleaner, but the game has no name for a playthrough.
3. Should *Hints* also say how many quests a chapter has?
