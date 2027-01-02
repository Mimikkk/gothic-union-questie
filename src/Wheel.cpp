// The wheel of the mouse.
//
// The engine reads all that the mouse has done since the last picture, piece by piece, but it writes the wheel down with "=" and not
// with "+=": of several notches in one picture only the last one is left. So this one instruction is replaced by a call that also adds.
//
// How much one notch is depends on the dinput.dll next to the game. DirectInput says 120. GRawInput says how many lines Windows
// would scroll, mostly 3. Other files may say something else, so the size of what really comes decides in the end.
//
// ZMOUSEFIX.DLL of Union (it comes with Archolos and is on unless SystemPack.ini says otherwise) reads the mouse in place of the engine.
// The changed instruction never runs then, but the last piece still lies where the engine keeps it. So that is taken when nothing was added.
//
// Where nobody writes the wheel down, the messages of Windows are taken instead.

#include <Windows.h>
#include <Union/Hook.h>
#include <ZenGin/zGothicAPI.h>
#include "Questie.h"
#include <cstring>

namespace ENGINE {

static int* const g_engineWheel = (int*)At(0x0086CCB4, 0x008D1664);
static int g_sum = 0;
// Notches from the messages of Windows, until the engine has seen one itself
static float g_told = 0;
static bool g_seen = false;
static HHOOK g_listener = nullptr;

static LRESULT CALLBACK Listen(int code, WPARAM taken, LPARAM about) {
  const MSG* m = (const MSG*)about;
  if (code == HC_ACTION && taken == PM_REMOVE && m->message == WM_MOUSEWHEEL && !g_seen) g_told += GET_WHEEL_DELTA_WPARAM(m->wParam) / (float)WHEEL_DELTA;
  return CallNextHookEx(g_listener, code, taken, about);
}

// in place of "mov [g_engineWheel], eax". Nothing else may change, also not the flags
static __declspec(naked) void AddWheel() {
  __asm {
    pushfd
    push ecx
    mov ecx, g_engineWheel
    mov [ecx], eax
    add g_sum, eax
    pop ecx
    popfd
    ret
  }
}

static void Prepare() {
  static bool done = false;
  if (done) return;
  done = true;
  g_listener = SetWindowsHookExA(WH_GETMESSAGE, &Listen, nullptr, GetCurrentThreadId());
  unsigned char* at = (unsigned char*)At(0x004C8003, 0x004D3E6A);
  unsigned char was[5] = { 0xA3 }, now[5] = { 0xE8 };
  memcpy(was + 1, &g_engineWheel, 4);
  // Somebody else has changed it: then the last notch of each picture has to do
  if (memcmp(at, was, 5)) {
    Log("!!! the wheel is read by another plugin");
    return;
  }
  const int way = (int)((char*)&AddWheel - (char*)at) - 5;
  memcpy(now + 1, &way, 4);
  DWORD old = 0;
  if (!VirtualProtect(at, 5, PAGE_EXECUTE_READWRITE, &old)) return;
  memcpy(at, now, 5);
  VirtualProtect(at, 5, old, &old);
  FlushInstructionCache(GetCurrentProcess(), at, 5);
}

static float Notch(int came) {
  static float notch = 0;
  static bool sure = false;
  // Lines and not parts of 120, or the other way round
  if (notch && came && !sure) {
    const int size = abs(came);
    const float was = notch;
    if (notch == 120 && size < 15) notch = (float)size;
    else if (notch < 15 && size >= 120 && size % 120 == 0) notch = 120;
    sure = true;
    if (notch != was) Log("one notch of the wheel is %.0f and not %.0f", notch, was);
  }
  if (notch) return notch;
  notch = 120;
  const HMODULE input = GetModuleHandleA("dinput.dll");
  if (input && GetProcAddress(input, "DInputToRawInput")) {
    // -1 = a whole page: then it says 1. 0 = nothing is scrolled, and nothing is said
    UINT lines = 3;
    SystemParametersInfoA(SPI_GETWHEELSCROLLLINES, 0, &lines, 0);
    notch = lines == WHEEL_PAGESCROLL || !lines ? 1.0f : (float)lines;
  }
  Log("one notch of the wheel is %.0f", notch);
  return notch;
}

static float Take() {
  Prepare();
  const int last = *g_engineWheel, sum = g_sum ? g_sum : last;
  // Each piece counts once, also when the mouse is not read again before the next question
  g_sum = *g_engineWheel = 0;
  // The last single piece says how large one is, the sum can be several
  const float notches = sum / Notch(last ? last : sum), told = g_told;
  g_told = 0;
  if (sum) {
    g_seen = true;
    return notches;
  }
  static bool said = false;
  if (told && !g_seen && !said) {
    said = true;
    Log("the wheel comes from the messages of Windows");
  }
  return g_seen ? 0 : told;
}

static float g_took = 0;

float TakeWheel() {
  const float notches = Take();
  g_took += notches;
  return notches;
}

// All that the window has got since the last question
float TestTook() {
  const float all = g_took;
  g_took = 0;
  return all;
}

void TestWheel(int notches) {
  Prepare();
  const int one = (int)(notches < 0 ? -Notch(0) : Notch(0));
  // one by one, as the engine reads them
  for (int i = 0; i < abs(notches); i++) {
    *g_engineWheel = one;
    g_sum += one;
  }
}

void TestKept(int notches) {
  Prepare();
  *g_engineWheel = (int)(notches * Notch(0));
}

}  // namespace ENGINE
