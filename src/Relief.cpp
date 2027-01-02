#include "Relief.h"
#include <algorithm>
#include <cmath>
#include <cstring>

namespace Relief {

Map::Map(float x0, float z0, float x1, float z1, int size) : size(size), high((size_t)size * size, -32768), what((size_t)size * size, NOTHING) {
  // a square, with the world in its middle
  span = (std::max)((std::max)(x1 - x0, z1 - z0) * 1.02f, 1.0f);
  left = (x0 + x1 - span) / 2;
  top = (z0 + z1 + span) / 2;
}

void Map::Add(const float* c, int n, Ground ground) {
  const float k = size / span;
  auto X = [&](int i) { return (c[3 * i] - left) * k - 0.5f; };
  auto Y = [&](int i) { return (top - c[3 * i + 2]) * k - 0.5f; };
  for (int i = 1; i + 1 < n; i++) {
    const float ax = X(0), ay = Y(0), bx = X(i), by = Y(i), cx = X(i + 1), cy = Y(i + 1);
    const float area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
    if (!(std::fabs(area) > 1e-5f)) continue;
    // not beyond the picture, also with numbers that make no sense
    const float x0 = (std::max)(0.0f, std::ceil((std::min)({ ax, bx, cx }))), x1 = (std::min)(size - 1.0f, std::floor((std::max)({ ax, bx, cx })));
    const float y0 = (std::max)(0.0f, std::ceil((std::min)({ ay, by, cy }))), y1 = (std::min)(size - 1.0f, std::floor((std::max)({ ay, by, cy })));
    if (!(x0 <= x1) || !(y0 <= y1)) continue;
    const float h0 = c[1], h1 = c[3 * i + 1], h2 = c[3 * i + 4];
    const float ux = (cy - ay) / area, uy = -(cx - ax) / area, vx = -(by - ay) / area, vy = (bx - ax) / area;
    for (int y = (int)y0; y <= (int)y1; y++) {
      for (int x = (int)x0; x <= (int)x1; x++) {
        const float u = (x - ax) * ux + (y - ay) * uy, v = (x - ax) * vx + (y - ay) * vy;
        if (u < -1e-4f || v < -1e-4f || u + v > 1.0001f) continue;
        const short h = (short)std::clamp((h0 + u * (h1 - h0) + v * (h2 - h0)) / 2, -32767.0f, 32767.0f);
        const size_t at = (size_t)y * size + x;
        if (what[at] && h <= high[at]) continue;
        high[at] = h;
        what[at] = ground;
      }
    }
  }
}

static const float tones[7][3] = {
  { 34, 29, 24 }, { 178, 152, 108 }, { 150, 134, 108 }, { 128, 90, 56 }, { 118, 112, 104 }, { 92, 112, 118 }, { 206, 202, 192 }
};

std::vector<unsigned> Map::Paint() const {
  std::vector<unsigned> out((size_t)size * size);
  // units of the world for one step of height across one pixel
  const float slope = 2.0f / (span / size);
  for (int y = 0; y < size; y++) {
    for (int x = 0; x < size; x++) {
      const size_t at = (size_t)y * size + x;
      const float* t = tones[what[at]];
      float light = 1;
      if (what[at]) {
        auto h = [&](int dx, int dy) {
          const int a = std::clamp(x + dx, 0, size - 1), b = std::clamp(y + dy, 0, size - 1);
          const size_t i = (size_t)b * size + a;
          return what[i] ? (float)high[i] : (float)high[at];
        };
        const float dx = (h(1, 0) - h(-1, 0)) * 0.5f * slope, dy = (h(0, 1) - h(0, -1)) * 0.5f * slope;
        // the ground rises towards the south east: it looks at the light
        if (what[at] != WATER) light = std::clamp(1 + 0.42f * (dx + dy) / std::sqrt(1 + dx * dx + dy * dy), 0.6f, 1.3f);
        const float steep = std::sqrt(dx * dx + dy * dy);
        // walls and cliffs, as if with ink
        light *= 1 - 0.55f * std::clamp((steep - 1.1f) / 1.6f, 0.0f, 1.0f);
        // a shore
        if (what[at] == WATER)
          for (int k = 0; k < 4; k++) {
            const int a = std::clamp(x + (k == 0) - (k == 1), 0, size - 1), b = std::clamp(y + (k == 2) - (k == 3), 0, size - 1);
            const unsigned char o = what[(size_t)b * size + a];
            if (o && o != WATER) {
              light *= 0.62f;
              break;
            }
          }
      }
      unsigned c = 0;
      for (int k = 0; k < 3; k++) c = c << 8 | (unsigned)std::clamp(t[k] * light * 0.74f, 0.0f, 255.0f);
      out[at] = c;
    }
  }
  return out;
}

static std::vector<unsigned char> PackDxt(const std::vector<unsigned>& p, int size) {
  std::vector<unsigned char> out((size_t)size * size / 2);
  auto part = [](unsigned c, int k) { return (int)(c >> (16 - 8 * k) & 255); };
  size_t to = 0;
  for (int y = 0; y < size; y += 4) {
    for (int x = 0; x < size; x += 4) {
      unsigned c[16];
      int low = 1 << 20, most = -1;
      unsigned dark = 0, bright = 0;
      for (int i = 0; i < 16; i++) {
        c[i] = p[(size_t)(y + i / 4) * size + x + i % 4];
        const int l = 2 * part(c[i], 0) + 4 * part(c[i], 1) + part(c[i], 2);
        if (l < low) {
          low = l;
          dark = c[i];
        }
        if (l > most) {
          most = l;
          bright = c[i];
        }
      }
      auto pack = [&](unsigned v) { return (unsigned short)((part(v, 0) >> 3) << 11 | (part(v, 1) >> 2) << 5 | part(v, 2) >> 3); };
      unsigned short a = pack(bright), b = pack(dark);
      unsigned bits = 0;
      // a > b means four tones without anything to look through
      if (a < b) {
        std::swap(a, b);
        std::swap(bright, dark);
      }
      if (a > b) {
        int d[3], length = 0;
        for (int k = 0; k < 3; k++) {
          d[k] = part(dark, k) - part(bright, k);
          length += d[k] * d[k];
        }
        for (int i = 0; i < 16; i++) {
          int along = 0;
          for (int k = 0; k < 3; k++) along += (part(c[i], k) - part(bright, k)) * d[k];
          const int step = length ? std::clamp((along * 6 + length) / (2 * length), 0, 3) : 0;
          static const unsigned code[4] = { 0, 2, 3, 1 };
          bits |= code[step] << (2 * i);
        }
      }
      memcpy(&out[to], &a, 2);
      memcpy(&out[to + 2], &b, 2);
      memcpy(&out[to + 4], &bits, 4);
      to += 8;
    }
  }
  return out;
}

std::vector<unsigned char> Map::Pack() const { return PackDxt(Paint(), size); }

// --- below a roof ---

// Centimeters: a step that can be climbed, free room above a floor, and the part of it in which something is a wall
constexpr int kClimb = 55, kRoom = 160, kLow = 45, kHigh = 150;
// Walls are cut at every so many centimeters
constexpr float kCut = 30;
constexpr float kReach = 1500;

Inside::Inside(float x, float y, float z, float side, int size)
    : left(x - side / 2),
      top(z + side / 2),
      middle(y),
      side(side),
      size(size),
      high((size_t)size * size),
      state((size_t)size * size),
      what((size_t)size * size) {}

void Inside::Add(const float* c, int n, Ground ground) {
  for (int i = 1; i + 1 < n; i++) {
    const float* p[3] = { c, c + 3 * i, c + 3 * i + 3 };
    float low[3], most[3];
    for (int k = 0; k < 3; k++) {
      low[k] = (std::min)({ p[0][k], p[1][k], p[2][k] });
      most[k] = (std::max)({ p[0][k], p[1][k], p[2][k] });
    }
    // also false for numbers that make no sense
    if (!(most[0] >= left && low[0] <= left + side && most[2] >= top - side && low[2] <= top && most[1] >= middle - kReach && low[1] <= middle + kReach))
      continue;
    if (!(most[0] - low[0] < 1e6f && most[1] - low[1] < 1e6f && most[2] - low[2] < 1e6f)) continue;
    for (const float* q : p) points.insert(points.end(), q, q + 3);
    grounds.push_back(ground);
    count++;
  }
}

float Inside::Fill(float x, float y, float z) {
  struct Sample {
    int at;
    short h;
    unsigned char ground;
    bool wall;
  };
  std::vector<Sample> all;
  // the game has little memory: far more than any place needs
  constexpr size_t kMost = 4000000;
  all.reserve((std::min)(grounds.size() * 8, kMost));
  const float k = size / side;
  const auto put = [&](int px, int py, float h, unsigned char g, bool wall) {
    if (px >= 0 && py >= 0 && px < size && py < size && all.size() < kMost && h > -kReach && h < kReach) all.push_back({ py * size + px, (short)h, g, wall });
  };
  for (size_t t = 0; t < grounds.size(); t++) {
    const float* p = &points[9 * t];
    float X[3], Y[3], H[3];
    for (int i = 0; i < 3; i++) {
      X[i] = (p[3 * i] - left) * k - 0.5f;
      Y[i] = (top - p[3 * i + 2]) * k - 0.5f;
      H[i] = p[3 * i + 1] - middle;
    }
    const float area = (X[1] - X[0]) * (Y[2] - Y[0]) - (Y[1] - Y[0]) * (X[2] - X[0]);
    // how much of it lies flat: 1 = a floor, 0 = a wall
    const float ux = X[1] - X[0], uy = Y[1] - Y[0], uh = (H[1] - H[0]) * k, vx = X[2] - X[0], vy = Y[2] - Y[0], vh = (H[2] - H[0]) * k;
    const float nx = uy * vh - uh * vy, ny = uh * vx - ux * vh, length = std::sqrt(nx * nx + ny * ny + area * area);
    if (!(length > 1e-6f)) continue;
    const bool flat = std::fabs(area) / length > 0.42f, water = grounds[t] == WATER;
    if (flat || water) {
      if (!(std::fabs(area) > 1e-5f)) continue;
      const int x0 = (int)(std::max)(0.0f, std::ceil((std::min)({ X[0], X[1], X[2] }))),
                x1 = (int)(std::min)(size - 1.0f, std::floor((std::max)({ X[0], X[1], X[2] })));
      const int y0 = (int)(std::max)(0.0f, std::ceil((std::min)({ Y[0], Y[1], Y[2] }))),
                y1 = (int)(std::min)(size - 1.0f, std::floor((std::max)({ Y[0], Y[1], Y[2] })));
      for (int py = y0; py <= y1; py++)
        for (int px = x0; px <= x1; px++) {
          const float u = ((px - X[0]) * vy - (py - Y[0]) * vx) / area, v = ((py - Y[0]) * ux - (px - X[0]) * uy) / area;
          if (u < -1e-3f || v < -1e-3f || u + v > 1.001f) continue;
          put(px, py, H[0] + u * (H[1] - H[0]) + v * (H[2] - H[0]), grounds[t], false);
        }
      continue;
    }
    // A wall: lines where it is cut
    const float low = (std::max)((std::min)({ H[0], H[1], H[2] }), -kReach), most = (std::min)((std::max)({ H[0], H[1], H[2] }), kReach);
    for (float h = std::ceil(low / kCut) * kCut; h <= most; h += kCut) {
      float ax[2], ay[2];
      int n = 0;
      for (int i = 0; i < 3 && n < 2; i++) {
        const int j = (i + 1) % 3;
        if ((H[i] <= h) == (H[j] <= h)) continue;
        const float f = (h - H[i]) / (H[j] - H[i]);
        ax[n] = X[i] + f * (X[j] - X[i]);
        ay[n++] = Y[i] + f * (Y[j] - Y[i]);
      }
      if (n < 2) continue;
      // only the part of the line that is on the picture
      float from = 0, to = 1;
      const float dx = ax[1] - ax[0], dy = ay[1] - ay[0];
      for (int side = 0; side < 2; side++) {
        const float s = side ? ay[0] : ax[0], d = side ? dy : dx;
        if (std::fabs(d) < 1e-6f) {
          if (s < -1 || s > size) to = -1;
          continue;
        }
        const float a = (-1 - s) / d, b = (size - s) / d;
        from = (std::max)(from, (std::min)(a, b));
        to = (std::min)(to, (std::max)(a, b));
      }
      if (from > to) continue;
      const int steps = 1 + (int)((std::max)(std::fabs(dx), std::fabs(dy)) * (to - from) * 2);
      int last = -1;
      for (int i = 0; i <= steps; i++) {
        const float f = from + (to - from) * i / steps;
        const int px = (int)std::floor(ax[0] + dx * f + 0.5f), py = (int)std::floor(ay[0] + dy * f + 0.5f);
        if (py * size + px == last) continue;
        last = py * size + px;
        put(px, py, h, grounds[t], true);
      }
    }
  }
  std::vector<float>().swap(points);
  std::vector<unsigned char>().swap(grounds);
  // Column by column
  std::vector<int> first((size_t)size * size + 1);
  for (const Sample& s : all) first[s.at + 1]++;
  for (size_t i = 1; i < first.size(); i++) first[i] += first[i - 1];
  struct Span {
    short h;
    unsigned char ground;
    bool wall;
  };
  std::vector<Span> spans(all.size());
  {
    std::vector<int> next(first.begin(), first.end() - 1);
    for (const Sample& s : all) spans[next[s.at]++] = { s.h, s.ground, s.wall };
  }
  std::vector<Sample>().swap(all);
  std::fill(state.begin(), state.end(), (unsigned char)NONE);
  // Whether somebody has room there
  const auto free = [&](int at, int h) {
    for (int i = first[at]; i < first[at + 1]; i++) {
      const Span& s = spans[i];
      if (s.wall ? s.h > h + kLow && s.h < h + kHigh : s.ground != WATER && s.h > h + kLow && s.h < h + kRoom) return false;
    }
    return true;
  };
  const auto take = [&](int at, const Span& s) {
    state[at] = FLOOR;
    high[at] = s.h;
    what[at] = s.ground;
    // under water: as long as nothing lies between
    int roof = 32767, water = -32768;
    for (int i = first[at]; i < first[at + 1]; i++)
      if (!spans[i].wall && spans[i].ground != WATER && spans[i].h > s.h + kLow) roof = (std::min)(roof, (int)spans[i].h);
    for (int i = first[at]; i < first[at + 1]; i++)
      if (!spans[i].wall && spans[i].ground == WATER && spans[i].h < roof) water = (std::max)(water, (int)spans[i].h);
    if (water > s.h + 20) what[at] = WATER;
  };
  // The floor nearest to a height, not further away than `most`
  const auto find = [&](int at, int h, int most) {
    const Span* best = nullptr;
    for (int i = first[at]; i < first[at + 1]; i++) {
      const Span& s = spans[i];
      if (s.wall || s.ground == WATER || std::abs(s.h - h) > most || (best && std::abs(s.h - h) >= std::abs(best->h - h))) continue;
      if (free(at, s.h)) best = &s;
    }
    return best;
  };
  const int cx = (int)((x - left) * k), cy = (int)((top - z) * k), feet = (int)std::clamp(y - middle, -kReach, kReach);
  int start = -1;
  float nearest = 1e9f;
  for (int dy = -5; dy <= 5; dy++)
    for (int dx = -5; dx <= 5; dx++) {
      const int px = cx + dx, py = cy + dy;
      if (px < 0 || py < 0 || px >= size || py >= size) continue;
      const Span* s = find(py * size + px, feet, 200);
      if (!s) continue;
      // what is beside the hero counts only when there is nothing at the same height below them
      const float far_ = std::sqrt((float)(dx * dx + dy * dy)) * 6 + std::abs(s->h - feet);
      if (far_ < nearest) {
        nearest = far_;
        start = py * size + px;
      }
    }
  if (start < 0) return 0;
  std::vector<int> way{ start };
  take(start, *find(start, feet, 200));
  const auto around = [&](int at, auto each) {
    const int px = at % size, py = at / size;
    if (px > 0) each(at - 1);
    if (px + 1 < size) each(at + 1);
    if (py > 0) each(at - size);
    if (py + 1 < size) each(at + size);
  };
  // The nearest first: where floors lie above each other, the one of the hero is seen
  for (size_t i = 0; i < way.size(); i++) {
    const int from = way[i];
    around(from, [&](int at) {
      if (state[at]) return;
      if (const Span* s = find(at, high[from], kClimb)) {
        take(at, *s);
        way.push_back(at);
      }
    });
  }
  const float pixel = side / size / 100, meters = way.size() * pixel * pixel;
  // What stands in the way: its top when it is a table or a chest, otherwise a line. `high` stays that of the floor beside it
  std::vector<int> edge = way, next;
  const int deep = (int)(1.3f / pixel);
  for (int round = 0; round < deep && !edge.empty(); round++) {
    next.clear();
    for (const int from : edge)
      around(from, [&](int at) {
        if (state[at]) return;
        const Span* thing = nullptr;
        bool wall = false;
        for (int i = first[at]; i < first[at + 1]; i++) {
          const Span& s = spans[i];
          const int over = s.h - high[from];
          if (s.wall) wall = wall || (over > kLow - 20 && over < kHigh + 30);
          else if (s.ground != WATER && over > 0 && over < kHigh && (!thing || s.h > thing->h)) thing = &s;
        }
        if (wall && round < 2) state[at] = WALL;
        else if (thing && state[from] != WALL) state[at] = THING;
        else if (thing && round < deep / 2) state[at] = THING;
        else return;
        high[at] = high[from];
        what[at] = thing ? thing->ground : (unsigned char)STONE;
        next.push_back(at);
      });
    edge.swap(next);
  }
  return meters;
}

bool Inside::Floor(float x, float z, float& y) const {
  const int px = (int)std::floor((x - left) / side * size), py = (int)std::floor((top - z) / side * size);
  if (px < 0 || py < 0 || px >= size || py >= size || state[(size_t)py * size + px] != FLOOR) return false;
  y = middle + high[(size_t)py * size + px];
  return true;
}

std::vector<unsigned> Inside::Paint() const {
  std::vector<unsigned> out((size_t)size * size);
  for (int y = 0; y < size; y++)
    for (int x = 0; x < size; x++) {
      const size_t at = (size_t)y * size + x;
      const auto is = [&](int dx, int dy, State s) {
        const int a = x + dx, b = y + dy;
        return a >= 0 && b >= 0 && a < size && b < size && state[(size_t)b * size + a] == s;
      };
      float light = 0.75f;
      const float* t = tones[NOTHING];
      if (state[at] == FLOOR || state[at] == THING) {
        t = tones[what[at]];
        const auto h = [&](int dx, int dy) { return is(dx, dy, FLOOR) ? high[at + dy * size + dx] : high[at]; };
        const float pixel = side / size;
        const float dx = (h(1, 0) - h(-1, 0)) * 0.5f / pixel, dy = (h(0, 1) - h(0, -1)) * 0.5f / pixel;
        // stairs and slopes, and higher floors lighter than lower ones
        if (what[at] != WATER) light = std::clamp(1 + 0.3f * (dx + dy) / std::sqrt(1 + dx * dx + dy * dy), 0.7f, 1.2f);
        light *= 0.80f + 0.14f * std::clamp(high[at] / 600.0f, -1.0f, 1.0f);
        if (state[at] == THING) light *= 0.62f;
      } else if (state[at] == WALL) {
        t = tones[STONE];
        light = 0.42f;
      }
      // Around everything a line as if with ink
      else if (is(1, 0, FLOOR) || is(-1, 0, FLOOR) || is(0, 1, FLOOR) || is(0, -1, FLOOR)) {
        t = tones[STONE];
        light = 0.42f;
      }
      // the picture goes on with its edge where it ends
      if (!x || !y || x == size - 1 || y == size - 1) {
        t = tones[NOTHING];
        light = 1;
      }
      unsigned c = 0;
      for (int k = 0; k < 3; k++) c = c << 8 | (unsigned)std::clamp(t[k] * light, 0.0f, 255.0f);
      out[at] = c;
    }
  return out;
}

std::vector<unsigned char> Inside::Pack() const { return PackDxt(Paint(), size); }

}  // namespace Relief
