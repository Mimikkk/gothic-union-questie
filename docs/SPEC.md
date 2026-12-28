# gothic-union-questie: specification

Status: 2026-12-27. Built and running in all three games, not released. What is missing is in section 8. The behaviour was first shown in the [mock-up](mockup.html), the look now comes from the games (3.10).

## 1. What it is

A Union plugin that shows the quests of a game as a web of thoughts, as a grid of chapters and places, and as a journal. It answers four questions:

1. What was I doing? (after a week without the game)
2. What belongs together, and what leads where?
3. What do I lose if I choose this?
4. How much is there still to find, and where can I begin? Only for players who want to know.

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
| Opens, needed, helps, together | What a thread means, see 5.3 |

### State of a quest

| State | When |
|---|---|
| In progress | The game says *running* |
| Done, failed | The game says *success*, *failure* |
| Closed | Another choice excludes it, or its chapter is over. Found by the plugin |
| Unknown | The player has no entry yet |
| Ready | Unknown, but it can begin at this moment (5.5) |

*Obsolete* in the game is shown as closed.

## 3. The window

**It replaces the journal of the game.** The key of the journal opens it, whatever key that is, because the plugin takes over `oCLogScreen::Show`. `Key` adds a second key (default `J`). `Shift` and the key open the old journal, and so does `ReplaceJournal=0`.

It stops the game, as the journal does. The same key, `Esc` and the right mouse button close it. It opens where it was closed: same view, same quest, same place in the web.

### 3.1 Web

- Each quest is a circle of the same size. No difference between main and side quests.
- Color and shape of the ring show the state. Small beads above it are its thoughts, the newest one is bright.
- Threads: solid = opens or needed, dashed = helps or together, red with a cross = excludes (the factions of 5.5), blue = made by the player. A small legend without a frame says so in the corner.
- Failed and closed quests stay visible.
- Dragging moves the web, the wheel zooms at the cursor, *Whole* fits everything that is visible.
- Selecting a quest dims all others except those that a thread leads to.
- **A quest never moves.** Its place is the same in each game and after each new entry.

### 3.2 Grid

Rows are places, columns are chapters, each quest is a tile with its state. Without spoilers there are no columns for later chapters, and no rows for places without a known quest.

### 3.3 Journal

Topics in the order of their newest entry: in progress, done, failed, closed, notes. Each line has the last thought and the number of thoughts.

### 3.4 Page of a quest

Title, state, place, chapter, who gave it, all thoughts from the oldest to the newest, threads as links, warnings (3.6). Buttons over the whole width: pin, show in the web, and add a link of one's own when the settings allow it.

### 3.5 Lately

The four quests with the newest thoughts, in the left column of every view, with day and hour. A click opens one and brings it into the middle. The game does not store when an entry was made, so the plugin writes it down itself (6.2). Entries from before the plugin was installed have no time and are left out.

### 3.6 Warnings

Not built yet: the reader knows which factions a quest is for, but not which quest excludes which.

A quest that excludes others says so before it is done.

| Spoilers | Text |
|---|---|
| None | Names of the known quests that would close, and "something you do not know yet" |
| Full | All names |

Only *opens* and *needed* give a warning. *Helps* and *together* never do.

### 3.7 While playing

- **Tracked quest:** title and last thought in a corner. At most one. It ends when the quest does.
- **New thought:** a short message. Opening Questie within ten seconds shows that quest. In a talk the message waits until the talk is over.

### 3.8 Filters and search

By state, and by text in titles and thoughts. Search never says that something hidden was found.

### 3.9 While playing

