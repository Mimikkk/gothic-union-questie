#include "Tones.h"
#include <algorithm>
#include <cmath>
#include <cstring>

namespace {

constexpr unsigned kRate = 44100;
constexpr float kTurn = 6.2831853f;
constexpr float kMostSeconds = 15;

// Notes by their number: 69 = 440 Hz
float Pitch(int note) { return 440 * powf(2, (note - 69) / 12.0f); }

// A string that is plucked: the high parts die away first
void Pluck(std::vector<float>& to, float start, int note, float loud) {
  const float hz = Pitch(note);
  const size_t from = (size_t)(start * kRate);
  for (int n = 1; n <= 12 && hz * n < 9000; n++) {
    // strings are a little stiff
    const float f = hz * n * sqrtf(1 + 0.0004f * n * n), a = loud / powf((float)n, 1.35f), fall = 2.6f + 1.5f * n;
    for (size_t i = from; i < to.size(); i++) {
      const float t = (i - from) / (float)kRate;
      const float e = expf(-fall * t) * std::min(1.0f, t / 0.004f);
      if (t > 0.1f && e < 0.0005f) break;
      to[i] += a * e * sinf(kTurn * f * t);
    }
  }
}

// A horn: it swells, and gets brighter while it does
void Horn(std::vector<float>& to, float start, float length, int note, float loud) {
  const size_t from = (size_t)(start * kRate);
  // two players are never quite the same
  for (const float off : { -0.0016f, 0.0019f }) {
    const float hz = Pitch(note) * (1 + off);
    for (int n = 1; n <= 10 && hz * n < 8000; n++) {
      for (size_t i = from; i < to.size(); i++) {
        const float t = (i - from) / (float)kRate;
        const float swell = std::min(1.0f, t / 0.05f), end = t < length ? 1.0f : expf(-(t - length) * 7);
        if (end < 0.0005f) break;
        const float e = swell * end * expf(-0.5f * t);
        to[i] += loud * 0.5f * powf(e, 1 + 0.28f * n) / powf((float)n, 0.9f) * sinf(kTurn * hz * n * t);
      }
    }
  }
}

// Some walls around it
void Hall(std::vector<float>& s, float much) {
  std::vector<float> wet(s.size());
  for (const float seconds : { 0.0297f, 0.0371f, 0.0411f, 0.0437f }) {
    const size_t d = (size_t)(seconds * kRate);
    std::vector<float> line(s.size());
    for (size_t i = 0; i < s.size(); i++) {
      line[i] = s[i] + (i >= d ? 0.72f * line[i - d] : 0);
      if (i >= d) wet[i] += 0.25f * line[i - d];
    }
  }
  for (size_t i = 0; i < s.size(); i++) s[i] += much * wet[i];
}

unsigned Word(const unsigned char* b) { return b[0] | b[1] << 8 | b[2] << 16 | (unsigned)b[3] << 24; }
unsigned Half(const unsigned char* b) { return b[0] | b[1] << 8; }

}  // namespace

Wave MakeTone(Tone tone) {
  Wave w;
  if (tone != TONE_ACCEPT && tone != TONE_COMPLETE) return w;
  std::vector<float> s((size_t)(kRate * (tone == TONE_ACCEPT ? 1.4f : 2.0f)));
  if (tone == TONE_ACCEPT) {
    // G major with an added ninth, struck from below
    const int notes[] = { 43, 50, 55, 59, 62, 69 };
    float at = 0;
    for (int n : notes) {
      Pluck(s, at, n, 0.5f);
      at += 0.034f;
    }
    Hall(s, 0.35f);
  } else {
    // C, E, G, and up into F with C on top
    Horn(s, 0.00f, 0.09f, 60, 0.45f);
    Horn(s, 0.13f, 0.09f, 64, 0.48f);
    Horn(s, 0.26f, 0.13f, 67, 0.52f);
    for (int n : { 53, 60, 65, 69, 72 }) Horn(s, 0.44f, 0.75f, n, n == 72 ? 0.5f : 0.33f);
    for (int n : { 77, 81, 84 }) Pluck(s, 0.46f, n, 0.12f);
    Hall(s, 0.4f);
  }
  float most = 0;
  for (float v : s) most = std::max(most, fabsf(v));
  // not louder than the voices of the game
  const float k = 0.5f * 32767 / std::max(most, 0.001f);
  const size_t fade = kRate / 5;
  w.rate = kRate;
  w.channels = 1;
  w.samples.resize(s.size());
  for (size_t i = 0; i < s.size(); i++) w.samples[i] = (int16_t)(s[i] * k * std::min(1.0f, (s.size() - 1 - i) / (float)fade));
  return w;
}

bool ReadWave(const std::vector<unsigned char>& file, Wave& to, std::string& why) {
  const unsigned char* b = file.data();
  const size_t size = file.size();
  auto no = [&](const char* text) {
    why = text;
    return false;
  };
  if (size < 12 || memcmp(b, "RIFF", 4) || memcmp(b + 8, "WAVE", 4)) return no("not a .wav file");
  unsigned kind = 0, channels = 0, rate = 0, bits = 0;
  const unsigned char* data = nullptr;
  size_t length = 0;
  for (size_t at = 12; size - at >= 8;) {
    const size_t part = Word(b + at + 4), left = size - at - 8;
    const unsigned char* p = b + at + 8;
    if (!memcmp(b + at, "fmt ", 4)) {
      if (part < 16 || left < 16) return no("its format is cut off");
      kind = Half(p), channels = Half(p + 2), rate = Word(p + 4), bits = Half(p + 14);
      // the longer form has the real kind behind the rest
      if (kind == 0xFFFE) {
        if (part < 26 || left < 26) return no("its format is cut off");
        kind = Half(p + 24);
      }
    } else if (!memcmp(b + at, "data", 4)) {
      data = p;
      // the length can be wrong when a program was stopped while writing
      length = std::min(part, left);
      break;
    }
    if (part > left) break;
    at += 8 + part;
    if (part & 1 && at < size) at++;
  }
  if (!kind) return no("it has no format");
  if (!((kind == 1 && (bits == 8 || bits == 16 || bits == 24 || bits == 32)) || (kind == 3 && bits == 32)))
    return no("it is compressed or has an unknown format, PCM is needed");
  if (channels < 1 || channels > 2) return no("it has more than two channels");
  if (rate < 4000 || rate > 192000) return no("its sample rate is strange");
  const size_t one = bits / 8, frames = data ? length / (one * channels) : 0;
  if (!frames) return no("there is no sound in it");
  if (frames > (size_t)(rate * kMostSeconds)) return no("it is longer than 15 seconds");
  Wave w;
  w.rate = rate;
  w.channels = channels;
  w.samples.resize(frames * channels);
  for (size_t i = 0; i < w.samples.size(); i++) {
    const unsigned char* p = data + i * one;
    if (kind == 3) {
      float v;
      memcpy(&v, p, 4);
      w.samples[i] = std::isfinite(v) ? (int16_t)(std::clamp(v, -1.0f, 1.0f) * 32767) : 0;
    } else w.samples[i] = bits == 8 ? (int16_t)((p[0] - 128) * 256) : (int16_t)Half(p + one - 2);
  }
  to = std::move(w);
  return true;
}

void Loudness(Wave& w, float volume) {
  const float k = std::isfinite(volume) ? std::clamp(volume, 0.0f, 1.0f) : 0;
  for (int16_t& s : w.samples) s = (int16_t)(s * k);
}
