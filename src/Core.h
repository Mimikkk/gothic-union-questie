// The Rust part, see core/src/ffi.rs
#pragma once

struct QuestieCore;
struct QuestieStatus { int guild, chapter, day, hour, minute; };
// the same as D3DTLVERTEX
struct QuestieVertex { float x, y, z, rhw; unsigned color, specular; float u, v; };
enum QuestieKey { QK_CLOSE, QK_TAB, QK_ENTER, QK_UP, QK_DOWN, QK_LEFT, QK_RIGHT, QK_BACK, QK_IN, QK_OUT, QK_VIEW };

extern "C" {
  QuestieCore* questie_new(const char* game, int polish, float height, const char* file);
  void questie_status(QuestieCore*, const QuestieStatus*);
  void questie_title(QuestieCore*, const char* code, const char* title);
  void questie_topic(QuestieCore*, const char* title, const char* code, int note, int status);
  void questie_entry(QuestieCore*, const char* entry);
  void questie_journal(QuestieCore*);
  void questie_load(QuestieCore*, unsigned hero);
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
  void questie_key(QuestieCore*, int key);
  void questie_char(QuestieCore*, unsigned letter);
  void questie_spoilers(QuestieCore*, int level);
  const QuestieVertex* questie_frame(QuestieCore*, float w, float h, float seconds, int tracker, int messages, unsigned* count);
  float questie_scale(const QuestieCore*);
  unsigned questie_atlas_size(const QuestieCore*);
  // hints: the dialogs that begin quests, those that can begin now, and where the hero is
  int questie_hints(const QuestieCore*);
  const char* questie_dialog(const QuestieCore*, unsigned number, int* quest);
  void questie_ready(QuestieCore*, const int* quests, unsigned count);
  void questie_walk(QuestieCore*, const char* waypoint);
  // names of the files that the core wants from the game, before questie_new
  const char* questie_wanted(const char* game, unsigned number);
  void questie_file(const char* name, const unsigned char* bytes, unsigned size);
  void questie_atlas(const QuestieCore*, unsigned char* to);
  // a mistake in the core does not end the game: its text, once
  unsigned questie_error(char* to, unsigned room);
}
