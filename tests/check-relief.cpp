// The ground of the small map, checked without the game.
#include "../src/Relief.h"
#include <Windows.h>
#undef min
#undef max
#include <memory>
#include <cmath>
#include <cstdio>
#include <cstring>
#include <limits>
#include <random>
using namespace Relief;

static int g_bad = 0;
static void Check(bool good, const char* what) {
  printf("%s  %s\n", good ? "ok " : "BAD", what);
  g_bad += !good;
}

// a pixel of DXT1
static unsigned At(const std::vector<unsigned char>& d, int size, int x, int y) {
  const unsigned char* b = &d[((size_t)(y / 4) * (size / 4) + x / 4) * 8];
  unsigned short c[2];
  unsigned bits;
  memcpy(c, b, 4);
  memcpy(&bits, b + 4, 4);
  const int code = bits >> (2 * (y % 4 * 4 + x % 4)) & 3;
  unsigned out = 0;
  for (int shift : { 11, 5, 0 }) {
    const int most = shift == 5 ? 63 : 31, p = (c[0] >> shift & most) * 255 / most, q = (c[1] >> shift & most) * 255 / most;
    out = out << 8 | (code == 0 ? p : code == 1 ? q : code == 2 ? (2 * p + q) / 3 : (p + 2 * q) / 3);
  }
  return out;
}
static bool Near(unsigned a, unsigned b, int by) {
  for (int s : { 0, 8, 16 })
    if (std::abs((int)(a >> s & 255) - (int)(b >> s & 255)) > by) return false;
  return true;
}

// A box of walls from (x0, z0) to (x1, z1), with an opening of 1 m in the middle of its south side
static void Box(Inside& in, float x0, float z0, float x1, float z1, float y0, float y1, bool door) {
  const auto wall = [&](float ax, float az, float bx, float bz) {
    const float c[] = { ax, y0, az, ax, y1, az, bx, y1, bz, bx, y0, bz };
    in.Add(c, 4, STONE);
  };
  wall(x0, z0, x0, z1);
  wall(x0, z1, x1, z1);
  wall(x1, z1, x1, z0);
  const float m = (x0 + x1) / 2;
  wall(x0, z0, door ? m - 50 : m, z0);
  wall(door ? m + 50 : m, z0, x1, z0);
}
static void Flat(Inside& in, float x0, float z0, float x1, float z1, float y, Ground g) {
  const float c[] = { x0, y, z0, x0, y, z1, x1, y, z1, x1, y, z0 };
  in.Add(c, 4, g);
}

static void Below() {
  const auto world = [](float x, float y, float z) {
    auto in = std::make_unique<Inside>(x, y, z, 7200.0f, 512);
    Flat(*in, -5000, -5000, 5000, 5000, 0, EARTH);
    // a house with a door, a table, a roof and an upper floor with a way up; and one without a door
    Box(*in, -500, -500, 500, 500, 0, 600, true);
    Flat(*in, -520, -520, 520, 520, 610, WOOD);
    Flat(*in, -500, 0, 200, 500, 300, WOOD);
    const float stairs[] = { 300, 0, -400, 300, 300, 100, 480, 300, 100, 480, 0, -400 };
    in->Add(stairs, 4, WOOD);
    Flat(*in, 200, 100, 500, 500, 300, WOOD);
    Box(*in, -300, -350, -150, -200, 0, 80, false);
    Flat(*in, -300, -350, -150, -200, 80, WOOD);
    Box(*in, 1500, -500, 2500, 500, 0, 600, false);
    Flat(*in, 1500, -500, 2500, 500, 610, WOOD);
    // a cave below, with water, and the sea above a cabin
    Flat(*in, -2000, -2000, 0, 2000, -900, STONE);
    Flat(*in, -2000, -2000, 0, 2000, -400, STONE);
    Box(*in, -2000, -2000, 0, 2000, -900, -400, false);
    Flat(*in, -2000, 1000, 0, 2000, -850, WATER);
    return in;
  };
  float y = 0;
  auto in = world(0, 0, 300);
  LARGE_INTEGER a, b, f;
  QueryPerformanceCounter(&a);
  const float room = in->Fill(0, 5, -100);
  in->Pack();
  QueryPerformanceCounter(&b);
  QueryPerformanceFrequency(&f);
  printf("     %.0f square meters, %.1f ms\n", room, (b.QuadPart - a.QuadPart) * 1000.0 / f.QuadPart);
  Check(in->Floor(0, -100, y) && std::fabs(y) < 2, "the room below a roof and an upper floor is seen");
  Check(in->Floor(0, 300, y) && std::fabs(y) < 2, "where two floors lie above each other, it is that of the hero");
  Check(in->Floor(0, -1500, y) && std::fabs(y) < 2, "through the door to the outside");
  Check(in->Floor(390, -150, y) && y > 100 && y < 200, "up the stairs");
  Check(!in->Floor(2000, 0, y), "a house without a door stays dark");
  Check(!in->Floor(-225, -275, y), "a table is no floor");
  const auto p = in->Paint();
  const auto at = [&](const Inside& i, const std::vector<unsigned>& q, float x, float z) { return q[(size_t)(i.V(z) * 512) * 512 + (size_t)(i.U(x) * 512)]; };
  Check(at(*in, p, -225, -275) != at(*in, p, 0, -100) && at(*in, p, -225, -275) != at(*in, p, 2000, 0), "but it is on the map");
  Check((at(*in, p, -500, 200) >> 16) < (at(*in, p, 0, -100) >> 17), "walls are dark lines");
  in = world(0, 300, 300);
  in->Fill(0, 305, 300);
  Check(in->Floor(0, 300, y) && std::fabs(y - 300) < 2, "upstairs it is the upper floor");
  in = world(-1000, -900, 0);
  const float cave = in->Fill(-1000, -895, 0);
  Check(cave > 700 && cave < 820 && in->Floor(-1000, 500, y) && std::fabs(y + 900) < 2 && !in->Floor(1000, 0, y), "a cave: only the cave");
  const auto q = in->Paint();
  Check((at(*in, q, -1000, 1500) & 255) > (at(*in, q, -1000, 1500) >> 16) && (at(*in, q, -1000, 0) & 255) < (at(*in, q, -1000, 0) >> 16), "with its water");
  in = std::make_unique<Inside>(0.0f, 0.0f, 0.0f, 7200.0f, 512);
  Check(in->Fill(0, 0, 0) == 0 && in->Pack().size() == 131072, "nothing at all");
  std::mt19937 r(2);
  const float odd[] = { 0, 1e30f, -1e30f, std::numeric_limits<float>::infinity(), std::numeric_limits<float>::quiet_NaN(), 3600, -3600, 1e5f, 1e-20f };
  for (int i = 0; i < 20000; i++) {
    float c[12];
    for (float& v : c) v = r() % 3 ? (float)(int)(r() % 4000) - 2000 : odd[r() % 9];
    in->Add(c, 4, (Ground)(1 + r() % 6));
  }
  in->Fill(10, 0, 10);
  in->Pack();
  in->Fill(1e30f, 1e30f, 1e30f);
  Check(true, "20000 broken polygons around the hero");
}

