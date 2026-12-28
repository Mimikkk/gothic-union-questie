// The Rust part, see core/src/ffi.rs
#pragma once

struct QuestieCore;
struct QuestieStatus { int guild, chapter, day, hour, minute; };
// the same as D3DTLVERTEX
struct QuestieVertex { float x, y, z, rhw; unsigned color, specular; float u, v; };
// somebody with a mark: 0 = "!", 1 = "?"; direction and meters from the hero; `flat`: meters without the height; above their head on the screen, size 0 = not to be seen
// kind: 1 = a new quest, 2 = one can be finished, 4 = one goes on. They can be added
struct QuestieMark { int kind; float angle, far_, x, y, size, flat; };
enum QuestieKey { QK_CLOSE, QK_TAB, QK_ENTER, QK_UP, QK_DOWN, QK_LEFT, QK_RIGHT, QK_BACK, QK_IN, QK_OUT, QK_VIEW, QK_FOCUS = QK_VIEW + 4, QK_PAGEUP, QK_PAGEDOWN, QK_SHUT, QK_VIEW5 };

extern "C" {
  QuestieCore* questie_new(const char* game, int polish, float height, const char* file);
  void questie_status(QuestieCore*, const QuestieStatus*);
  void questie_title(QuestieCore*, const char* code, const char* title);
  void questie_topic(QuestieCore*, const char* title, const char* code, int note, int status);
  void questie_entry(QuestieCore*, const char* entry);
  void questie_journal(QuestieCore*);
  // for tests: compares the topics that were just told with what is shown, gives the number of differences
  unsigned questie_check(QuestieCore*, char* to, unsigned room);
  // `progress`: what questie_progress gave when the save was made, empty = nothing
  void questie_load(QuestieCore*, const char* progress);
  // the hero and the places where they have been, for a file next to each save
  const char* questie_progress(const QuestieCore*);
  void questie_new_game(QuestieCore*);
  // writes all heroes into the file
  void questie_save(QuestieCore*);
  // number of the hero
  unsigned questie_hero(const QuestieCore*);
  void questie_show(QuestieCore*);
  void questie_hide(QuestieCore*);
  int questie_is_open(const QuestieCore*);
  int questie_is_typing(const QuestieCore*);
  void questie_mouse(QuestieCore*, float x, float y, int down, float wheel);
  void questie_hold(QuestieCore*, int ctrl);
  void questie_key(QuestieCore*, int key);
  void questie_char(QuestieCore*, unsigned letter);
  void questie_spoilers(QuestieCore*, int level);
  const QuestieVertex* questie_frame(QuestieCore*, float w, float h, float seconds, int tracker, unsigned* count);
  float questie_scale(const QuestieCore*);
  unsigned questie_atlas_size(const QuestieCore*);
  // hints: the dialogs that begin quests, those that can begin now, and where the hero is
  int questie_hints(const QuestieCore*);
  const char* questie_dialog(const QuestieCore*, unsigned number, int* quest);
  void questie_ready(QuestieCore*, const int* quests, unsigned count);
  // nothing is shown. 1 when questie_progress has changed
  int questie_walk(QuestieCore*, const char* waypoint);
  // a job below a quest: part 0 is the variable with its state, the others are the dialogs that begin it, nullptr = no more
  const char* questie_job(const QuestieCore*, unsigned number, unsigned part);
  // the states of all jobs, for the sounds
  void questie_jobs(QuestieCore*, const int* states, unsigned count);
  // 1 when the journal has the quest
  int questie_known(const QuestieCore*, int quest);
  // 1 when it goes on
  int questie_going(const QuestieCore*, int quest);
  // 1 = compass, 2 = marks above people, 4 = small map
  int questie_wants(const QuestieCore*);
  // the sound for what has changed in the journal: 0 = none, 1 = a quest is taken, 2 = one is done. Only once for each change
  int questie_sound(QuestieCore*);
  // for tests: the same as the switches in the settings
  void questie_want(QuestieCore*, int what);
  void questie_around(QuestieCore*, int show, float heading, float top, const QuestieMark* marks, unsigned count);
  // the small map: where the hero is on the picture of the ground (0 to 1), how much of it a meter is, where the hero looks, the meters to the edge of the map that fit this
  // place, and how many the picture has. have 0 = no picture
  void questie_chart(QuestieCore*, int have, float u, float v, float meter, float facing, float view, float most);
  // 1 = closer, -1 = away, 0 = as it was at first
  void questie_chart_zoom(QuestieCore*, int step);
  // what has to be drawn with that picture, after questie_frame and before its triangles
  const QuestieVertex* questie_chart_picture(const QuestieCore*, unsigned* count);
  // names of the files that the core wants from the game, before questie_new
  const char* questie_wanted(const char* game, unsigned number);
  void questie_file(const char* name, const unsigned char* bytes, unsigned size);
  void questie_atlas(const QuestieCore*, unsigned char* to);
  void questie_atlas_done(QuestieCore*);
  // a mistake in the core does not end the game: its text, once
  unsigned questie_error(char* to, unsigned room);
}
