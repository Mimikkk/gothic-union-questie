// A sound when a quest is taken and when one is done. The core says when.
//
// Everything that could take time, reading a file and opening the sound card, happens in a thread of its own: no picture waits for it.
#include <Windows.h>
#include <mmsystem.h>
#include <Union/Hook.h>
#include <ZenGin/zGothicAPI.h>
#include "Questie.h"
#include "Tones.h"
#include <algorithm>
#include <atomic>
#include <cmath>

namespace ENGINE {

struct Asked {
  Tone tone;
  float volume;
};
static std::atomic<Asked> g_asked{ Asked{ TONE_NONE, 0 } };
static HANDLE g_wake = nullptr;
static std::string* g_folder = nullptr;

// The file of the player, or the sound that is made here
static Wave Get(Tone tone) {
  const std::string name = tone == TONE_ACCEPT ? "quest-accept.wav" : "quest-complete.wav";
  Wave w;
  HANDLE f = CreateFileA((*g_folder + name).c_str(), GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, nullptr, OPEN_EXISTING, 0, nullptr);
  if (f != INVALID_HANDLE_VALUE) {
    std::string why = "it is larger than 16 MB";
    bool good = false;
    LARGE_INTEGER size{};
    if (GetFileSizeEx(f, &size) && size.QuadPart <= 16 << 20) {
      std::vector<unsigned char> bytes((size_t)size.QuadPart);
      DWORD got = 0;
      if (ReadFile(f, bytes.data(), (DWORD)bytes.size(), &got, nullptr)) {
        bytes.resize(got);
        good = ReadWave(bytes, w, why);
      } else why = "it could not be read";
    }
    CloseHandle(f);
    if (good) {
      Log("sound: %s of the player, %.1f s", name.c_str(), w.Seconds());
      return w;
    }
    Log("!!! sound: %s is not used, %s", name.c_str(), why.c_str());
  }
  // made once
  static Wave own[2];
  Wave& mine = own[tone == TONE_ACCEPT ? 0 : 1];
  if (mine.samples.empty()) mine = MakeTone(tone);
  return mine;
}

static void Play(Wave& w) {
  WAVEFORMATEX format{ WAVE_FORMAT_PCM, (WORD)w.channels, w.rate, w.rate * w.channels * 2, (WORD)(w.channels * 2), 16, 0 };
  HWAVEOUT out = nullptr;
  const MMRESULT opened = waveOutOpen(&out, WAVE_MAPPER, &format, 0, 0, CALLBACK_NULL);
  if (opened != MMSYSERR_NOERROR) {
    Log("!!! sound: Windows does not play it (%u)", opened);
    return;
  }
  WAVEHDR head{};
  head.lpData = (LPSTR)w.samples.data();
  head.dwBufferLength = (DWORD)(w.samples.size() * 2);
  if (waveOutPrepareHeader(out, &head, sizeof(head)) == MMSYSERR_NOERROR && waveOutWrite(out, &head, sizeof(head)) == MMSYSERR_NOERROR) {
    // until its end, or until the next one is wanted. Never forever, when a sound card disappears
    const ULONGLONG until = GetTickCount64() + (ULONGLONG)(w.Seconds() * 1000) + 1500;
    while (!(head.dwFlags & WHDR_DONE) && GetTickCount64() < until && g_asked.load().tone == TONE_NONE) Sleep(20);
  }
  waveOutReset(out);
  waveOutUnprepareHeader(out, &head, sizeof(head));
  waveOutClose(out);
}

static DWORD WINAPI Player(void*) {
  for (;;) {
    WaitForSingleObject(g_wake, INFINITE);
    const Asked a = g_asked.exchange(Asked{ TONE_NONE, 0 });
    if (a.tone == TONE_NONE) continue;
    // without memory there is no sound, and nothing else happens
    try {
      Wave w = Get(a.tone);
      Loudness(w, a.volume);
      Play(w);
    } catch (...) { Log("!!! sound: no memory"); }
  }
}

void PlayTone(int tone) {
  if (tone != TONE_ACCEPT && tone != TONE_COMPLETE) return;
  // As the player has set the sounds of the game. The engine itself is no help here: in Gothic I it answers 0 although it plays.
  // The ear hears a tenth of the power as half as loud, so a low setting must not make it vanish
  float volume = zoptions && zoptions->ReadBool("SOUND", "soundEnabled", TRUE) ? zoptions->ReadReal("SOUND", "soundVolume", 1.0f) : 0;
  volume = volume > 0 ? sqrtf((std::min)(volume, 1.0f)) : 0;
  Log("sound: a quest is %s, volume %.2f", tone == TONE_ACCEPT ? "taken" : "done", volume);
  if (!(volume > 0)) return;
  if (!g_wake) {
    char path[MAX_PATH] = {};
    GetModuleFileNameA(nullptr, path, sizeof(path));
    const std::string exe = path;
    g_folder = new std::string(exe.substr(0, exe.find_last_of("\\/") + 1) + "Questie\\");
    g_wake = CreateEventA(nullptr, FALSE, FALSE, nullptr);
    HANDLE t = g_wake ? CreateThread(nullptr, 256 << 10, &Player, nullptr, STACK_SIZE_PARAM_IS_A_RESERVATION, nullptr) : nullptr;
    if (!t) {
      Log("!!! sound: no thread");
      return;
    }
    CloseHandle(t);
  }
  g_asked = Asked{ (Tone)tone, volume };
  SetEvent(g_wake);
}

}  // namespace ENGINE