int main() {
  // 1000 x 500 m, a flat ground, water in the north east, and a hut that stands on the ground in the south west
  Map m(-50000, 0, 50000, 50000, 256);
  const float ground[] = { -50000, 0, 0, -50000, 0, 50000, 50000, 0, 50000, 50000, 0, 0 };
  const float water[] = { 20000, 100, 30000, 20000, 100, 50000, 50000, 100, 50000, 50000, 100, 30000 };
  const float hut[] = { -40000, 600, 5000, -40000, 600, 15000, -30000, 600, 15000, -30000, 600, 5000 };
  m.Add(hut, 4, WOOD);
  m.Add(ground, 4, EARTH);
  m.Add(water, 4, WATER);
  const auto p = m.Paint();
  auto at = [&](float x, float z) { return p[(size_t)(m.V(z) * 256) * 256 + (size_t)(m.U(x) * 256)]; };
  const unsigned earth = at(0, 20000), lake = at(35000, 40000), roof = at(-35000, 10000), nothing = p[0];
  Check(m.V(50000) < m.V(0) && m.U(-50000) < m.U(50000), "north is up and east is to the right");
  Check(std::fabs((m.U(50000) - m.U(-50000)) - (m.V(0) - m.V(100000))) < 1e-4, "a meter is as long in both directions");
  Check(earth != lake && earth != roof && lake != roof && nothing != earth, "ground, water, a hut and nothing look different");
  Check((lake & 255) > (lake >> 16 & 255), "water is blue");
  // small triangles leave no holes between them
  Map n(0, 0, 10000, 10000, 256);
  for (int x = 0; x < 50; x++)
    for (int z = 0; z < 50; z++) {
      const float a = x * 200.0f, b = z * 200.0f, c = a + 200, d = b + 200;
      const float one[] = { a, 0, b, a, 0, d, c, 0, d }, two[] = { a, 0, b, c, 0, d, c, 0, b };
      n.Add(one, 3, EARTH);
      n.Add(two, 3, EARTH);
    }
  const auto q = n.Paint();
  int holes = 0;
  for (int y = 6; y < 250; y++)
    for (int x = 6; x < 250; x++) holes += q[(size_t)y * 256 + x] != q[128 * 256 + 128];
  Check(!holes, "no holes between small triangles");
  const auto packed = m.Pack();
  int wrong = 0;
  for (int y = 0; y < 256; y++)
    for (int x = 0; x < 256; x++) wrong += !Near(At(packed, 256, x, y), p[(size_t)y * 256 + x], 40);
  printf("     %d of 65536 pixels differ much after packing\n", wrong);
  Check(packed.size() == 32768 && wrong < 300 && Near(At(packed, 256, 128, 128), p[128 * 256 + 128], 8), "packed, it is the same picture");
  // numbers that make no sense must not write beyond the picture
  std::mt19937 r(1);
  const float odd[] = {
    0,     1e30f,  -1e30f, std::numeric_limits<float>::infinity(), -std::numeric_limits<float>::infinity(), std::numeric_limits<float>::quiet_NaN(),
    49999, -50001, 1e-20f
  };
  for (int i = 0; i < 20000; i++) {
    float c[15];
    for (float& f : c) f = r() % 3 ? odd[r() % 9] : (float)(int)(r() % 200000) - 100000;
    m.Add(c, 3 + r() % 3, (Ground)(1 + r() % 6));
  }
  m.Pack();
  Check(true, "20000 broken polygons");
  Below();
  puts(g_bad ? "BAD" : "EVERYTHING IS RIGHT");
  return g_bad;
}
