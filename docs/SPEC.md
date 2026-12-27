# gothic-union-questie: specification

Status: second draft, 2026-12-27. Nothing is built yet. The look and the behaviour are shown in the [mock-up](mockup.html).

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
| Certain, likely | How a thread was found, see 5.3 |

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

### 3.9 Heroes

Everybody who was played is in a list: name, guild, chapter, time played, last day. Choosing one shows their web, grid and journal as they were in their last save. It is only for looking, and a mark says so.

A hero gets the name of the guild and a number. It can be changed.

## 4. Spoilers

| | None (default) | Hints | Full |
|---|---|---|---|
| Known quests | all | all | all |
| Unknown quests | nothing, not even their number | how many can begin, by place (4.1). No names | all, with names |
| Counts | no | left in this chapter, for each faction (4.2) | the same, for all chapters |
| Threads | between known quests | between known quests | all |
| How to start, what follows | no | step by step (4.1) | yes |

- Full spoilers ask once for each start of the game.
- *Reveal only this quest* shows one quest completely. It stays revealed.
- *Whole* fits the known quests, so that empty space does not hint at anything.
- What another hero knows does not count for this one.

**Rule for the code:** all views get their quests from one function that applies the level. No view reads the full list itself.

### 4.1 Hints by place

"In the harbour you can begin 2 quests now."

| Where | What it looks like |
|---|---|
| Web | A blue diamond for each place, with the number |
| Grid | The number below the name of the place |
| While playing | A short message when the hero comes into the place, once for each number. Can be switched off |

The place is as exact as a part of a city or one farm, never a house or a person. A quest with an unknown place counts for the region, for example "somewhere in Khorinis".

Each quest behind the number has its own steps. The player decides after each one:

1. A quest can begin here
2. Who to talk to
3. What it is called
4. How it begins
5. Everything, as with *reveal*

### 4.2 Counts by faction

For the chapter of the hero and all before it: how many unknown quests can still be begun, once for each faction. Before the choice all factions are shown side by side, afterwards the others are crossed out.

These numbers are calculated from the state of the hero at this moment. A quest that is over or has been missed does not count. They are upper limits: what depends on a fight, on the time of day or on an item counts as possible. The window says "up to".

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
| Place | The waypoint where that person spends most of the day (5.6) |
| Chapter | The first one in which the dialog can happen (5.5). In Archolos the number in the name of the topic, which all 198 have |
| Faction | The factions with which the dialog can happen (5.5). In Archolos also the letters in the name of the topic |

Helper functions are found by what they call, not by a list of names, so that other mods work as well.

### 5.3 Threads

| Kind | Found by | |
|---|---|---|
| Leads to | A dialog of quest B needs a dialog of quest A (`Npc_KnowsInfo`), or a variable that only quest A sets | certain |
| Leads to | The variable is set by two quests | likely |
| Excludes | The end of A sets a value (guild, choice) that the conditions of B rule out | certain, if all ways to B are closed |

Variables that say something about the player in general do not make a *leads to* thread. A first test linked 30 quests to "one of the mercenaries" because they all ask for the guild.

A file `System\Questie\<name>.txt` can add, correct and remove threads, places and chapters. One for each of the three games comes with the plugin. Gothic I needs it most: the test found only 12 threads there, against 138 in Gothic II and 70 in Archolos.

### 5.4 Position in the web

Calculated once from **all** quests, whatever the spoiler level: groups by place, chapters from left to right, threads short, circles and titles never on top of each other. The same input always gives the same web.

### 5.5 What can begin

The plugin works out the conditions of the dialogs by itself. It never calls the scripts for that, because a condition may change something.

A value can be a number, one of several numbers, or anything. The guild and the chapter are given, `Npc_KnowsInfo` and the variables come from what can have happened before, everything else is "anything". This is repeated until no new dialog becomes possible.

- **With the values of the running game:** what can begin now (*ready*), and what can still happen for each faction.
- **With an empty game:** chapter and factions of each quest.

A prototype did this for all dialogs of Gothic II in less than half a second for all factions and chapters:

| Gothic II | Quests that can be begun | Only there |
|---|---|---|
| Militia, paladins | 177 | 5 |
| Mercenaries, dragon hunters | 175 | 3 |
| Monastery | 189 | 17 |

