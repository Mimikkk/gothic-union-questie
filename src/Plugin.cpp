// zQuestie, for Gothic, Gothic II and Archolos - all quests as a web of thoughts, as a grid of chapters and places, and as a journal.
//
// This is the thin part between the engine and the core, which is written in Rust (core/):
//  - it tells the core what is in the journal of the game, and who the hero is
//  - it opens the window instead of the journal and gives it mouse and keys, while the game stands still
//  - it draws the triangles that come back
//  - it puts the number of the hero next to each save. The files of the game are never changed

#include <Windows.h>
#include <Union/Hook.h>
#include <ZenGin/zGothicAPI.h>
#include "Questie.h"
#include <cstdio>
#include <string>
#include <unordered_map>
#include <vector>

#define ZQ_VERSION "0.2.2"

HOOKSPACE(zQuestie, GetGameVersion() == ENGINE_VERSION);

namespace ENGINE {

static std::string Text(const zSTRING& s) { return s.ToChar() ? s.ToChar() : ""; }

// ================================================================ settings and log
static bool g_enabled = true, g_replace = true, g_tracker = true;
// key code of the second key, 0 = none
static int g_key = KEY_J;
static float g_mouseSpeed = 1;

static std::string SystemDir() {
  char exe[MAX_PATH] = {};
  GetModuleFileNameA(nullptr, exe, MAX_PATH);
  const std::string s = exe;
  return s.substr(0, s.find_last_of("/\\") + 1);
}

void Log(const char* format, ...) {
  static const std::string path = [] {
    const std::string s = SystemDir() + "zQuestie.log";
    // one file for each start of the game
    DeleteFileA(s.c_str());
    return s;
  }();
  FILE* f = fopen(path.c_str(), "ab");
  if (!f) return;
  SYSTEMTIME t;
  GetLocalTime(&t);
  fprintf(f, "%02d:%02d:%02d  ", t.wHour, t.wMinute, t.wSecond);
  va_list a;
  va_start(a, format);
  vfprintf(f, format, a);
  va_end(a);
  fputs("\r\n", f);
  fclose(f);
}

// Gothic.ini, section [QUESTIE]. Missing entries are added by the game
static void ReadSettings() {
  static bool done = false;
  if (done || !zoptions) return;
  done = true;
  const zSTRING section("QUESTIE");
  g_enabled = zoptions->ReadInt(section, "Enabled", 1) != 0;
  g_replace = zoptions->ReadInt(section, "ReplaceJournal", 1) != 0;
  g_tracker = zoptions->ReadInt(section, "Tracker", 1) != 0;
  g_mouseSpeed = zoptions->ReadReal(section, "MouseSpeed", 1.0f);
  const std::string key = Text(zoptions->ReadString(section, "Key", "J"));
  g_key = 0;
  if (!key.empty()) {
    // a letter or a digit: its place on the keyboard
    const UINT scan = MapVirtualKeyA(VkKeyScanA(key[0]) & 255, MAPVK_VK_TO_VSC);
    g_key = key.size() == 1 ? (int)scan : 0;
    if (!g_key) Log("!!! Key=%s is not a letter", key.c_str());
  }
  Log("zQuestie " ZQ_VERSION ": %s, journal %s, second key %s", g_enabled ? "on" : "off", g_replace ? "replaced" : "of the game", key.c_str());
}

// ================================================================ the game
static bool HasSymbol(const char* name) { return parser && parser->GetIndex(zSTRING(name)) >= 0; }

static int ScriptInt(const char* name, int missing) {
  zCPar_Symbol* s = parser ? parser->GetSymbol(zSTRING(name)) : nullptr;
  return s && s->type == zPAR_TYPE_INT && s->ele == 1 ? s->single_intdata : missing;
}

// Which quests the scripts have. In another mod only the journal is known
static const char* GameName() {
#if defined(__G1)
  return HasSymbol("CH4_ULUMULU") && HasSymbol("CH1_JOINOC") ? "g1" : "";
#else
  if (HasSymbol("TOPIC_QM201") && HasSymbol("TOPIC_QA301")) return "archolos";
  return HasSymbol("TOPIC_ADDON_BDTRUESTUNG") && HasSymbol("TOPIC_MISOLDWORLD") ? "g2" : "";
#endif
}

// The language of the game, by the words in its scripts, and the names of the constants that hold the titles of the quests.
// These are the same in every language
static bool g_polish = false;
static std::unordered_map<std::string, std::string> g_codes;

static void ReadTexts() {
  int polish = 0, other = 0;
  auto& table = parser->symtab.table;
  for (int i = 0; i < table.GetNum(); i++) {
    zCPar_Symbol* s = table[i];
    if (!s || s->type != zPAR_TYPE_STRING || !s->stringdata) continue;
    for (int k = 0; k < (int)s->ele; k++) {
      const char* text = s->stringdata[k].ToChar();
      if (!text) continue;
      // code page 1250: with the letters that Polish has
      for (const char* word : { " si\xEA", " nie ", " jest " }) polish += strstr(text, word) != nullptr;
      for (const char* word : { " the ", " you ", " nicht ", " ist ", " der ", " \xED\xE5 ", " non ", " es " }) other += strstr(text, word) != nullptr;
    }
    const char* name = s->name.ToChar();
    const char* title = s->stringdata[0].ToChar();
    if (!name || !title || !*title || s->ele != 1) continue;
    // In Gothic I the constants are called CH1_..., CH2_... or anything else
    const bool topic = !_strnicmp(name, "TOPIC_", 6);
    if (topic || (At(1, 0) && !strchr(name, 0x2E) && !strchr(name, 0xFF))) {
      std::string code = topic ? name + 6 : name;
      for (char& c : code) c = (char)toupper((unsigned char)c);
      g_codes.emplace(title, code);
    }
  }
  g_polish = polish > other;
  Log("language %s (%d to %d), %u titles", g_polish ? "Polish" : "English", polish, other, (unsigned)g_codes.size());
}

// Textures and fonts of the game, from its volumes or folders, whatever it uses itself
static void GiveFiles(const char* game) {
  std::string missing;
  for (unsigned i = 0; const char* name = questie_wanted(game, i); i++) {
    bool found = false;
    // fonts lie next to the textures
    for (const char* dir : { "/_WORK/DATA/TEXTURES/_COMPILED/", "/_WORK/DATA/TEXTURES/FONTS/", "/_WORK/DATA/TEXTURES/FONTS/NOMIP/" }) {
      std::string path = std::string(dir) + name;
      // the engine wants backslashes
      for (char& c : path)
        if (c == '/') c = 92;
      zFILE* f = zfactory->CreateZFile(zSTRING(path.c_str()));
      if (!f) continue;
      if (f->Exists() && f->Open(false) == 0) {
        std::vector<unsigned char> bytes((size_t)(std::max)(0L, f->Size()));
        if (!bytes.empty() && f->Read(bytes.data(), (long)bytes.size()) == (long)bytes.size()) {
          questie_file(name, bytes.data(), (unsigned)bytes.size());
          found = true;
        }
        f->Close();
      }
      delete f;
      if (found) break;
    }
    if (!found) missing += std::string(" ") + name;
  }
  if (!missing.empty()) Log("!!! not found:%s", missing.c_str());
}

static QuestieCore* g_core = nullptr;

QuestieCore* Core() {
  if (g_core || !parser || !zrenderer) return g_core;
  LARGE_INTEGER a, b, f;
  QueryPerformanceCounter(&a);
  ReadTexts();
  const char* game = GameName();
  // the path in UTF-8
  wchar_t wide[MAX_PATH] = {};
  char file[MAX_PATH * 3] = {};
  MultiByteToWideChar(CP_ACP, 0, (SystemDir() + "Questie\\heroes.json").c_str(), -1, wide, MAX_PATH);
  WideCharToMultiByte(CP_UTF8, 0, wide, -1, file, sizeof(file), nullptr, nullptr);
  GiveFiles(game);
  g_core = questie_new(game, g_polish, (float)zrenderer->vid_ydim, file);
  QueryPerformanceCounter(&b);
  QueryPerformanceFrequency(&f);
  Log("core for '%s' in %.0f ms", *game ? game : "another mod", (b.QuadPart - a.QuadPart) * 1000.0 / f.QuadPart);
  if (!g_core) {
    Log("!!! the core did not start");
    g_enabled = false;
  } else
    for (auto& t : g_codes) questie_title(g_core, t.second.c_str(), t.first.c_str());
  return g_core;
}

static void TellStatus() {
  QuestieStatus s{};
  if (oCNpc* p = oCNpc::player) s.guild = p->GetTrueGuild();
  s.chapter = ScriptInt("KAPITEL", 1);
  if (oCWorldTimer* t = ogame ? ogame->GetWorldTimer() : nullptr) {
    s.day = t->GetDay();
    t->GetTime(s.hour, s.minute);
  }
  questie_status(g_core, &s);
}

template <class F> static void EachTopic(F f) {
  for (auto* n = oCLogManager::GetLogManager().m_lstTopics.GetNextInList(); n; n = n->GetNextInList())
    if (n->GetData()) f(*n->GetData());
}
template <class F> static void EachEntry(oCLogTopic& t, F f) {
  for (auto* n = t.m_lstEntries.GetNextInList(); n; n = n->GetNextInList())
    if (n->GetData()) f(*n->GetData());
}

static void TellTopics() {
  EachTopic([](oCLogTopic& t) {
    const std::string title = Text(t.m_strDescription);
    const auto code = g_codes.find(title);
    questie_topic(g_core, title.c_str(), code == g_codes.end() ? "" : code->second.c_str(), t.m_enuSection == oCLogTopic::zELogSection_Notes, t.m_enuStatus);
    EachEntry(t, [](oCLogEntry& e) { questie_entry(g_core, Text(e.m_strDescription).c_str()); });
  });
}

// Changes with every entry and every status. Reading a few hundred numbers takes some microseconds
static unsigned JournalMark() {
  unsigned mark = 1;
  EachTopic([&](oCLogTopic& t) {
    mark = mark * 31 + (unsigned)t.m_enuStatus + 7 * (unsigned)t.m_enuSection;
    EachEntry(t, [&](oCLogEntry& e) { mark = mark * 31 + (unsigned)e.m_strDescription.Length(); });
  });
  return mark;
}

// Journal and jobs together, so that a talk that changes both is one sound
static void Hear() {
  TellJobs(g_core);
  PlayTone(questie_sound(g_core));
}

static unsigned g_mark = 0;
static void TellJournal(bool always) {
  const unsigned mark = JournalMark();
  if (mark == g_mark && !always) return;
  g_mark = mark;
  TellStatus();
  TellTopics();
  questie_journal(g_core);
  // all heroes, their journals and threads: in a file of its own
  questie_save(g_core);
}

// ================================================================ the window
float g_mouseX = 0, g_mouseY = 0;
bool g_testButton = false, g_testing = false;
static bool g_paused = false;
static unsigned long long g_openedAt = 0;
// The bars of life and mana lie over everything, so they are away while the window is open. This is what they were
static int g_bars = 1;

// The game itself hides them before it opens the journal, and shows them again when that call is back. Its own journal is closed by then, this window
// is not: so what is switched on while it is open is what the player gets back afterwards
static void HideBars() {
  if (!ogame || !ogame->GetShowPlayerStatus()) return;
  g_bars = ogame->GetShowPlayerStatus();
  ogame->SetShowPlayerStatus(FALSE);
}

static bool IsOpen() { return g_core && questie_is_open(g_core); }
static void LookWhere();

// Gets every key while the window is open, so that the game sees none
struct Catcher : zCInputCallback {
  int HandleEvent(int key) override;
};
static Catcher* g_catcher = nullptr;

static void Type(int key) {
  // The letter on this key, with Shift and the right Alt
  BYTE state[256] = {};
  for (int k : { VK_SHIFT, VK_CONTROL, VK_MENU, VK_CAPITAL }) state[k] = (BYTE)((GetAsyncKeyState(k) & 0x8000 ? 0x80 : 0) | (GetKeyState(k) & 1));
  if (GetAsyncKeyState(VK_RMENU) & 0x8000) state[VK_CONTROL] = state[VK_MENU] = 0x80;
  const HKL layout = GetKeyboardLayout(0);
  const UINT code = MapVirtualKeyExW(key & 0x7F, MAPVK_VSC_TO_VK, layout);
  wchar_t text[4] = {};
  if (key < 0x80 && code && ToUnicodeEx(code, key, state, text, 4, 0, layout) == 1) questie_char(g_core, text[0]);
}

void Press(int key) {
  if (!IsOpen()) return;
  const bool typing = questie_is_typing(g_core) != 0;
  switch (key) {
    case KEY_ESCAPE:
    case MOUSE_BUTTONRIGHT: questie_key(g_core, QK_CLOSE); return;
    case KEY_RETURN:
    case KEY_NUMPADENTER: questie_key(g_core, QK_ENTER); return;
    case KEY_TAB: questie_key(g_core, QK_TAB); return;
    case KEY_UPARROW: questie_key(g_core, QK_UP); return;
    case KEY_DOWNARROW: questie_key(g_core, QK_DOWN); return;
    case KEY_LEFTARROW: questie_key(g_core, QK_LEFT); return;
    case KEY_RIGHTARROW: questie_key(g_core, QK_RIGHT); return;
    case KEY_BACKSPACE: questie_key(g_core, QK_BACK); return;
    case KEY_PRIOR: questie_key(g_core, QK_PAGEUP); return;
    case KEY_NEXT: questie_key(g_core, QK_PAGEDOWN); return;

    case KEY_LCONTROL:
    case KEY_RCONTROL:
      if (!typing) questie_key(g_core, QK_FOCUS);
      return;
    default: break;
  }
  if (key >= MOUSE_DX) return;
  if (typing) {
    Type(key);
    return;
  }
  // The key that opens it closes it as well, but not with the same press
  if ((g_key && key == g_key) || zinput->IsBinded(GAME_SCREEN_LOG, (unsigned short)key)) {
    if (GetTickCount64() - g_openedAt > 250) questie_key(g_core, QK_SHUT);
    return;
  }
  if (key == KEY_ADD || key == KEY_EQUALS) questie_key(g_core, QK_IN);
  if (key == KEY_SUBTRACT || key == KEY_MINUS) questie_key(g_core, QK_OUT);
  if (key >= KEY_1 && key <= KEY_4) questie_key(g_core, QK_VIEW + key - KEY_1);
  if (key == KEY_5) questie_key(g_core, QK_VIEW5);
}

int Catcher::HandleEvent(int key) {
  if (!IsOpen()) return FALSE;
  // The mouse is read in MoveMouse, the wheel in Wheel.cpp
  if (key < 0x200) Press(key);
  return TRUE;
}

void ShowQuestie() {
  if (!Core() || IsOpen()) return;
  TellJournal(true);
  Hear();
  if (!g_catcher) g_catcher = new Catcher;
  g_catcher->SetEnableHandleEvent(TRUE);
  g_catcher->SetHandleEventTop();
  g_paused = ogame && !ogame->IsOnPause();
#if defined(__G1)
  if (g_paused) ogame->Pause();
#else
  if (g_paused) ogame->Pause(FALSE);
#endif
  g_bars = 0;
  HideBars();
  // the word "pause" would look out behind the window
  if (g_paused && ogame->pause_screen) screen->RemoveItem(ogame->pause_screen);
  if (!g_mouseX) {
    g_mouseX = zrenderer->vid_xdim * 0.5f;
    g_mouseY = zrenderer->vid_ydim * 0.5f;
  }
  questie_mouse(g_core, g_mouseX, g_mouseY, 0, 0);
  // what was turned while playing is not meant for the window
  TakeWheel();
  TellReady(g_core, true);
  LookWhere();
  g_openedAt = GetTickCount64();
  questie_show(g_core);
}

static void OnClosed() {
  if (g_catcher) g_catcher->SetEnableHandleEvent(FALSE);
  if (g_paused && ogame) ogame->Unpause();
  if (ogame) ogame->SetShowPlayerStatus(g_bars);
  g_paused = false;
  zinput->ClearKeyBuffer();
  questie_save(g_core);
}

// A load while the window is open: the pause would stay, and the new world would never begin
static void CloseNow() {
  if (!IsOpen()) return;
  questie_hide(g_core);
  OnClosed();
}

// How many pixels one step of the mouse is worth, like the pointer of Windows: with its speed, and with more for a quick hand if that is on there
static float PointerSpeed(float steps, float ms) {
  static const struct Pointer {
    float speed = 1;
    bool quick = true;
    Pointer() {
      int n = 10, more[3] = { 0, 0, 1 };
      SystemParametersInfoA(SPI_GETMOUSESPEED, 0, &n, 0);
      SystemParametersInfoA(SPI_GETMOUSE, 0, more, 0);
      speed = n <= 2 ? n / 32.0f : n <= 10 ? (n - 2) / 8.0f : (n - 6) / 4.0f;
      quick = more[2] != 0;
    }
  } p;
  return p.speed * (p.quick ? (std::clamp)(0.9f + 0.6f * steps / (std::max)(ms, 1.0f), 0.9f, 3.2f) : 1.5f);
}

static void MoveMouse(float seconds) {
  if (!g_testing) {
    float x = 0, y = 0, z = 0, sx = 1, sy = 1;
    zinput->GetMousePos(x, y, z);
    // how fast the game turns is not how fast a pointer should be
    zinput->GetMouseSensitivity(sx, sy);
    x /= (std::max)(sx, 0.01f);
    y /= (std::max)(sy, 0.01f);
    // the same way for the hand in every resolution
    const float k = g_mouseSpeed * PointerSpeed(sqrtf(x * x + y * y), (std::min)(seconds * 1000, 50.0f)) * zrenderer->vid_ydim / 1080.0f;
    g_mouseX = std::clamp(g_mouseX + x * k, 0.0f, (float)zrenderer->vid_xdim - 1);
    g_mouseY = std::clamp(g_mouseY + y * k, 0.0f, (float)zrenderer->vid_ydim - 1);
    if (const float notches = TakeWheel()) questie_mouse(g_core, g_mouseX, g_mouseY, zinput->GetMouseButtonPressedLeft(), notches);
    static bool was = true;
    const bool right = zinput->GetMouseButtonPressedRight() != 0;
    if (right && !was) questie_key(g_core, QK_CLOSE);
    was = right;
    questie_hold(g_core, GetAsyncKeyState(VK_CONTROL) & 0x8000);
  }
  questie_mouse(g_core, g_mouseX, g_mouseY, g_testing ? g_testButton : zinput->GetMouseButtonPressedLeft(), 0);
}

// oCLogScreen::Show: the journal of the game
void __fastcall ShowJournal_h(void*, void*);
static auto Hook_ShowJournal = Union::CreateHook((void*)At(0x00477EC0, 0x0047F3E0), &ShowJournal_h, Union::HookType::Hook_Detours);
void __fastcall ShowJournal_h(void* self, void* edx) {
  ReadSettings();
  // with Shift the old one
  if (g_enabled && g_replace && !(GetAsyncKeyState(VK_SHIFT) & 0x8000) && Core()) ShowQuestie();
  else Hook_ShowJournal(self, edx);
}

// ================================================================ heroes and saves
// The game copies everything in the folder "current" into the slot, with every save. So the number of the hero and the places where they
// have been are put there after a load and with every new place. Each save has those of its own time.
// Nothing has to be done while saving, where zFastSaveLoad works in a copy of the process
static std::string HeroFile() {
  if (!ogame || !ogame->savegameManager || !zoptions) return "";
  // -1 = current
  const std::string slot = Text(ogame->savegameManager->GetSlotDirName(-1)), saves = Text(zoptions->GetDirString(DIR_SAVEGAMES));
  if (slot.empty() || saves.empty()) return "";
  // the folder of the saves begins with a backslash and means the one of the game
  return SystemDir() + "../" + saves + "/" + slot + "/QUESTIE.SAV";
}

// The file could not be written, for example because the game is copying it: again at the next look around
static bool g_unkept = false;

static void KeepHero() {
  const std::string file = HeroFile();
  if (file.empty()) return;
  // Written next to it and then put in its place, so that a save never gets half of it
  CreateDirectoryA((SystemDir() + "Questie").c_str(), nullptr);
  const std::string half = SystemDir() + "Questie\\progress.new";
  const char* text = questie_progress(g_core);
  bool good = false;
  if (FILE* f = fopen(half.c_str(), "wb")) {
    good = fputs(text, f) >= 0;
    good = fclose(f) == 0 && good;
  }
  good = good && MoveFileExA(half.c_str(), file.c_str(), MOVEFILE_REPLACE_EXISTING | MOVEFILE_COPY_ALLOWED);
  if (!good && !g_unkept) Log("!!! %s could not be written (%u)", file.c_str(), (unsigned)GetLastError());
  g_unkept = !good;
}

static void LookWhere() {
  if (TellPlace(g_core) || g_unkept) KeepHero();
}

void NewHero() {
  oCLogManager::GetLogManager().Clear();
  questie_new_game(g_core);
  KeepHero();
  // the core waits for what a new game has in its journal
  g_mark = 0;
}

unsigned CheckJournal(char* to, unsigned room) {
  TellTopics();
  return questie_check(g_core, to, room);
}

void __fastcall LoadSavegame_h(oCGame*, void*, int, int);
static auto Hook_LoadSavegame = Union::CreateHook((void*)At(0x0063C2A0, 0x006C67D0), &LoadSavegame_h, Union::HookType::Hook_Detours);
void __fastcall LoadSavegame_h(oCGame* self, void* edx, int slot, int globals) {
  CloseNow();
  // a save without this file must not get the one of the last game
  const std::string file = HeroFile();
  if (!file.empty()) DeleteFileA(file.c_str());
  Hook_LoadSavegame(self, edx, slot, globals);
  ReadSettings();
  if (!g_enabled || !Core()) return;
  std::string progress;
  if (FILE* f = file.empty() ? nullptr : fopen(file.c_str(), "rb")) {
    char part[512];
    while (const size_t n = fread(part, 1, sizeof(part), f)) progress.append(part, n);
    fclose(f);
  }
  const unsigned hero = strtoul(progress.c_str(), nullptr, 10);
  TellStatus();
  TellTopics();
  Ready_Reset();
  Around_Reset();
  questie_load(g_core, progress.c_str());
  TellPlace(g_core);
  KeepHero();
  g_mark = JournalMark();
  int topics = 0, entries = 0;
  EachTopic([&](oCLogTopic& t) {
    topics++;
    EachEntry(t, [&](oCLogEntry&) { entries++; });
  });
  Log("load of slot %d: hero %u in the save, %d topics with %d entries", slot, hero, topics, entries);
}

void __fastcall LoadGame_h(oCGame*, void*, int, const zSTRING&);
static auto Hook_LoadGame = Union::CreateHook((void*)At(0x0063C070, 0x006C65A0), &LoadGame_h, Union::HookType::Hook_Detours);
void __fastcall LoadGame_h(oCGame* self, void* edx, int slot, const zSTRING& world) {
  CloseNow();
  const std::string file = HeroFile();
  if (!file.empty()) DeleteFileA(file.c_str());
  Hook_LoadGame(self, edx, slot, world);
  ReadSettings();
  if (!g_enabled || !Core()) return;
  TellStatus();
  Ready_Reset();
  Around_Reset();
  questie_new_game(g_core);
  KeepHero();
  g_mark = 0;
  Log("new game");
}

// ================================================================ picture
float g_drawTime = 0, g_lookTime = 0;
static zCView* g_view = nullptr;

// A copy of the virtual functions of an object, to replace some of them. The entry in front of the first function says which class the
// object has. Other plugins ask for it with dynamic_cast, and without it the game ends with a runtime error
struct FunctionTable {
  static constexpr int kSize = 64;
  void* entries[kSize + 1];
  void** Of(void* object) {
    memcpy(entries, *(void***)object - 1, sizeof(entries));
    return entries + 1;
  }
};

// After a load Gothic II calculates some pictures without showing them. A message must not use up its time there
static bool Unseen() {
#if defined(__G1)
  return false;
#else
  return ogame && ogame->m_bWorldEntered;
#endif
}

int g_drawn = 0;
static void __fastcall Blit_h(void*, void*) {
  g_drawn++;
  if (!g_core || !zrenderer) return;
  static LARGE_INTEGER before{}, frequency{};
  LARGE_INTEGER now, end;
  QueryPerformanceCounter(&now);
  if (!frequency.QuadPart) QueryPerformanceFrequency(&frequency);
  float seconds = (now.QuadPart - before.QuadPart) / (float)frequency.QuadPart;
  if (seconds > 0.1f || seconds < 0) seconds = 0.1f;
  before = now;

  const bool open = IsOpen();
  if (open) {
    MoveMouse(seconds);
    TellStatus();
    // somebody has just asked for hints
    static int asked = 0;
    const int asks = questie_hints(g_core);
    if (asks && !asked) TellReady(g_core, true);
    asked = asks;
  }
  const bool talking = !open && (Unseen() || !oCInformationManager::GetInformationManager().HasFinished() || (ogame && ogame->IsOnPause()));
  TellAround(g_core, !open && !talking);
  unsigned count = 0;
  const QuestieVertex* v = questie_frame(g_core, (float)zrenderer->vid_xdim, (float)zrenderer->vid_ydim, talking ? 0 : seconds, g_tracker && !talking, &count);
  DrawChart(g_core);
  if (v && count) DrawPicture(g_core, v, count);
  char error[400];
  if (const unsigned n = questie_error(error, sizeof(error))) Log("!!! core: %.*s", (int)n, error);
  if (open && !IsOpen()) OnClosed();
  QueryPerformanceCounter(&end);
  g_drawTime = (end.QuadPart - now.QuadPart) * 1000.0f / frequency.QuadPart;
}

static void PrepareView() {
  static FunctionTable copy;
  g_view = new zCView(0, 0, 8192, 8192);
  void** table = copy.Of(g_view);
  // zCView::Blit is the tenth function in Gothic I and the eleventh in Gothic II. By its place and not by its address: other plugins may have put a function of their own there
  table[At(9, 10)] = (void*)&Blit_h;
  *(void***)g_view = table;
}

// oCGame::Render
void __fastcall Render_h(void*, void*);
static auto Hook_Render = Union::CreateHook((void*)At(0x0063DBE0, 0x006C86A0), &Render_h, Union::HookType::Hook_Detours);
void __fastcall Render_h(void* self, void* edx) {
  ReadSettings();
  if (g_enabled && screen && oCNpc::player && Core()) {
    if (!g_view) PrepareView();
    if (IsOpen()) HideBars();
    // the last one in the list lies on top
    screen->RemoveItem(g_view);
    screen->InsertItem(g_view);
    static int frame = 0;
    if (++frame % 30 == 0 && !IsOpen()) {
      TellJournal(false);
      Hear();
    }
    // the hints and marks change slowly
    if (!IsOpen() && !Unseen()) {
      if (frame % 90 == 0) LookWhere();
      LARGE_INTEGER a, b, f;
      QueryPerformanceCounter(&a);
      TellReady(g_core, false);
      if (questie_wants(g_core)) {
        LookForEnds(g_core);
        LookAround(g_core);
        TellChart(g_core);
      }
      QueryPerformanceCounter(&b);
      QueryPerformanceFrequency(&f);
      g_lookTime = (b.QuadPart - a.QuadPart) * 1000.0f / f.QuadPart;
    }
    const bool free = !IsOpen() && ogame && !ogame->IsOnPause() && oCInformationManager::GetInformationManager().HasFinished();
    static bool was = false;
    const bool down = g_key && zinput->KeyPressed(g_key);
    if (down && !was && free) ShowQuestie();
    was = down;
    // the small map: + closer, - away, * as it was
    static int before = 0;
    const auto held = [](int a, int b) { return zinput->KeyPressed(a) || (b && zinput->KeyPressed(b)); };
    const int zoom = !free || !(questie_wants(g_core) & 4) ? 0
                     : held(KEY_ADD, KEY_EQUALS)           ? 1
                     : held(KEY_SUBTRACT, KEY_MINUS)       ? 2
                     : held(KEY_MULTIPLY, 0)               ? 3
                                                           : 0;
    if (zoom && zoom != before) {
      questie_chart_zoom(g_core, zoom == 1 ? 1 : zoom == 2 ? -1 : 0);
      questie_save(g_core);
    }
    before = zoom;
    Test_OnFrame();
  }
  Hook_Render(self, edx);
}

}  // namespace ENGINE

BOOL WINAPI DllMain(HMODULE, DWORD reason, LPVOID) {
  if (reason == DLL_PROCESS_ATTACH && GetGameVersion() != ENGINE_VERSION) return FALSE;
  return TRUE;
}
