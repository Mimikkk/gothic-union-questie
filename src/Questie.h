#pragma once
#include "Engine.h"
#include "Core.h"
#include <functional>

namespace ENGINE {
  void Log(const char* format, ...);
  // Picture.cpp: draws triangles with the atlas of the core
  bool DrawPicture(QuestieCore* core, const QuestieVertex* v, unsigned count);
  // the same with another texture, and one that is filled in memory first. format: zTRnd_TextureFormat
  bool DrawTriangles(zCTexture* texture, const QuestieVertex* v, unsigned count);
  zCTexture* MakeTexture(int size, int format, const std::function<void(unsigned char*)>& write);
  // Chart.cpp: the small map. The first before the world is drawn, the second before the frame around it
  bool ScreenOf(oCNpc* p, float& x, float& y);
  void TellChart(QuestieCore* core);
  void DrawChart(QuestieCore* core);
  // writes what is on the screen into a file, for tests
  bool SavePicture(const char* path);
  // Plugin.cpp
  QuestieCore* Core();
  void ShowQuestie();
  // for tests: an empty journal for a hero that nobody knows, and the journal of the game compared with what Questie shows
  void NewHero();
  unsigned CheckJournal(char* to, unsigned room);
  void Press(int key);
  extern float g_mouseX, g_mouseY;
  extern bool g_testButton, g_testing;
  extern float g_drawTime;
  // milliseconds of the last search for marks, which is no part of drawing
  extern float g_lookTime;
  extern int g_drawn;
  // Wheel.cpp: notches of the wheel since the last call, and for tests: as if the mouse had sent them
  float TakeWheel();
  void TestWheel(int notches);
  void TestKept(int notches);
  float TestTook();
  // Ready.cpp
  // Several can be true for one person: a new quest, one that can be finished, one that goes on
  enum Mark { MARK_NONE = 0, MARK_BEGIN = 1, MARK_END = 2, MARK_GOING = 4 };
  void Ready_Reset();
  void TellReady(QuestieCore* core, bool whole);
  // the jobs that no topic of the journal stands for
  void TellJobs(QuestieCore* core);
  bool TellPlace(QuestieCore* core);
  // a part of the work with every picture: who can end a quest that is in the journal
  void LookForEnds(QuestieCore* core);
  // whether this person has a quest for the hero or waits for the end of one
  int MarkOf(oCNpc* npc);
  // for tests: what is known about the people around the hero
  void LogAround();
  // Around.cpp: compass and marks. The first before the world is drawn, the second before the picture is made
  void LookAround(QuestieCore* core);
  void TellAround(QuestieCore* core, bool show);
  void Around_Reset();
  // Sound.cpp: 1 = a quest is taken, 2 = one is done, 0 = nothing. Comes back at once
  void PlayTone(int tone);
  // Test.cpp
  void Test_OnFrame();
}
