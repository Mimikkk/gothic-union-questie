// Maps for the small map: a whole world as seen from above, and what lies around the hero below a roof. Without the engine, see tests/check-relief.cpp.
#pragma once
#include <vector>

namespace Relief {

enum Ground : unsigned char { NOTHING, EARTH, STONE, WOOD, METAL, WATER, SNOW };

class Map {
public:
  // The world lies between these points; +x is east, +z is north. `size` = pixels of a side, a power of two
  Map(float x0, float z0, float x1, float z1, int size);
  // A polygon with n corners of x, y, z each. What lies highest is seen
  void Add(const float* corners, int n, Ground ground);
  // Where a point is on the picture, 0 to 1
  float U(float x) const { return (x - left) / span; }
  float V(float z) const { return (top - z) / span; }
  float Span() const { return span; }
  // Like a drawing on parchment: light from the north west, dark lines where something is steep. 0xRRGGBB
  std::vector<unsigned> Paint() const;
  // The same as DXT1, half a byte for each pixel
  std::vector<unsigned char> Pack() const;
private:
  float left, top, span;
  int size;
  // height in steps of 2, and what is there
  std::vector<short> high;
  std::vector<unsigned char> what;
};


// Rooms and caves: only what can be reached on foot from where the hero stands, through doors and over stairs. Whatever lies above it is
// left out, walls are dark lines. First everything is added, then all the rest may run in another thread
class Inside {
public:
  // A square around a point
  Inside(float x, float y, float z, float side, int size);
  // A polygon with n corners of x, y, z each, seen from both sides
  void Add(const float* corners, int n, Ground ground);
  size_t Count() const { return count; }
  // Once: takes away what was added. Goes through it from this point, the feet of the hero. Gives how many square meters there are
  float Fill(float x, float y, float z);
  // The floor that was reached there. False = none
  bool Floor(float x, float z, float& y) const;
  std::vector<unsigned> Paint() const;
  std::vector<unsigned char> Pack() const;
  float U(float x) const { return (x - left) / side; }
  float V(float z) const { return (top - z) / side; }
  float Span() const { return side; }
private:
  enum State : unsigned char { NONE, FLOOR, THING, WALL };
  float left, top, middle, side;
  int size;
  std::vector<float> points;
  std::vector<unsigned char> grounds;
  size_t count = 0;
  // in centimeters from `middle`
  std::vector<short> high;
  std::vector<unsigned char> state, what;
};

}
