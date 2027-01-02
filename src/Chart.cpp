// The small map while playing: the picture of the ground for it, made once for each world, and where the hero stands on it.
// Below a roof or in a cave another one comes instead: the surroundings from close by, without what lies above them.
#include <Windows.h>
#include <Union/Hook.h>
#include <ZenGin/zGothicAPI.h>
#include "Questie.h"
#include "Relief.h"
#include <algorithm>
#include <atomic>
#include <cmath>
#include <memory>
#include <string>
#include <thread>

namespace ENGINE {

static zCTexture* g_ground = nullptr;
static std::unique_ptr<Relief::Map> g_map;
// Meters to the edge of the map in a room, among people and in the wild. Below a roof also the side of the picture
static constexpr float kRoom = 16, kTown = 30, kWild = 60, kSide = 7200;
static constexpr int kPixels = 512;
// The picture that is shown, and the one that is being made: tile by tile in the pictures of the game, then in a thread of its own
struct Making {
  Relief::Inside in;
  zVEC3 middle, feet;
  int tile = 0;
  float meters = 0;
  double ms = 0;
  std::vector<unsigned char> packed;
  std::atomic<bool> done = false;
  Making(const zVEC3& at, const zVEC3& feet) : in(at[0], at[1], at[2], kSide, kPixels), middle(at), feet(feet) {}
};
static zCTexture* g_rooms = nullptr;
static std::shared_ptr<Making> g_shown, g_making;
static bool g_below = false, g_inside = false;

static Relief::Ground GroundOf(const zCPolygon* p) {
  if (!p->material) return Relief::EARTH;
  switch (p->material->matGroup) {
    case zMAT_GROUP_METAL: return Relief::METAL;
    case zMAT_GROUP_STONE: return Relief::STONE;
    case zMAT_GROUP_WOOD: return Relief::WOOD;
    case zMAT_GROUP_WATER: return Relief::WATER;
#if !defined(__G1)
    case zMAT_GROUP_SNOW: return Relief::SNOW;
#endif
    default: return Relief::EARTH;
  }
}

template <class F> static void EachGround(zCBspTree* tree, F each) {
  for (int i = 0; i < tree->numPolys; i++) {
    const zCPolygon* p = tree->treePolyList[i];
    // only what looks up, and neither the doors between rooms nor walls that nobody sees
    if (!p || !p->vertex || p->polyNumVert < 3 || p->flags.portalPoly || p->flags.ghostOccluder || p->polyPlane.normal[1] < 0.05f) continue;
    each(p);
  }
}

// A new world: about as long as a few pictures, right after a load
static void DrawGround(zCBspTree* tree) {
  LARGE_INTEGER a, b, f;
  QueryPerformanceCounter(&a);
  float x0 = 1e9f, z0 = 1e9f, x1 = -1e9f, z1 = -1e9f;
  EachGround(tree, [&](const zCPolygon* p) {
    for (int k = 0; k < p->polyNumVert; k++) {
      const zVEC3& v = p->vertex[k]->position;
      x0 = (std::min)(x0, v[0]);
      x1 = (std::max)(x1, v[0]);
      z0 = (std::min)(z0, v[2]);
      z1 = (std::max)(z1, v[2]);
    }
  });
  if (x0 >= x1 || z0 >= z1) return;
  const int size = (std::max)(x1 - x0, z1 - z0) > 40000 ? 2048 : 1024;
  auto map = std::make_unique<Relief::Map>(x0, z0, x1, z1, size);
  EachGround(tree, [&](const zCPolygon* p) {
    float c[3 * 255];
    for (int k = 0; k < p->polyNumVert; k++)
      for (int i = 0; i < 3; i++) c[3 * k + i] = p->vertex[k]->position[i];
    map->Add(c, p->polyNumVert, GroundOf(p));
  });
  zCTexture* texture = MakeTexture(size, zRND_TEX_FORMAT_DXT1, [&](unsigned char* to) {
    const auto all = map->Pack();
    memcpy(to, all.data(), all.size());
  });
  if (!texture) return;
  texture->hasAlpha = FALSE;
  g_ground = texture;
  // only the numbers are needed from now on
  g_map = std::make_unique<Relief::Map>(x0, z0, x1, z1, 1);
  QueryPerformanceCounter(&b);
  QueryPerformanceFrequency(&f);
  Log("small map: %d x %d for %.0f x %.0f m, %d polygons, %.0f ms", size, size, (x1 - x0) / 100, (z1 - z0) / 100, tree->numPolys,
      (b.QuadPart - a.QuadPart) * 1000.0 / f.QuadPart);
}

static double Now() {
  static const double k = [] {
    LARGE_INTEGER f;
    QueryPerformanceFrequency(&f);
    return 1.0 / f.QuadPart;
  }();
  LARGE_INTEGER n;
  QueryPerformanceCounter(&n);
  return n.QuadPart * k;
}

static void ForgetRooms() {
  g_making.reset();
  g_shown.reset();
  if (g_rooms) {
    g_rooms->Release();
    g_rooms = nullptr;
  }
  g_below = false;
}

// How many of nine rays towards the sky end at something
static int Covered(const zVEC3& head) {
  int n = 0;
  for (int i = 0; i < 9; i++) {
    const float a = i * 0.7854f, wide = i ? 2200.0f : 0.0f;
    if (ogame->GetGameWorld()->TraceRayFirstHit(head, zVEC3(cosf(a) * wide, 5000, sinf(a) * wide), (zCVob*)nullptr,
                                                zTRACERAY_VOB_IGNORE_NO_CD_DYN | zTRACERAY_VOB_IGNORE_CHARACTER | zTRACERAY_POLY_IGNORE_TRANSP))
      n++;
  }
  return n;
}

// One of the tiles around the hero: the ground of the world, and the things that nobody can walk through
constexpr int kTiles = 5;
static void Collect(Making& m, zCBspTree* tree) {
  const float side = kSide / kTiles;
  zTBBox3D box;
  box.mins = zVEC3(m.middle[0] - kSide / 2 + (m.tile % kTiles) * side, m.middle[1] - 1200, m.middle[2] - kSide / 2 + (m.tile / kTiles) * side);
  box.maxs = zVEC3(box.mins[0] + side, m.middle[1] + 1200, box.mins[2] + side);
  m.tile++;
  if (m.in.Count() > 400000) return;
  zCPolygon** list = nullptr;
  int count = 0;
  tree->bspRoot->CollectPolysInBBox3D(box, list, count);
  for (int i = 0; i < count; i++) {
    const zCPolygon* p = list[i];
    if (!p || !p->vertex || p->polyNumVert < 3 || p->flags.portalPoly || p->flags.ghostOccluder) continue;
    const Relief::Ground g = GroundOf(p);
    // leaves, grass and light: nothing that somebody walks on or into
    if (g != Relief::WATER && p->material && p->material->noCollDet) continue;
    float c[3 * 255];
    for (int k = 0; k < p->polyNumVert; k++)
      for (int j = 0; j < 3; j++) c[3 * k + j] = p->vertex[k]->position[j];
    m.in.Add(c, p->polyNumVert, g);
  }
  zCArray<zCVob*> vobs;
  tree->bspRoot->CollectVobsInBBox3D(vobs, box);
  for (int i = 0; i < vobs.GetNum(); i++) {
    zCVob* v = vobs[i];
    if (!v || !v->visual || !v->showVisual || !(v->collDetectionStatic || v->collDetectionDynamic)) continue;
    // each only once, in the tile where its middle is; what is larger than a tile may come from several
    const zVEC3 at((v->bbox3D.mins[0] + v->bbox3D.maxs[0]) / 2, 0, (v->bbox3D.mins[2] + v->bbox3D.maxs[2]) / 2);
    const bool here = at[0] >= box.mins[0] && at[0] < box.maxs[0] && at[2] >= box.mins[2] && at[2] < box.maxs[2];
    if (!here && v->bbox3D.maxs[0] - v->bbox3D.mins[0] < side && v->bbox3D.maxs[2] - v->bbox3D.mins[2] < side) continue;
    auto* mesh = zDYNAMIC_CAST<zCProgMeshProto>(v->visual);
    if (!mesh || !mesh->posList.array) continue;
    for (int s = 0; s < mesh->numSubMeshes; s++) {
      const auto& sub = mesh->subMeshList[s];
      if (sub.material && sub.material->noCollDet) continue;
      Relief::Ground g = Relief::WOOD;
      if (sub.material)
        g = sub.material->matGroup == zMAT_GROUP_STONE   ? Relief::STONE
            : sub.material->matGroup == zMAT_GROUP_METAL ? Relief::METAL
            : sub.material->matGroup == zMAT_GROUP_EARTH ? Relief::EARTH
                                                         : Relief::WOOD;
      for (int t = 0; t < sub.triList.numInArray; t++) {
        float c[9];
        for (int k = 0; k < 3; k++) {
          const zVEC3 q = v->trafoObjToWorld * mesh->posList.array[sub.wedgeList.array[sub.triList.array[t].wedge[k]].position];
          for (int j = 0; j < 3; j++) c[3 * k + j] = q[j];
        }
        m.in.Add(c, 3, g);
      }
    }
  }
}

// Whether the hero is among people, in a camp or a town: there everything is closer together
static bool Town() {
  static int frame = 0;
  static bool town = false;
  if (frame++ % 60) return town;
  int n = 0;
  const zVEC3 at = oCNpc::player->GetPositionWorld();
  for (auto* l = ogame->GetGameWorld()->voblist_npcs; l; l = l->GetNextInList()) {
    oCNpc* p = l->GetData();
    // the guilds of men come before 16 in both games
    if (!p || p == oCNpc::player || p->GetTrueGuild() <= 0 || p->GetTrueGuild() >= 16 || p->GetAttribute(NPC_ATR_HITPOINTS) <= 0) continue;
    const zVEC3 q = p->GetPositionWorld();
    if (hypotf(q[0] - at[0], q[2] - at[2]) < 4000) n++;
  }
  return town = town ? n >= 3 : n >= 6;
}

// What lies around the hero below a roof. Makes a new picture when they come near its edge or to another floor
static void TellRooms(zCBspTree* tree) {
  static int frame = 0;
  static double changed = 0, lost = 0, begun = 0;
  static double longest = 0;
  static bool failed = false;
  static zVEC3 begunAt(0, 0, 0);
  oCNpc* hero = oCNpc::player;
  const double now = Now();
  const zVEC3 at = hero->GetPositionWorld(), feet(at[0], hero->bbox3D.mins[1], at[2]);
  if (++frame % 10 == 0) {
    const int n = Covered(zVEC3(at[0], hero->bbox3D.maxs[1] + 10, at[2]));
    // not for every gate and every tree
    const bool other = g_below ? n < 6 : n >= 8;
    if (!other) changed = now;
    else if (now - changed > 0.4) {
      g_below = !g_below;
      changed = now;
      Log("small map: %s, %d of 9", g_below ? "below a roof" : "under the sky", n);
    }
  }
  if (g_making && !g_making->done) {
    if (g_making->tile < kTiles * kTiles) {
      const double a = Now();
      Collect(*g_making, tree);
      longest = (std::max)(longest, Now() - a);
      if (g_making->tile == kTiles * kTiles) {
        std::thread([m = g_making] {
          const double a = Now();
          try {
            m->meters = m->in.Fill(m->feet[0], m->feet[1], m->feet[2]);
            if (m->meters > 0) m->packed = m->in.Pack();
          } catch (const std::bad_alloc&) { m->meters = 0; }
          m->ms = (Now() - a) * 1000;
          m->done = true;
        }).detach();
      }
    }
    return;
  }
  if (g_making) {
    const auto m = std::move(g_making);
    g_making.reset();
    zCTexture* t = nullptr;
    const double a = Now();
    // so little is no room: rather the old picture
    failed = m->meters <= 3;
    if (!failed) t = MakeTexture(kPixels, zRND_TEX_FORMAT_DXT1, [&](unsigned char* to) { memcpy(to, m->packed.data(), m->packed.size()); });
    static int told = 0;
    if (told++ < 200)
      Log("small map below a roof: %u polygons, %.0f square meters, at most %.2f ms in a picture, %.0f ms beside the game, %.2f ms for the texture",
          (unsigned)m->in.Count(), m->meters, longest * 1000, m->ms, (Now() - a) * 1000);
    longest = 0;
    std::vector<unsigned char>().swap(m->packed);
    if (t) {
      t->hasAlpha = FALSE;
      if (g_rooms) g_rooms->Release();
      g_rooms = t;
      g_shown = m;
    }
  }
  if (!g_below || now - begun < 0.7) return;
  // Nothing to walk on here: not again and again at the same place
  if (failed && fabsf(at[0] - begunAt[0]) + fabsf(at[1] - begunAt[1]) + fabsf(at[2] - begunAt[2]) < 300) return;
  bool fits = false;
  if (g_shown) {
    float y = 0;
    const bool near_ = fabsf(at[0] - g_shown->middle[0]) < 900 && fabsf(at[2] - g_shown->middle[2]) < 900;
    // on a table or in the air there is no floor below: only for a while
    const bool floor = g_shown->in.Floor(at[0], at[2], y) && fabsf(y - feet[1]) < 130;
    if (floor) lost = now;
    fits = near_ && now - lost < 0.6;
    if (near_ && !floor && now - lost >= 0.6 && now - begun < 4 && fabsf(g_shown->feet[1] - feet[1]) < 130) fits = true;
  }
  if (fits) return;
  begun = lost = now;
  begunAt = at;
  g_making = std::make_shared<Making>(zVEC3(at[0], feet[1], at[2]), feet);
}

void TellChart(QuestieCore* core) {
  static std::string last;
  static int failed = 0;
  zCWorld* world = ogame ? ogame->GetGameWorld() : nullptr;
  if (!(questie_wants(core) & 4) || !world || !oCNpc::player) return;
  zCBspTree* tree = world->GetBspTree();
  if (tree && tree->treePolyList && tree->numPolys > 0) {
    const std::string now = std::string(ogame->GetGameWorld()->GetWorldFilename().ToChar()) + "/" + std::to_string(tree->numPolys);
    // A load of the same world keeps its map
    if (now != last || (!g_ground && failed < 100)) {
      if (now != last) failed = 0;
      last = now;
      if (g_ground) {
        g_ground->Release();
        g_ground = nullptr;
      }
      g_map.reset();
      ForgetRooms();
      DrawGround(tree);
      if (!g_ground) failed++;
    }
  }
  const zVEC3 at = oCNpc::player->GetPositionWorld(), look = oCNpc::player->GetAtVectorWorld();
  const float facing = atan2f(look[0], look[2]);
  if (tree && tree->bspRoot) TellRooms(tree);
  // Not beyond its picture, for example after a jump to somewhere else
  const bool rooms = g_below && g_rooms && g_shown && fabsf(at[0] - g_shown->middle[0]) < kSide / 2 && fabsf(at[2] - g_shown->middle[2]) < kSide / 2 &&
                     fabsf(at[1] - g_shown->middle[1]) < 1500;
  const float view = rooms ? kRoom : Town() ? kTown : kWild;
  g_inside = rooms;
  if (rooms) {
    questie_chart(core, 1, g_shown->in.U(at[0]), g_shown->in.V(at[2]), 100 / g_shown->in.Span(), facing, view, 27);
    return;
  }
  if (g_ground && g_map) questie_chart(core, 1, g_map->U(at[0]), g_map->V(at[2]), 100 / g_map->Span(), facing, view, 150);
  else questie_chart(core, 0, 0, 0, 0, facing, view, 150);
}

void DrawChart(QuestieCore* core) {
  unsigned count = 0;
  const QuestieVertex* v = questie_chart_picture(core, &count);
  zCTexture* t = g_inside ? g_rooms : g_ground;
  if (t && v && count) DrawTriangles(t, v, count);
}

}  // namespace ENGINE