- **Compass:** a strip at the top with the directions and the marks of people up to 60 m away. It lies below the bar of life of an enemy and is hidden in talks. The bars of the game do not matter, because other plugins switch them off. The log says once where it is, or what hides it.
- **Sounds** when a quest is taken and when one is done, made by the plugin (`src/Tones.cpp`). The core compares each journal with the one before (`Game::listen`): a new quest that goes on, or one that has become a success. Several at once are one sound, success first. A load, the beginning of a new game, a note, a new entry and a failed or closed quest are silent. A thread of its own plays them.
- **"!"** above somebody who has a quest for the hero now. Only when the player sees them, at most 30 m away and with no wall between. It says neither the name nor what it is about. The compass keeps those who were seen once.
- **Silver "?"** above somebody whose quest the hero has taken and that still goes on. **"!?"** when there is a new quest and one to finish.
- **Gold "?"** above somebody with whom a quest from the journal can be finished now. For this the dialog is followed step by step, with its answers, and nothing is changed. When something in it is not known there is no mark.

- **Small map:** a square in the upper right corner, north is up, the hero is an arrow in its middle. All marks of the world are on it, but a "!" only for people who were seen once. Who is further away has an arrow at the edge, with the sign beside it; several in one direction are one, the most useful and nearest first. Its edge is 16 m away below a roof, 30 m among people (six within 40 m, until fewer than three are left), 60 m elsewhere. `+` and `-` change that by a quarter, `*` on the number pad resets it. It stays in `heroes.json`.
- **Signs** are drawn after the letters of the game, which are only 20 pixels high, and baked in five sizes, so that they are never enlarged.

- **In the focus** a mark stands above the name, and above the bar of life with its number when another plugin draws that over the head.

Compass, marks, small map and sounds have a switch each. All are off at first, whatever the level of spoilers: the player turns on what they want.

There is no list of heroes: whose journal it is follows from the save (6.2).

### 3.10 Look

Frames, lines, buttons, parchment and letters are those of the running game, read from its own files, so that it also fits packs of textures. The rings come from the locks of zLockpick: twisted gold for a quest in progress, iron for the others.

## 4. Spoilers

| | None (default) | Hints | Full |
|---|---|---|---|
| Known quests | all | all | all |
| Unknown quests | nothing, not even their number | how many can begin, by place (4.1). No names | all, with names |
| Counts | no | left in this chapter, for each faction (4.2) | the same, for all chapters |
| Threads | between known quests | between known quests | all |
| How to start, what follows | no | step by step (4.1) | yes |

- Full spoilers ask once for each start of the game.
- The level is in the settings of the window. It never moves or zooms the web, a hint is only a diamond on it and a line in the list on the left. Both can be clicked.
- *Whole* fits the known quests, so that empty space does not hint at anything.
- What another hero knows does not count for this one.

**Rule for the code:** all views get their quests from one function that applies the level. No view reads the full list itself.

### 4.1 Hints by place

"In the harbour you can begin 2 quests now."

| Where | What it looks like |
|---|---|
| Web | A blue diamond for each place, with the number |
| Grid | The number below the name of the place |

Nothing comes up while playing: the player did not want a message for it.

The place is as exact as a part of a city or one farm, never a house or a person. A quest with an unknown place counts for the region, for example "somewhere in Khorinis".

**First the hero has to go there.** A place where they have never been is only a "?" in the web, without a name and a number, and it is neither in the grid nor in the list on the left. It is found, without a word, when the waypoint next to the hero belongs to it, also while hints are off. Twelve quests of Archolos have no known place: together they stay one "?".

Each quest behind the number has its own steps. The player decides after each one:

1. A quest can begin here
2. Who to talk to
3. What it is called

All of it stays on the paper. A hint never adds a quest to a view, never chooses another one and never moves the web: a quest comes there with the journal, or with *Everything*.

### 4.2 Counts by faction

For the chapter of the hero and all before it: how many unknown quests can still be begun, once for each faction. Before the choice all factions are shown side by side, afterwards the others are crossed out.

These numbers are calculated from the state of the hero at this moment. A quest that is over or has been missed does not count. They are upper limits: what depends on a fight, on the time of day or on an item counts as possible. The window says "up to".

## 5. Where the data comes from

### 5.1 From the running game

`oCLogManager::GetLogManager()` exists in both engines (`0x0072E540`, `0x00663370`). It has all topics with title, section, status and entries, for the vanilla scripts and for Archolos.