The names of those 25 quests are right. Not good yet:

- **Chapters come out too early** for quests in worlds that open later (Jharkendar, the Valley of Mines, Irdorath). The world of the person has to count as well.
- **Gothic I** has only 2 quests that the prototype gives to one side. 10 of its 46 are created outside of dialogs.
- **Archolos** decides less with the guild: 2 and 2. The names of the topics speak for about 10 and 9. Step 1 has to show which is right.

### 5.6 Places

A person belongs to the place where the daily routine puts them for most hours, otherwise to where they are put into the world. The names of waypoints begin with the place (`NW_CITY_HABOUR_`, `PARTM5_CITYHALL_`, `SLUMS_`). A table for each game turns them into names for people.

| | Quests with a place |
|---|---|
| Archolos | 163 of 198 |
| Gothic II | 184 of 198 |
| Gothic I | 36 of 46 |

The rest begins with a book, an item or an event. Those get a place by hand or stay "somewhere".

## 6. Files

### 6.1 Settings

`System\Gothic.ini`, section `[QUESTIE]`:

| Entry | Default | |
|---|---|---|
| `Enabled` | `1` | |
| `ReplaceJournal` | `1` | the key of the journal opens Questie |
| `Key` | `J` | a second key, empty = none |
| `Spoilers` | `0` | 0 none, 1 hints, 2 full |
| `Messages` | `1` | the message about a new thought |
| `PlaceHints` | `1` | the message about quests in a place, only with hints |
| `Tracker` | `1` | the tracked quest on the screen |

The language is that of the scripts: Polish or English.

### 6.2 Own data

**Files of the game are never changed.**

- `System\Questie\heroes.json`: **all heroes in one file.** For each one: name, guild, chapter, time played, the journal with the time of each thought, own threads, revealed quests, the tracked quest.
- `QUESTIE.SAV` in the folder of each save, next to the files of the game: only the number of the hero. zUtilities and Hedin Quick Loot keep files there in the same way (`ZUTILITIES.SAV`, `AUTO_QUICK_LOOT.SAV`). It goes along when a save is copied.
- `System\Questie\web-<hash of the scripts>.bin`: what was read from the scripts. Can be deleted.

Which hero is it?

| | |
|---|---|
| New game | A new hero at the first save |
| Save with `QUESTIE.SAV` | The one in it |
| Save from before the plugin | The hero whose journal is the beginning or the continuation of this one, otherwise a new one |
| An older save of a hero is loaded | The same hero. Own threads stay, thoughts from later are hidden and come back |

Without the file nothing breaks: it is a new hero, and two heroes can be joined by hand.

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
2. In the levels *None* and *Hints* no title, of an unknown quest that the player has not asked for can be found in any view, message or search. Tested by comparing everything that is drawn with what the player knows.
3. 50 threads of each game (in Gothic I all) are checked by hand. Of the *certain* ones at least 95 % are right. Otherwise they are called *likely*.
4. No two circles or titles overlap in the web with all quests.
5. A save made with the plugin is the same as one made without it.
6. 30 loads and level changes with the window open and closed, without a crash.
7. The limits of section 7 are measured, not estimated.
8. *Ready* is right: in each game 30 quests that the plugin calls ready are begun by a test player, and 30 that it does not are refused.
9. Two heroes with several saves each stay apart, also after copying a save and with background saving of zFastSaveLoad.

## 9. Order of work

| Step | Result to look at |
|---|---|
| 1. Reader | A list of all quests of the three games with place, chapter, factions and threads as a text file. **Decides whether threads, chapters and factions are good enough** |
| 2. Window | Journal and grid in the game, mouse and keys, settings |
| 3. Web | Places, moving, zoom, page of a quest |
| 4. Spoilers | The three levels, hints by place, counts by faction, warnings, "Where was I?" |
| 5. Heroes | One file for all, the list, own threads |
| 6. Playing | Tracked quest, messages |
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
| Heroes | One file, each hero can be looked at |
| Hints | Counts by chapter and faction, and by place without a name |

## 12. Open questions

1. How exact is a place? The specification says a part of a city or one farm.
2. Should a hint count quests that the hero can only begin later in the same chapter?
