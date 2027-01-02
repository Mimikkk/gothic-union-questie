// Tests inside the real game, switched on by the environment variable ZQUESTIE_TEST: the path of a file with one step in each line.
//   load <slot> | key-journal | tab <times> [min] | purge | hog <MB> | save <slot> | wait <frames> | open | press <key code> | mouse <x> <y> (parts of the screen) | glide <x> <y> <pictures> | click <x> <y> | drag <x> <y>
//   key <scan code> | move <x> <y> | button <1 or 0> | wheel <n>: the real ones, through Windows
//   spin <notches of the wheel> | kept <notches> | told <notches> | took | type <text> | clear | fill <lines> <file> | more <lines> <file> | expect <lines> <file> | hero <keep, is or not> <name> | shot <name> | time | spoil <level> | topic <title>;<entry> | journal | memory | quit
//   zoom <1, -1 or 0> | set <variable> <number or day> | tell <dialog> | give <item> <number>
#include <Windows.h>
#include <Psapi.h>
#include <Union/Hook.h>
#include <ZenGin/zGothicAPI.h>
#include "Questie.h"
#include <algorithm>
#include <cstdio>
#include <string>
#include <vector>

namespace ENGINE {

struct Step {
  std::string op, rest;
};

static std::vector<Step>& Steps() {
  static std::vector<Step> steps = [] {
    std::vector<Step> all;
    char path[MAX_PATH] = {}, line[600];
    if (!GetEnvironmentVariableA("ZQUESTIE_TEST", path, sizeof(path))) return all;
    FILE* f = fopen(path, "rb");
    if (!f) {
      Log("TEST !!! no file %s", path);
      return all;
    }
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

// ================================================================ journals from files: code|active, done, fail or note|entry
struct Line {
  zSTRING title, entry;
  bool note;
  int status;
};

static std::string NumberAndFile(const std::string& s, int& n) {
  const size_t gap = s.find(' ');
  n = atoi(s.c_str());
  return gap == std::string::npos ? "" : s.substr(gap + 1);
}

static std::vector<Line> ReadJournal(const std::string& path) {
  std::vector<Line> all;
  FILE* f = fopen(path.c_str(), "rb");
  if (!f) {
    Log("TEST !!! no file %s", path.c_str());
    return all;
  }
  std::string bytes;
  char part[4096];
  while (const size_t n = fread(part, 1, sizeof(part), f)) bytes.append(part, n);
  fclose(f);
  // the file is UTF-8, the game is not
  auto local = [](const std::string& u) {
    std::wstring wide(u.size() + 1, 0);
    MultiByteToWideChar(CP_UTF8, 0, u.c_str(), -1, wide.data(), (int)wide.size());
    std::string text(u.size() + 1, 0);
    WideCharToMultiByte(1250, 0, wide.c_str(), -1, text.data(), (int)text.size(), nullptr, nullptr);
    return zSTRING(text.c_str());
  };
  for (size_t at = 0; at < bytes.size();) {
    const size_t end = (std::min)(bytes.find('\n', at), bytes.size());
    std::string l = bytes.substr(at, end - at);
    at = end + 1;
    while (!l.empty() && l.back() == '\r') l.pop_back();
    const size_t a = l.find('|'), b = l.find('|', a + 1);
    if (l.empty() || l[0] == '#' || b == std::string::npos) continue;
    const std::string code = l.substr(0, a), state = l.substr(a + 1, b - a - 1);
    zCPar_Symbol* symbol = parser->GetSymbol(zSTRING(("TOPIC_" + code).c_str()));
    if (!symbol) symbol = parser->GetSymbol(zSTRING(code.c_str()));
    const bool known = symbol && symbol->type == zPAR_TYPE_STRING && symbol->stringdata;
    all.push_back({ known ? symbol->stringdata[0] : local(code), local(l.substr(b + 1)), state == "note", state == "done" ? 2 : state == "fail" ? 3 : 1 });
  }
  return all;
}

static oCLogTopic* FindTopic(const zSTRING& title) {
  for (auto* i = oCLogManager::GetLogManager().m_lstTopics.GetNextInList(); i; i = i->GetNextInList())
    if (i->GetData() && i->GetData()->m_strDescription == title) return i->GetData();
  return nullptr;
}

static void AddLine(const Line& l) {
  oCLogTopic* topic = FindTopic(l.title);
  if (!topic) {
    topic = new oCLogTopic;
    topic->m_strDescription = l.title;
    topic->m_enuSection = l.note ? oCLogTopic::zELogSection_Notes : oCLogTopic::zELogSection_Missions;
    oCLogManager::GetLogManager().m_lstTopics.Insert(topic);
  }
  topic->m_enuStatus = (oCLogTopic::zELogTopicStatus)l.status;
  topic->AddEntry(l.entry);
}

static void Expect(const std::vector<Line>& lines, int most) {
  struct Topic {
    zSTRING title;
    bool note;
    int status;
    std::vector<zSTRING> entries;
  };
  std::vector<Topic> topics;
  for (size_t i = 0; i < lines.size() && (int)i < most; i++) {
    const Line& l = lines[i];
    size_t k = 0;
    while (k < topics.size() && !(topics[k].title == l.title)) k++;
    if (k == topics.size()) topics.push_back({ l.title, l.note, l.status, {} });
    topics[k].status = l.status;
    topics[k].entries.push_back(l.entry);
  }
  int bad = 0, count = 0, entries = 0;
  for (auto& t : topics) {
    oCLogTopic* g = FindTopic(t.title);
    if (!g) {
      bad++;
      Log("TEST !!! the game has no '%s'", t.title.ToChar());
      continue;
    }
    size_t k = 0;
    bool same = (int)g->m_enuStatus == t.status && (g->m_enuSection == oCLogTopic::zELogSection_Notes) == t.note;
    for (auto* e = g->m_lstEntries.GetNextInList(); e; e = e->GetNextInList())
      if (e->GetData()) {
        same = same && k < t.entries.size() && e->GetData()->m_strDescription == t.entries[k];
        k++;
      }
    if (!same || k != t.entries.size()) {
      bad++;
      Log("TEST !!! the game has another '%s': status %d, %u entries, not %d, %u", t.title.ToChar(), (int)g->m_enuStatus, (unsigned)k, t.status,
          (unsigned)t.entries.size());
    }
    entries += (int)k;
  }
  for (auto* i = oCLogManager::GetLogManager().m_lstTopics.GetNextInList(); i; i = i->GetNextInList()) count += i->GetData() != nullptr;
  if (topics.empty() || count != (int)topics.size()) {
    bad++;
    Log("TEST !!! %d topics in the game, %u in the file", count, (unsigned)topics.size());
  }
  char text[900] = {};
  const unsigned other = CheckJournal(text, sizeof(text));
  if (other) Log("TEST !!! Questie differs in %u: %s", other, text);
  if (!bad && !other) Log("TEST ok journal: %d topics, %d entries, the same in the file, the game and Questie", count, entries);
}

// "tab <times>": another window comes to the front and goes away again, by the messages that Windows sends then. They come from a thread of its own,
// because the game stops drawing meanwhile. When it does not go on afterwards the log says where it stands
static volatile LONG g_tabs = 0;
static bool g_minimize = false;
static HWND GameWindow() {
  HWND w = nullptr;
  EnumWindows(
      [](HWND w, LPARAM to) -> BOOL {
        DWORD process = 0;
        GetWindowThreadProcessId(w, &process);
        RECT r{};
        GetClientRect(w, &r);
        if (process == GetCurrentProcessId() && IsWindowVisible(w) && r.right >= 640 && !*(HWND*)to) *(HWND*)to = w;
        return TRUE;
      },
      (LPARAM)&w);
  return w;
}

static unsigned LargestFree(unsigned& all) {
  SIZE_T sum = 0, most = 0;
  MEMORY_BASIC_INFORMATION m{};
  for (char* a = nullptr; VirtualQuery(a, &m, sizeof(m)); a = (char*)m.BaseAddress + m.RegionSize) {
    if (m.State == MEM_FREE) {
      sum += m.RegionSize;
      most = (std::max)(most, m.RegionSize);
    }
    if ((ULONG_PTR)m.BaseAddress + m.RegionSize < (ULONG_PTR)m.BaseAddress) break;
  }
  all = (unsigned)(sum >> 20);
  return (unsigned)(most >> 20);
}

static void WhereItStands(HANDLE game) {
  CONTEXT c{};
  c.ContextFlags = CONTEXT_CONTROL | CONTEXT_INTEGER;
  static DWORD stack[1500];
  SIZE_T got = 0;
  if (SuspendThread(game) == (DWORD)-1) return;
  GetThreadContext(game, &c);
  ReadProcessMemory(GetCurrentProcess(), (void*)c.Esp, stack, sizeof(stack), &got);
  ResumeThread(game);
  std::string line;
  int found = 0;
  auto add = [&](DWORD at) {
    HMODULE m = nullptr;
    MEMORY_BASIC_INFORMATION b{};
    if (at < 0x10000 || !VirtualQuery((void*)at, &b, sizeof(b)) || b.State != MEM_COMMIT ||
        !(b.Protect & (PAGE_EXECUTE | PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY)))
      return;
    char name[MAX_PATH] = "?", part[80];
    if (GetModuleHandleExA(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, (LPCSTR)at, &m))
      GetModuleFileNameA(m, name, MAX_PATH);
    const char* file = strrchr(name, '\\');
    // the game itself always lies at the same place
    sprintf_s(part, " %s+%X", file ? file + 1 : name, m == GetModuleHandleA(nullptr) ? (unsigned)at : (unsigned)(at - (DWORD)m));
    line += part;
    found++;
  };
  add(c.Eip);
  for (size_t i = 0; i < got / 4 && found < 60; i++) add(stack[i]);
  Log("TEST !!! it stands at%s", line.c_str());
}

static DWORD WINAPI Tabs(void* game) {
  const HWND w = GameWindow();
  const DWORD thread = GetWindowThreadProcessId(w, nullptr);
  for (LONG n = 1; g_tabs > 0; g_tabs--, n++) {
    PostMessageA(w, WM_ACTIVATE, WA_INACTIVE, 0);
    PostMessageA(w, WM_ACTIVATEAPP, FALSE, 0);
    PostMessageA(w, WM_KILLFOCUS, 0, 0);
    // full screen: the window really goes away
    if (g_minimize) ShowWindowAsync(w, SW_SHOWMINNOACTIVE);
    Sleep(700);
    const int away = g_drawn;
    if (g_minimize) ShowWindowAsync(w, SW_SHOWNOACTIVATE);
    PostMessageA(w, WM_ACTIVATEAPP, TRUE, thread);
    PostMessageA(w, WM_ACTIVATE, WA_ACTIVE, 0);
    PostMessageA(w, WM_SETFOCUS, 0, 0);
    const ULONGLONG from = GetTickCount64();
    while (g_drawn < away + 20 && GetTickCount64() - from < 6000) Sleep(20);
    unsigned all = 0;
    const unsigned most = LargestFree(all);
    Log("TEST tab %ld: goes on after %llu ms, %u MB free, largest piece %u MB", n, GetTickCount64() - from, all, most);
    if (g_drawn < away + 20) {
      WhereItStands(game);
      Sleep(500);
      WhereItStands(game);
      g_tabs = 0;
      break;
    }
  }
  CloseHandle(game);
  return 0;
}

// a key that is held down for some pictures
static INPUT g_up{};

void Test_OnFrame() {
  static int wait = 200;
  static int part = 0;
  static float sum = 0, most = 0, looks = 0, longest = 0;
  static int measured = 0;
  auto& steps = Steps();
  if (steps.empty() || g_at >= steps.size()) return;
#if !defined(__G1)
  // pictures that the game calculates after a load without showing them
  if (ogame->m_bWorldEntered) return;
#endif
  if (g_tabs > 0) return;
  if (measured > 0) {
    sum += g_drawTime;
    most = (std::max)(most, g_drawTime);
    looks += g_lookTime;
    longest = (std::max)(longest, g_lookTime);
    if (--measured == 0)
      Log("TEST drawing: %.3f ms on average, %.3f ms at most. Search for marks: %.3f and %.3f ms. Wanted: %d", sum / 200, most, looks / 200, longest,
          questie_wants(Core()));
    return;
  }
  static bool shown = false;
  if (!shown) {
    shown = true;
    // A window that did not get the focus at the start is minimized. Only the one of this process, and never to the front:
    // every Gothic has the same class, and the player may be in another one
    EnumWindows(
        [](HWND w, LPARAM) -> BOOL {
          DWORD process = 0;
          char name[40] = {};
          GetWindowThreadProcessId(w, &process);
          if (process != GetCurrentProcessId() || !GetClassNameA(w, name, sizeof(name)) || strcmp(name, "DDWndClass")) return TRUE;
          if (IsIconic(w)) {
            ShowWindow(w, SW_SHOWNOACTIVATE);
            wait = 200;
          }
          return FALSE;
        },
        0);
  }
  // "glide <x> <y> <pictures>": the mouse goes there as a hand would, for films
  static float gx0 = 0, gy0 = 0, gx1 = 0, gy1 = 0;
  static int gone = 0, glide = 0;
  if (gone < glide) {
    const float t = (float)++gone / glide, k = t * t * (3 - 2 * t);
    g_mouseX = gx0 + (gx1 - gx0) * k;
    g_mouseY = gy0 + (gy1 - gy0) * k;
    return;
  }
  if (wait > 0) {
    if (--wait == 4 && g_up.ki.wScan) {
      g_up.ki.dwFlags |= KEYEVENTF_KEYUP;
      SendInput(1, &g_up, sizeof(g_up));
      g_up = {};
    }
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
  else if (s.op == "load") {
    Log("TEST load %s", s.rest.c_str());
    wait = 150;
    gameMan->Read_Savegame(atoi(s.rest.c_str()));
  } else if (s.op == "save") {
    Log("TEST save %s", s.rest.c_str());
    wait = 60;
    gameMan->Write_Savegame(atoi(s.rest.c_str()));
  }
  // the way of the journal key: the game hides its bars before and shows them again as soon as the call is back
  else if (s.op == "key-journal") {
    oCNpc::player->OpenScreen_Log();
    Log("TEST journal key: open %d, bars %d", questie_is_open(Core()), ogame->GetShowPlayerStatus());
    wait = 60;
  } else if (s.op == "open") {
    ShowQuestie();
    Log("TEST open %d, the game stands still %d", questie_is_open(Core()), ogame->IsOnPause());
    wait = 60;
  } else if (s.op == "press") Press((int)strtol(s.rest.c_str(), nullptr, 0));
  else if (s.op == "mouse") Move(s.rest);
  else if (s.op == "glide") {
    float x = 0.5f, y = 0.5f;
    glide = 40;
    sscanf(s.rest.c_str(), "%f %f %d", &x, &y, &glide);
    gx0 = g_mouseX;
    gy0 = g_mouseY;
    gx1 = x * zrenderer->vid_xdim;
    gy1 = y * zrenderer->vid_ydim;
    gone = 0;
  } else if (s.op == "spoil") questie_spoilers(Core(), atoi(s.rest.c_str()));
  else if (s.op == "type")
    for (char c : s.rest) questie_char(Core(), (unsigned char)c);
  else if (s.op == "time") {
    measured = 200;
    sum = most = looks = longest = 0;
  } else if (s.op == "sound") PlayTone(atoi(s.rest.c_str()));
  else if (s.op == "zoom") questie_chart_zoom(Core(), atoi(s.rest.c_str()));
  else if (s.op == "want") questie_want(Core(), atoi(s.rest.c_str()));
  // on foot, as people of the game walk
  else if (s.op == "walk") {
    zCEventMessage* m = new oCMsgMovement(oCMsgMovement::EV_GOTOVOB, zSTRING(s.rest.c_str()));
    oCNpc::player->GetEM(0)->OnMessage(m, oCNpc::player);
  } else if (s.op == "places") {
    std::string all = questie_progress(Core());
    std::replace(all.begin(), all.end(), '\n', '|');
    zCWaypoint* w = ogame->GetGameWorld()->wayNet->GetNearestWaypoint(oCNpc::player->GetPositionWorld());
    Log("TEST progress '%s' near %s", all.c_str(), w ? w->name.ToChar() : "nothing");
  } else if (s.op == "shot") {
    const std::string name = "zQuestie-" + s.rest + ".bmp";
    Log("TEST picture %s: %d", name.c_str(), SavePicture(name.c_str()));
  } else if (s.op == "journal") {
    oCLogScreen* old = nullptr;
    // as the game does it: the hook decides
    ((void(__thiscall*)(void*))At(0x00477EC0, 0x0047F3E0))(&old);
    Log("TEST journal key: open %d", questie_is_open(Core()));
    wait = 30;
  } else if (s.op == "topic") {
    const size_t cut = s.rest.find(';');
    const zSTRING title(s.rest.substr(0, cut).c_str()), entry(s.rest.substr(cut + 1).c_str());
    for (auto* n = oCLogManager::GetLogManager().m_lstTopics.GetNextInList(); n; n = n->GetNextInList()) {
      if (n->GetData() && n->GetData()->m_strDescription == title) {
        n->GetData()->AddEntry(entry);
        Log("TEST entry added");
      }
    }
  }
  // fills the journal from a file like tests\\journals\\g1.txt: "fill 30 <file>" the first 30 lines, "more 30 <file>" those after them
  else if (s.op == "fill" || s.op == "more") {
    int n = 0;
    const std::string path = NumberAndFile(s.rest, n);
    const auto lines = ReadJournal(path);
    const size_t cut = (std::min)(lines.size(), (size_t)(std::max)(0, n));
    const size_t from = s.op == "more" ? cut : 0, to = s.op == "more" ? lines.size() : cut;
    for (size_t i = from; i < to; i++) AddLine(lines[i]);
    Log("TEST journal filled with %u lines", (unsigned)(to - from));
    wait = 60;
  }
  // the journal must be exactly the first lines of a file: in the game, and in what Questie shows
  else if (s.op == "expect") {
    int n = 0;
    const std::string path = NumberAndFile(s.rest, n);
    Expect(ReadJournal(path), n);
  } else if (s.op == "clear") {
    NewHero();
    Log("TEST empty journal, hero %u", questie_hero(Core()));
    wait = 60;
  }
  // "hero keep <name>" remembers who is playing, "hero is <name>" and "hero not <name>" compare, also after another start of the game
  else if (s.op == "hero") {
    char how[20] = {}, name[60] = {};
    sscanf(s.rest.c_str(), "%19s %59s", how, name);
    const std::string file = std::string("zQuestie-hero-") + name + ".txt";
    const unsigned now = questie_hero(Core());
    if (!strcmp(how, "keep")) {
      if (FILE* f = fopen(file.c_str(), "wb")) {
        fprintf(f, "%u", now);
        fclose(f);
      }
      Log("TEST hero %s is %u", name, now);
    } else {
      unsigned kept = 0;
      if (FILE* f = fopen(file.c_str(), "rb")) {
        if (fscanf(f, "%u", &kept) != 1) kept = 0;
        fclose(f);
      }
      const bool good = kept && (kept == now) == !strcmp(how, "is");
      Log("TEST %s hero %u %s %s (%u)", good ? "ok" : "!!!", now, how, name, kept);
    }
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
  } else if (s.op == "move" || s.op == "button" || s.op == "wheel") {
    g_testing = false;
    INPUT i{};
    i.type = INPUT_MOUSE;
    int x = 0, y = 0;
    sscanf(s.rest.c_str(), "%d %d", &x, &y);
    i.mi.dx = x;
    i.mi.dy = y;
    i.mi.dwFlags = s.op == "move" ? MOUSEEVENTF_MOVE : s.op == "wheel" ? MOUSEEVENTF_WHEEL : x ? MOUSEEVENTF_LEFTDOWN : MOUSEEVENTF_LEFTUP;
    if (s.op == "wheel") {
      i.mi.dx = 0;
      i.mi.mouseData = (DWORD)(x * WHEEL_DELTA);
    }
    if (s.op == "button") i.mi.dx = 0;
    SendInput(1, &i, sizeof(i));
    wait = 8;
  }
  // the wheel as the engine reads it from the mouse, without Windows and without the focus: "spin <notches>"
  else if (s.op == "spin") {
    g_testing = false;
    TestWheel(atoi(s.rest.c_str()));
    wait = 40;
  }
  // the wheel only as a message of Windows, for a mouse that the engine does not hear: "told <notches>"
  else if (s.op == "told") {
    g_testing = false;
    PostMessageA(GameWindow(), WM_MOUSEWHEEL, MAKEWPARAM(0, atoi(s.rest.c_str()) * WHEEL_DELTA), 0);
    wait = 40;
  }
  // the wheel where the engine keeps it, without the changed instruction: so does ZMOUSEFIX.DLL of Union, which has an UpdateMouse of its own
  else if (s.op == "kept") {
    g_testing = false;
    TestKept(atoi(s.rest.c_str()));
    wait = 40;
  } else if (s.op == "took") Log("TEST the window got %.1f notches", TestTook());
  else if (s.op == "where") Log("TEST mouse at %.0f %.0f, open %d", g_mouseX, g_mouseY, questie_is_open(Core()));
  // the engine throws its pictures out, as after it has made the screen again. Ours have no file to come back from
  else if (s.op == "purge") {
    zresMan->PurgeCaches(zCTexture::classDef);
    Log("TEST pictures thrown out");
    wait = 60;
  }
  // takes addresses until the largest free piece has only so many MB, like a long game
  else if (s.op == "hog") {
    unsigned all = 0, most = LargestFree(all);
    const unsigned want = (unsigned)atoi(s.rest.c_str());
    for (int n = 0; n < 4000 && most > want; n++, most = LargestFree(all))
      if (!VirtualAlloc(nullptr, (SIZE_T)(std::min)(most - want, 64u) << 20, MEM_RESERVE | MEM_TOP_DOWN, PAGE_NOACCESS)) break;
    Log("TEST hog: %u MB free, largest piece %u MB", all, most);
  } else if (s.op == "tab") {
    HANDLE game = nullptr;
    DuplicateHandle(GetCurrentProcess(), GetCurrentThread(), GetCurrentProcess(), &game, 0, FALSE, DUPLICATE_SAME_ACCESS);
    g_minimize = s.rest.find("min") != std::string::npos;
    g_tabs = atoi(s.rest.c_str());
    CloseHandle(CreateThread(nullptr, 0, Tabs, game, 0, nullptr));
  } else if (s.op == "memory") {
    PROCESS_MEMORY_COUNTERS_EX m{};
    K32GetProcessMemoryInfo(GetCurrentProcess(), (PROCESS_MEMORY_COUNTERS*)&m, sizeof(m));
    Log("TEST memory %u MB, hero %u, open %d", (unsigned)(m.PrivateUsage >> 20), questie_hero(Core()), questie_is_open(Core()));
  } else if (s.op == "goto") {
    // like the command of the console
    oCNpc::player->BeamTo(zSTRING(s.rest.c_str()));
    if (zCWaypoint* w = ogame->GetGameWorld()->wayNet->GetNearestWaypoint(oCNpc::player->GetPositionWorld())) Log("TEST now near %s", w->name.ToChar());
    wait = 30;
  }
  // before somebody, so that they are in the focus
  else if (s.op == "face") {
    oCNpc* p = nullptr;
    for (auto* n = ogame->GetGameWorld()->voblist_npcs; n; n = n->GetNextInList())
      if (n->GetData() && !_stricmp(n->GetData()->GetObjectName().ToChar(), s.rest.c_str())) p = n->GetData();
    if (!p) {
      Log("TEST !!! nobody is called %s", s.rest.c_str());
      return;
    }
    // on the side where the hero already is
    const zVEC3 at = p->GetPositionWorld(), from = oCNpc::player->GetPositionWorld();
    zVEC3 way(from[0] - at[0], 0, from[2] - at[2]);
    const float far_ = hypotf(way[0], way[2]), dist = 190;
    if (far_ > 1) {
      way[0] /= far_;
      way[2] /= far_;
    }
    oCNpc::player->SetPositionWorld(zVEC3(at[0] + way[0] * dist, at[1] + 20, at[2] + way[2] * dist));
    oCNpc::player->SetHeadingAtWorld(zVEC3(-way[0], 0, -way[2]));
    wait = 60;
  } else if (s.op == "focus") {
    oCNpc* p = oCNpc::player->GetFocusNpc();
    oCViewStatusBar* b = ogame->focusBar;
    float x = 0, y = 0;
    if (p) ScreenOf(p, x, y);
    const float k = zrenderer->vid_ydim / 8192.0f;
    Log("TEST focus on %s at %.0f %.0f, bar %d at %.0f %.0f size %.0f %.0f, screen has it %d, bars %d", p ? p->GetName(0).ToChar() : "nobody", x, y,
        b != nullptr, b ? b->vposx * zrenderer->vid_xdim / 8192.0f : 0, b ? b->vposy * k : 0, b ? b->vsizex * zrenderer->vid_xdim / 8192.0f : 0,
        b ? b->vsizey * k : 0, b ? b->ondesk : 0, ogame->GetShowPlayerStatus());
  } else if (s.op == "state")
    Log("TEST open %d, the game stands still %d, drawn %d times, talk is over %d", questie_is_open(Core()), ogame->IsOnPause(), g_drawn,
        oCInformationManager::GetInformationManager().HasFinished());
  else if (s.op == "around") LogAround();
  // "set <variable> <number or day>", "tell <dialog>" as if it had been held, "give <item> <number>"
  else if (s.op == "set" || s.op == "tell" || s.op == "give") {
    char name[80] = {}, much[20] = "1";
    sscanf(s.rest.c_str(), "%79s %19s", name, much);
    const int i = parser->GetIndex(zSTRING(name)), n = strcmp(much, "day") ? atoi(much) : ogame->GetWorldTimer()->GetDay();
    zCPar_Symbol* symbol = i < 0 ? nullptr : parser->symtab.table[i];
    bool good = symbol != nullptr;
    if (good && s.op == "set") symbol->single_intdata = n;
    if (good && s.op == "give") oCNpc::player->PutInInv(i, n);
    if (good && s.op == "tell") {
      good = false;
      for (auto* l = ogame->GetInfoManager()->infoList.GetNextInList(); l; l = l->GetNextInList())
        if (l->GetData() && l->GetData()->instance == i) {
          l->GetData()->told = 1;
          good = true;
        }
    }
    Log("TEST %s%s %s %d", good ? "" : "!!! ", s.op.c_str(), name, n);
  } else if (s.op == "quit") {
    Log("TEST done");
    ExitProcess(0);
  } else if (s.op != "click" && s.op != "drag") Log("TEST !!! unknown step %s", s.op.c_str());
}

}  // namespace ENGINE