New thoughts are found by looking at the journal some times in a second. Nothing on the screen speaks of them: the player did not want it.

### 5.2 From the scripts

`tools/reader` reads the byte code of a game once, before a release. The result for the three games is part of the plugin (`core/web`). In the 32 bits of the game there is no room for the whole reader: it needs up to 182 MB. In other mods the plugin only knows the journal. The reader looks for:

| What | How |
|---|---|
| All quests and notes | `Log_CreateTopic`, with its section |
| Thoughts | `B_LogEntry`, `Log_AddEntry`, in Archolos also `AI_LogEntry` |
| Ends | `Log_SetTopicStatus`, `B_CloseTopic`, in Archolos `LOG_SETSTATUS` |
| Who gives it | The person of the dialog in which the topic is created |
| Place | The waypoint where that person spends most of the day (5.6) |
| Chapter | The first one in which the dialog can happen (5.5). In Archolos the number in the name of the topic, which all 198 have |
| Faction | The factions with which the dialog can happen (5.5). In Archolos also the letters in the name of the topic |

Helper functions are found by what they call, not by a list of names, so that other mods work as well.

### 5.3 Threads

Each quest is left out once: the reader works out again what can happen (5.5), and what is missing then hangs on that quest.

| Kind | When A cannot begin |
|---|---|
| A opens B | B cannot begin |
| A is needed for B | B can begin, but not end well |
| A helps with B | B misses at least one thought |
| Together | A and B begin in one conversation, need each other, or are written down in the same place |

Only the nearest one counts: when A opens C and C opens B, there is no thread from A to B.

| | A opens B | Needed | Helps | Together | Quests with a thread |
|---|---|---|---|---|---|
| Archolos | 122 | 29 | 115 | 20 | 170 of 198 |
| Gothic II | 33 | 6 | 32 | 36 | 107 of 198 |
| Gothic I | 6 | 7 | 5 | 6 | 22 of 46 |

Later: a file `System\Questie\<name>.txt` that adds, corrects and removes threads, places and chapters.

### 5.4 Position in the web

Calculated once from **all** quests, whatever the spoiler level: groups by place, chapters from left to right, threads short, circles and titles never on top of each other. The same input always gives the same web.

### 5.5 What can begin

The plugin works out the conditions by itself. It never calls the scripts for that, because a condition may change something.

A value can be a number, one of several numbers, or anything. The guild and the chapter are given, everything else comes from what can have happened before. This is repeated until nothing new becomes possible:

- A dialog needs its condition, and its person in the world.
- Inside a function only the ways count that its `if`s allow.
- An item can be used when a script has made it, or when it lies in the world. The map files say what lies there and which functions the triggers start.
- Commands of the console do not count.

It is used twice:

- **With the values of the running game**, by the plugin: what can begin now (*ready*). It follows the conditions of the 303 dialogs that begin quests in Gothic II (274 in Archolos) through the memory of the game, without calling anything. 2.5 ms, 6 ms in Archolos.
- **With an empty game**, by the reader: chapter, factions and threads of each quest.

| Quests that can be begun | | Only there |
|---|---|---|
| Archolos: militia | 185 | 13 |
| Archolos: Araxos | 185 | 13 |
| Gothic II: militia, paladins | 172 | 7 |
| Gothic II: mercenaries, dragon hunters | 170 | 5 |
| Gothic II: monastery | 185 | 19 |
| Gothic I: Old Camp, New Camp | 44 | 0 |
| Gothic I: Brotherhood | 46 | 2 |

No quest is left that nobody can begin. In Gothic I nearly everything begins before the choice of a camp.

`tools/reader` (Rust) does all this from the files of the game: `cargo run --release -- report g2`. One pass takes about 0.02 s for Gothic II and 0.2 s for Archolos, all of them together 0.25 s and 2 s on 16 threads.

