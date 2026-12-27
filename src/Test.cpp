// Tests inside the real game, switched on by the environment variable ZQUESTIE_TEST: the path of a file with one step in each line.
//   load <slot> | save <slot> | wait <frames> | open | press <key code> | mouse <x> <y> (parts of the screen) | click <x> <y> | drag <x> <y>
//   key <scan code> | move <x> <y> | button <1 or 0> | wheel <n>: the real ones, through Windows
//   type <text> | fill <lines> <file> | shot <name> | time | spoil <level> | topic <title>;<entry> | journal | memory | quit
#include <Windows.h>
#include <Psapi.h>
#include <Union/Hook.h>
#include <ZenGin/zGothicAPI.h>
#include "Questie.h"
#include <cstdio>
#include <string>
#include <vector>

namespace ENGINE {

struct Step { std::string op, rest; };

static std::vector<Step>& Steps() {
  static std::vector<Step> steps = [] {
    std::vector<Step> all;
    char path[MAX_PATH] = {}, line[600];
    if (!GetEnvironmentVariableA("ZQUESTIE_TEST", path, sizeof(path))) return all;
    FILE* f = fopen(path, "rb");
    if (!f) { Log("TEST !!! no file %s", path); return all; }
    while (fgets(line, sizeof(line), f)) {
      std::string s = line;
      while (!s.empty() && (s.back() == '\n' || s.back() == '\r')) s.pop_back();
      if (s.empty() || s[0] == '#') continue;
      const size_t gap = s.find(' ');
      all.push_back({ s.substr(0, gap), gap == std::string::npos ? "" : s.substr(gap + 1) });
    }
    fclose(f);
    Log("TEST %u steps", (unsigned)all.size());
    g_testing = !all.empty();
    return all;
  }();
  return steps;
}

// The main menu does not open in a test: the first step is a load or "new", as if the player had chosen it there
int __fastcall RunMenu_h(void*, void*);
static auto Hook_RunMenu = Union::CreateHook((void*)At(0x004CEC30, 0x004DB9A0), &RunMenu_h, Union::HookType::Hook_Detours);
static size_t g_at = 0;
int __fastcall RunMenu_h(void* self, void* edx) {
  auto& steps = Steps();
  if (g_at || steps.empty() || !gameMan) return Hook_RunMenu(self, edx);
  const Step s = steps[g_at++];
  Log("TEST %s %s from the main menu", s.op.c_str(), s.rest.c_str());
  if (s.op == "load" && gameMan->menu_load_savegame) gameMan->menu_load_savegame->m_selSlot = atoi(s.rest.c_str());
  zoptions->WriteString(zSTRING("INTERNAL"), "menuAction", zSTRING(s.op == "new" ? "NEW_GAME" : "SAVEGAME_LOAD"), 0);
  // whoever called it ignores the result
  return 0;
}

static void Move(const std::string& s) {
  float x = 0.5f, y = 0.5f;
  sscanf(s.c_str(), "%f %f", &x, &y);
  g_mouseX = x * zrenderer->vid_xdim;
  g_mouseY = y * zrenderer->vid_ydim;
}

// a key that is held down for some pictures
static INPUT g_up{};

void Test_OnFrame() {
  static int wait = 200;
  static int part = 0;
  static float sum = 0, most = 0;
  static int measured = 0;
  auto& steps = Steps();
  if (steps.empty() || g_at >= steps.size()) return;
#if !defined(__G1)
  // pictures that the game calculates after a load without showing them
  if (ogame->m_bWorldEntered) return;
#endif
  if (measured > 0) {
    sum += g_drawTime;
    most = (std::max)(most, g_drawTime);
    if (--measured == 0) Log("TEST drawing: %.3f ms on average, %.3f ms at most", sum / 200, most);
    return;
  }
  static bool shown = false;
  if (!shown) {
    shown = true;
    // a window that did not get the focus at the start is minimized
    HWND w = FindWindowA("DDWndClass", nullptr);
    if (w && IsIconic(w)) { ShowWindow(w, SW_RESTORE); SetForegroundWindow(w); wait = 200; }
  }
  if (wait > 0) {
    if (--wait == 4 && g_up.ki.wScan) { g_up.ki.dwFlags |= KEYEVENTF_KEYUP; SendInput(1, &g_up, sizeof(g_up)); g_up = {}; }
    return;
  }
  const Step s = steps[g_at];
  wait = 5;
  // a click takes some pictures: move, press, let go
  if (s.op == "click") {
    if (part == 0) Move(s.rest);
    g_testButton = part == 1;
    if (++part < 3) return;
    part = 0;
  } else if (s.op == "drag") {
    if (part == 0) g_testButton = true;
    if (part == 1) Move(s.rest);
    if (part == 2) g_testButton = false;
    if (++part < 4) return;
    part = 0;
  }
  g_at++;
  if (s.op == "wait") wait = atoi(s.rest.c_str());
  else if (s.op == "load") { Log("TEST load %s", s.rest.c_str()); wait = 150; gameMan->Read_Savegame(atoi(s.rest.c_str())); }
  else if (s.op == "save") { Log("TEST save %s", s.rest.c_str()); wait = 60; gameMan->Write_Savegame(atoi(s.rest.c_str())); }
  else if (s.op == "open") { ShowQuestie(); Log("TEST open %d, the game stands still %d", questie_is_open(Core()), ogame->IsOnPause()); wait = 60; }
  else if (s.op == "press") Press((int)strtol(s.rest.c_str(), nullptr, 0));
  else if (s.op == "mouse") Move(s.rest);
  else if (s.op == "spoil") questie_spoilers(Core(), atoi(s.rest.c_str()));
  else if (s.op == "type") for (char c : s.rest) questie_char(Core(), (unsigned char)c);
  else if (s.op == "time") { measured = 200; sum = most = 0; }
  else if (s.op == "shot") { const std::string name = "zQuestie-" + s.rest + ".bmp"; Log("TEST picture %s: %d", name.c_str(), SavePicture(name.c_str())); }
  else if (s.op == "journal") {
    oCLogScreen* old = nullptr;
    // as the game does it: the hook decides
    ((void(__thiscall*)(void*))At(0x00477EC0, 0x0047F3E0))(&old);
    Log("TEST journal key: open %d", questie_is_open(Core()));
    wait = 30;
  }
  else if (s.op == "topic") {
    const size_t cut = s.rest.find(';');
    const zSTRING title(s.rest.substr(0, cut).c_str()), entry(s.rest.substr(cut + 1).c_str());
    for (auto* n = oCLogManager::GetLogManager().m_lstTopics.GetNextInList(); n; n = n->GetNextInList()) {
      if (n->GetData() && n->GetData()->m_strDescription == title) { n->GetData()->AddEntry(entry); Log("TEST entry added"); }
    }
  }
  // fills the journal from a file like docs\example-g2.txt: code|active, done, fail or note|entry
  else if (s.op == "fill") {
    char path[400] = {}, line[900];
    int most = 1000;
    sscanf(s.rest.c_str(), "%d %399[^\n]", &most, path);
    auto& list = oCLogManager::GetLogManager().m_lstTopics;
    FILE* f = fopen(path, "rb");
    if (!f) Log("TEST !!! no file %s", path);
    for (int n = 0; f && n < most && fgets(line, sizeof(line), f); n++) {
      std::string l = line;
      while (!l.empty() && (l.back() == '\n' || l.back() == '\r')) l.pop_back();
      const size_t a = l.find('|'), b = l.find('|', a + 1);
      if (b == std::string::npos) continue;
      // the file is UTF-8, the game is not
      wchar_t wide[900];
      char text[900];
      auto local = [&](const std::string& u) {
        MultiByteToWideChar(CP_UTF8, 0, u.c_str(), -1, wide, 900);
        WideCharToMultiByte(1250, 0, wide, -1, text, 900, nullptr, nullptr);
        return zSTRING(text);
      };
      const std::string code = l.substr(0, a), state = l.substr(a + 1, b - a - 1);
      zCPar_Symbol* symbol = parser->GetSymbol(zSTRING(("TOPIC_" + code).c_str()));
      if (!symbol) symbol = parser->GetSymbol(zSTRING(code.c_str()));
      const zSTRING title = symbol && symbol->stringdata ? symbol->stringdata[0] : local(code);
      oCLogTopic* topic = nullptr;
      for (auto* i = list.GetNextInList(); i; i = i->GetNextInList()) if (i->GetData() && i->GetData()->m_strDescription == title) topic = i->GetData();
      if (!topic) {
        topic = new oCLogTopic;
        topic->m_strDescription = title;
        topic->m_enuSection = state == "note" ? oCLogTopic::zELogSection_Notes : oCLogTopic::zELogSection_Missions;
        list.Insert(topic);
      }
      topic->m_enuStatus = (oCLogTopic::zELogTopicStatus)(state == "done" ? 2 : state == "fail" ? 3 : 1);
      topic->AddEntry(local(l.substr(b + 1)));
    }
    if (f) fclose(f);
    Log("TEST journal filled");
    wait = 60;
  }
  // with the real keyboard and mouse, through Windows: the window of the game needs the focus
  else if (s.op == "key") {
    const int scan = (int)strtol(s.rest.c_str(), nullptr, 0);
    INPUT i{};
    i.type = INPUT_KEYBOARD;
    i.ki.wScan = (WORD)(scan & 0x7F);
    i.ki.dwFlags = KEYEVENTF_SCANCODE | (scan & 0x80 ? KEYEVENTF_EXTENDEDKEY : 0);
    SendInput(1, &i, sizeof(i));
    g_up = i;
    wait = 8;
  }
  else if (s.op == "move" || s.op == "button" || s.op == "wheel") {
    g_testing = false;
    INPUT i{};
    i.type = INPUT_MOUSE;
    int x = 0, y = 0;
    sscanf(s.rest.c_str(), "%d %d", &x, &y);
    i.mi.dx = x;
    i.mi.dy = y;
    i.mi.dwFlags = s.op == "move" ? MOUSEEVENTF_MOVE : s.op == "wheel" ? MOUSEEVENTF_WHEEL : x ? MOUSEEVENTF_LEFTDOWN : MOUSEEVENTF_LEFTUP;
    if (s.op == "wheel") { i.mi.dx = 0; i.mi.mouseData = (DWORD)(x * WHEEL_DELTA); }
    if (s.op == "button") i.mi.dx = 0;
    SendInput(1, &i, sizeof(i));
    wait = 8;
  }
  else if (s.op == "where") Log("TEST mouse at %.0f %.0f, open %d", g_mouseX, g_mouseY, questie_is_open(Core()));
  else if (s.op == "memory") {
    PROCESS_MEMORY_COUNTERS_EX m{};
    K32GetProcessMemoryInfo(GetCurrentProcess(), (PROCESS_MEMORY_COUNTERS*)&m, sizeof(m));
    Log("TEST memory %u MB, hero %u, open %d", (unsigned)(m.PrivateUsage >> 20), questie_hero(Core()), questie_is_open(Core()));
  }
  else if (s.op == "goto") {
    // like the command of the console
    oCNpc::player->BeamTo(zSTRING(s.rest.c_str()));
    if (zCWaypoint* w = ogame->GetGameWorld()->wayNet->GetNearestWaypoint(oCNpc::player->GetPositionWorld())) Log("TEST now near %s", w->name.ToChar());
    wait = 30;
  }
  else if (s.op == "state") Log("TEST open %d, the game stands still %d, drawn %d times, talk is over %d", questie_is_open(Core()), ogame->IsOnPause(), g_drawn, oCInformationManager::GetInformationManager().HasFinished());
  else if (s.op == "quit") { Log("TEST done"); ExitProcess(0); }
  else if (s.op != "click" && s.op != "drag") Log("TEST !!! unknown step %s", s.op.c_str());
}

} // namespace ENGINE
