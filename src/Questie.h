#pragma once
#include "Engine.h"
#include "Core.h"

namespace ENGINE {
  void Log(const char* format, ...);
  // Picture.cpp: draws triangles with the atlas of the core
  bool DrawPicture(QuestieCore* core, const QuestieVertex* v, unsigned count);
  // writes what is on the screen into a file, for tests
  bool SavePicture(const char* path);
  // Plugin.cpp
  QuestieCore* Core();
  void ShowQuestie();
  void Press(int key);
  extern float g_mouseX, g_mouseY;
  extern bool g_testButton, g_testing;
  extern float g_drawTime;
  extern int g_drawn;
  // Ready.cpp
  void Ready_Reset();
  void TellReady(QuestieCore* core);
  void TellPlace(QuestieCore* core);
  // Test.cpp
  void Test_OnFrame();
}