Not exact: quests that begin with an item come out too early when the item lies in a place that opens later. The table of places corrects those by title. In Archolos the number in the name of the topic counts as well.

**A mark above a person** follows the talks of the same person (`src/Script.cpp`, without the engine): a dialog that begins a quest may need others with the same person first, up to eight. Answers in between are not followed. What a dialog sets counts for the next one.

**Jobs:** some work lies inside a quest that is already in the journal, like the sword for Whistler. The reader finds the variables that one dialog sets to *running* and another one to *success*, and writes them down as `J` rows in `core/web`: 21 in Gothic I, 37 in Gothic II, 2 in Archolos. They get the same marks and sounds, but are neither in the window nor in any count.

### 5.6 Places

A person belongs to the place where the daily routine puts them for most hours. Somebody who waits outside of the map gets the first later routine that is on it. The names of waypoints begin with the place (`NW_CITY_HABOUR_`, `PARTM5_CITYHALL_`, `SLUMS_`). `data/places-*.txt` turns them into names for people. The districts of Archolos have the names that the game itself uses in its books and for its city guides.

| | Quests with a place |
|---|---|
| Archolos | 186 of 198 |
| Gothic II | 198 of 198, 8 of them by hand |
| Gothic I | 46 of 46, 1 by hand |

### 5.7 The small map

`src/Relief.cpp`, without the engine, and `src/Chart.cpp`:

- **Outside:** the whole world from above, drawn once after a load from its polygons (2048 x 2048, 2 MB, 0.2 to 0.3 s).
- **Below a roof** (eight of nine rays to the sky end at something, until fewer than six do): 72 m around the hero, 512 x 512. From the floor of the hero it goes on wherever somebody can walk: steps up to 55 cm, 1.6 m of room, not through walls. So a door or stairs lead on, and what lies above is left out. Collecting the polygons is spread over 25 pictures, the rest runs in a thread of its own. A new one comes when the hero is 9 m from its middle or on another floor.
- Known limits: a room that only a closed part of the world leads to stays dark until the hero is in it. Doors are open for the map. Under the sky only what lies highest is seen, also below a bridge.

## 6. Files

### 6.1 Settings

`System\Gothic.ini`, section `[QUESTIE]`:

| Entry | Default | |
|---|---|---|
| `Enabled` | `1` | |
| `ReplaceJournal` | `1` | the key of the journal opens Questie |
| `Key` | `J` | a second key, empty = none |
| `Tracker` | `1` | the tracked quest on the screen |
| `MouseSpeed` | `1.0` | |

The language is that of the scripts: Polish or English.

### 6.2 Own data

**Files of the game are never changed.**

- `System\Questie\heroes.json`: **all heroes in one file.** For each one: name, guild, chapter, time played, the journal with the time of each thought, own threads, how much was told about a quest, the tracked quest.
- `QUESTIE.SAV` in the folder of each save: the number of the hero, then a line `places` and the places where they have been. The plugin writes it into the folder of the running game (`current`), after a load and with every new place, and the game copies it into each save. So an earlier save never has places from later. A save without that line is from an older version: then the places of the quests in the journal and the one where the hero stands are known at once. The names are the Polish ones in every language. So nothing has to be done while saving, which also suits the background saving of zFastSaveLoad.

Which hero is it?

| | |
|---|---|
| New game | A new hero at the first save |
| Save with `QUESTIE.SAV` | The one in it |
| Save from before the plugin | The hero whose journal is the beginning or the continuation of this one, otherwise a new one |
| An older save of a hero is loaded | The same hero. Own threads stay, thoughts from later are hidden and come back |

Without the file nothing breaks. A `heroes.json` that cannot be read is put aside as `heroes.broken`. The level of spoilers is kept in `heroes.json`.

## 7. Limits

