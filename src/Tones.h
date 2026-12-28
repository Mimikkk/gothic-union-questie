#pragma once
// The sounds of Questie, without the engine and without Windows, so that they can be tested alone.
#include <cstdint>
#include <string>
#include <vector>

enum Tone { TONE_NONE, TONE_ACCEPT, TONE_COMPLETE };

struct Wave {
  unsigned rate = 0, channels = 0;
  std::vector<int16_t> samples;
  float Seconds() const { return rate && channels ? samples.size() / channels / (float)rate : 0; }
};

// Made by calculation: a warm chord like from a lute, or a brighter rising call that ends in a chord of horns
Wave MakeTone(Tone tone);

// A .wav of the player: PCM with 8, 16, 24 or 32 bits or 32 bit float, one or two channels, at most 15 seconds.
// False = it cannot be used, and `why` says so. Any bytes may come
bool ReadWave(const std::vector<unsigned char>& file, Wave& to, std::string& why);

// 0 = silent, 1 = as loud as it is
void Loudness(Wave& w, float volume);
