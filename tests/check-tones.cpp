// The sounds without the game: tones <folder>. Checks them, writes them down to listen to, and gives the reader broken files.
#include "../src/Tones.h"
#include <algorithm>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <random>

static int g_bad = 0;
#define CHECK(x)                                   \
  do {                                             \
    if (!(x)) {                                    \
      printf("WRONG line %d: %s\n", __LINE__, #x); \
      g_bad++;                                     \
    }                                              \
  } while (0)

static void Put(std::vector<unsigned char>& b, unsigned v, int n) {
  for (int i = 0; i < n; i++) b.push_back((unsigned char)(v >> (8 * i)));
}

static std::vector<unsigned char> File(unsigned kind, unsigned channels, unsigned rate, unsigned bits, const std::vector<unsigned char>& data,
                                       bool extra = false) {
  std::vector<unsigned char> b;
  auto text = [&](const char* t) { b.insert(b.end(), t, t + 4); };
  text("RIFF");
  Put(b, 0, 4);
  text("WAVE");
  if (extra) {
    text("LIST");
    Put(b, 3, 4);
    Put(b, 0, 4);
  }
  text("fmt ");
  Put(b, 16, 4);
  Put(b, kind, 2);
  Put(b, channels, 2);
  Put(b, rate, 4);
  Put(b, rate * channels * bits / 8, 4);
  Put(b, channels * bits / 8, 2);
  Put(b, bits, 2);
  text("data");
  Put(b, (unsigned)data.size(), 4);
  b.insert(b.end(), data.begin(), data.end());
  return b;
}

// How much of a frequency is in a part of the sound
static float Part(const Wave& w, float from, float to, float hz) {
  double a = 0, b = 0;
  const size_t i0 = (size_t)(from * w.rate), i1 = (size_t)(to * w.rate);
  for (size_t i = i0; i < i1 && i < w.samples.size(); i++) {
    a += w.samples[i] * cos(6.2831853 * hz * i / w.rate);
    b += w.samples[i] * sin(6.2831853 * hz * i / w.rate);
  }
  return (float)(sqrt(a * a + b * b) / (i1 - i0));
}

int main(int count, char** args) {
  for (Tone t : { TONE_ACCEPT, TONE_COMPLETE }) {
    const Wave w = MakeTone(t);
    int most = 0, step = 0;
    for (size_t i = 0; i < w.samples.size(); i++) {
      most = std::max(most, abs(w.samples[i]));
      if (i) step = std::max(step, abs(w.samples[i] - w.samples[i - 1]));
    }
    printf("tone %d: %.2f s, loudest %d, largest step %d, first %d, last %d\n", t, w.Seconds(), most, step, w.samples[0], w.samples.back());
    CHECK(w.Seconds() >= 1 && w.Seconds() <= 2);
    CHECK(most > 12000 && most < 20000);
    CHECK(abs(w.samples[0]) < 50 && abs(w.samples.back()) < 50);
    std::vector<unsigned char> raw(w.samples.size() * 2);
    memcpy(raw.data(), w.samples.data(), raw.size());
    const auto file = File(1, 1, w.rate, 16, raw);
    Wave again;
    std::string why;
    CHECK(ReadWave(file, again, why) && again.samples == w.samples);
    if (count > 1)
      if (FILE* f = fopen((std::string(args[1]) + (t == TONE_ACCEPT ? "/quest-accept.wav" : "/quest-complete.wav")).c_str(), "wb")) {
        fwrite(file.data(), 1, file.size(), f);
        fclose(f);
      }
  }
  // the call rises: C, E, G
  const Wave w = MakeTone(TONE_COMPLETE);
  const float c = 261.6f, e = 329.6f, g = 392.0f;
  CHECK(Part(w, 0.02f, 0.12f, c) > 2 * Part(w, 0.02f, 0.12f, e));
  CHECK(Part(w, 0.17f, 0.25f, e) > Part(w, 0.17f, 0.25f, c) && Part(w, 0.17f, 0.25f, e) > Part(w, 0.17f, 0.25f, g));
  CHECK(Part(w, 0.32f, 0.42f, g) > Part(w, 0.32f, 0.42f, e));

  Wave r;
  std::string why;
  // each kind of numbers gives the same loudness
  float half = 0.5f;
  unsigned char fl[4];
  memcpy(fl, &half, 4);
  CHECK(ReadWave(File(1, 1, 8000, 8, { 192 }), r, why) && r.samples[0] == 16384);
  CHECK(ReadWave(File(1, 1, 8000, 16, { 0, 0x40 }), r, why) && r.samples[0] == 16384);
  CHECK(ReadWave(File(1, 1, 8000, 24, { 9, 0, 0x40 }), r, why) && r.samples[0] == 16384);
  CHECK(ReadWave(File(1, 1, 8000, 32, { 9, 9, 0, 0x40 }), r, why) && r.samples[0] == 16384);
  CHECK(ReadWave(File(3, 1, 8000, 32, { fl[0], fl[1], fl[2], fl[3] }), r, why) && r.samples[0] == 16383);
  CHECK(ReadWave(File(1, 2, 48000, 16, { 1, 0, 2, 0, 3 }, true), r, why) && r.channels == 2 && r.samples.size() == 2);
  const std::vector<unsigned char> some(400, 7);
  for (const auto& f :
       { std::vector<unsigned char>{}, some, File(85, 2, 44100, 16, some), File(1, 6, 44100, 16, some), File(1, 1, 0, 16, some), File(1, 1, 44100, 12, some),
         File(1, 1, 44100, 16, {}), File(1, 0, 44100, 16, some), File(1, 1, 4000, 8, std::vector<unsigned char>(70000, 128)) }) {
    why.clear();
    CHECK(!ReadWave(f, r, why) && !why.empty());
    printf("refused: %s\n", why.c_str());
  }
  // cut off everywhere, and with bytes that make no sense
  const auto good = File(1, 2, 44100, 16, some, true);
  for (size_t n = 0; n <= good.size(); n++) ReadWave(std::vector<unsigned char>(good.begin(), good.begin() + n), r, why);
  std::mt19937 dice(1);
  for (int k = 0; k < 200000; k++) {
    auto f = good;
    for (int j = 0; j < 4; j++) f[dice() % 64] = (unsigned char)(dice() % 3 ? dice() : 255);
    f.resize(dice() % (f.size() + 1));
    f.shrink_to_fit();
    ReadWave(f, r, why);
  }
  Wave v{ 8000, 1, { 1000, -1000 } };
  Loudness(v, 0.5f);
  CHECK(v.samples[0] == 500 && v.samples[1] == -500);
  Loudness(v, NAN);
  CHECK(v.samples[0] == 0);
  printf(g_bad ? "%d WRONG\n" : "EVERYTHING IS RIGHT\n", g_bad);
  return g_bad;
}