| | Limit | Measured |
|---|---|---|
| Open, some quests | 3 ms of each picture | 0.3 ms, with GD3D11 0.9 ms |
| Open, all quests | 3 ms | 0.9 ms, **with GD3D11 5.7 ms**: the tested version draws nothing but single polygons |
| Start | no stutter | 75 ms, once while loading |
| Small map in a picture | 1.5 ms | up to 1.4 ms while it collects a room, otherwise nothing that can be measured |
| Memory | 20 MB | about 18 MB, and 3 MB for the small map |
| Renderers | DXVK and GD3D11 | both tested |
| Screens | from 1280 x 720, and 21:9 | 1920 x 1080 in the game, others only in pictures |
| Other plugins | zFastSaveLoad, zLockpick, zVisuals, zUtilities, Hedin Quick Loot, ItemMap | loading with zFastSaveLoad and zLockpick. **Saving with zFastSaveLoad not yet**: in the test copy it hangs without Questie as well |

## 8. When it is done (version 0.1)

| | | |
|---|---|---|
| 1 | Every topic of the journal is in Questie with the same status and the same entries | tested in the core, not yet against an early and a late save of each game |
| 2 | In the levels *None* and *Hints* no title of an unknown quest can be found in any view, message or search | tested for all three games: everything that is written is compared (`core/tests`) |
| 3 | 50 threads of each game (in Gothic I all) are checked by hand, 95 % of *opens* and *needed* are right | **open** for Gothic I and Archolos, about 60 looked at in Gothic II |
| 4 | No two circles or titles lie on each other in the web with all quests | done. From far away only names with enough room are shown |
| 5 | A save made with the plugin is the same as one made without it, except for `QUESTIE.SAV` | **open** |
| 6 | 30 loads with the window open and closed, without a crash | 30 in Gothic II and in Gothic I, 16 in Archolos. Changes of the level **open** |
| 7 | The limits of section 7 are measured | done |
| 8 | *Ready* is right: 30 quests that are called ready can be begun, 30 others are refused | **open**, only the list of a new game was looked at |
| 9 | Heroes stay apart, also after copying a save and with zFastSaveLoad | tested in the core and with one save, **open** with zFastSaveLoad |
| 10 | Warnings (3.6) | **not built** |
| 11 | English: names of places and titles | built, not seen in an English game. Names of people without a name of their own stay Polish |

## 9. Order of work

| Step | Result to look at |
|---|---|
| 1. Reader | A list of all quests of the three games with place, chapter, factions and threads as a text file. **Decides whether threads, chapters and factions are good enough** |
| 2. Window | Journal and grid in the game, mouse and keys, settings |
| 3. Web | Places, moving, zoom, page of a quest |
| 4. Spoilers | The three levels, hints by place, counts by faction, warnings, "Lately" |
| 5. Heroes | One file for all, own threads |
| 6. Playing | Tracked quest |
| 7. Tests and release 0.1 | GitHub and Nexus, after an OK |

**Later:** places of quests on the map, marks above people, quests that end with the chapter, notes of the player, the web as a picture.

## 10. Risks

| Risk | What then |
|---|---|
| Too few or wrong threads | Known after step 1. The additions by hand grow, or the web shows only groups by place |
| A web of 198 quests is hard to read | It opens around the current quest. Names appear when zoomed in |
| Archolos does things in its own way (LeGo, script hooks) | Its calls to `Log_CreateTopic` and `LOG_SETSTATUS` were found. Texts put together while playing are only known when they appear |
| Mouse in a game without a cursor | The plugin draws one and keeps the input to itself while open. Everything also works with keys |
| The second key is taken by another plugin | It can be changed or left empty. The key of the journal works anyway |
| "Can begin" is wrong, and a player searches in vain | The window says "up to". Quests that depend on something unknown are not called ready |
| Another plugin replaces the journal as well | It is written to the log, and `ReplaceJournal=0` leaves it alone |

## 11. Decided

| | |
|---|---|
| Journal | Questie replaces it, the old one stays within reach |
| Heroes | One file, chosen by the save, no list |
| Hints | Counts by chapter and faction, and by place without a name |
| Places | A part of a city, one farm, one camp. Not a house |
| What a hint counts | Only what can begin at this moment |
