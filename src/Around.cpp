// What the hero has around them, for the compass and the marks above people.
//
// A "!" must not give a quest away. So it is only there for somebody whom the player can see at this moment, close enough to talk to
// them, and it says neither what the quest is called nor what it is about. The compass keeps those who were seen once.
// A "?", silver or gold, belongs to a quest that is in the journal already: the compass shows it for everybody near, seen or not, and the small map for the whole world.

#include <Windows.h>
#include <Union/Hook.h>
#include <ZenGin/zGothicAPI.h>
#include "Questie.h"
#include <algorithm>
#include <cmath>
#include <string>
#include <unordered_map>
#include <unordered_set>
#include <vector>

namespace ENGINE {

// in the units of the game, 100 = 1 meter
static constexpr float kSee = 3000, kNear = 6000;

struct Person {
  int kind;
  bool seen;
};
static std::unordered_map<oCNpc*, Person> g_people;
// those with a "!" who were seen, by the number of their instance
static std::unordered_set<int> g_met;

void Around_Reset() {
  g_people.clear();
  g_met.clear();
}

static zVEC3 Above(oCNpc* p) {
  const zVEC3 at = p->GetPositionWorld();
  return zVEC3(at[0], p->bbox3D.maxs[1] + 25.0f, at[2]);
}

static float Far(const zVEC3& a, const zVEC3& b) {
  return sqrtf((a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1]) + (a[2] - b[2]) * (a[2] - b[2]));
}

// Where a point is on the screen. False = behind the camera
static bool Project(const zVEC3& at, float& x, float& y, float& deep) {
  zCCamera* c = ogame->GetCamera();
  if (!c) return false;
  zVEC3 v = c->camMatrix * at;
  deep = v[2];
  if (deep < 30) return false;
  c->Project(&v, x, y);
  return true;
}

bool ScreenOf(oCNpc* p, float& x, float& y) {
  float deep = 0;
  return Project(Above(p), x, y, deep);
}

// Before the world is drawn, some times in a second: rays through the world do not belong into the middle of a picture
void LookAround(QuestieCore* core) {
  static int frame = 0;
  if (++frame % 10 || !ogame || !ogame->GetGameWorld() || !ogame->GetCameraVob() || !oCNpc::player) return;
  g_people.clear();
  const zVEC3 hero = oCNpc::player->GetPositionWorld(), eye = ogame->GetCameraVob()->GetPositionWorld();
  for (auto* n = ogame->GetGameWorld()->voblist_npcs; n; n = n->GetNextInList()) {
    oCNpc* p = n->GetData();
    if (!p || p == oCNpc::player) continue;
    int kind = MarkOf(p);
    if (kind == MARK_NONE || p->GetAttribute(NPC_ATR_HITPOINTS) <= 0) continue;
    const float far_ = Far(hero, p->GetPositionWorld());
    // the small map also points to those who are far away
    if (far_ > kNear && !(questie_wants(core) & 4)) continue;
    float x = 0, y = 0, deep = 0;
    bool seen = false;
    if (far_ < kSee && Project(Above(p), x, y, deep) && x >= 0 && y >= 0 && x < zrenderer->vid_xdim && y < zrenderer->vid_ydim) {
      const zVEC3 head = Above(p);
      const zVEC3 way(head[0] - eye[0], head[1] - eye[1], head[2] - eye[2]);
      // only walls and ground are in the way, neither people nor things
      seen = !ogame->GetGameWorld()->TraceRayFirstHit(eye, way, (zCVob*)nullptr, zTRACERAY_VOB_IGNORE | zTRACERAY_POLY_IGNORE_TRANSP);
    }
    if (kind & MARK_BEGIN) {
      if (seen) g_met.insert(p->GetInstance());
      else if (!g_met.count(p->GetInstance())) kind &= ~MARK_BEGIN;
      if (kind == MARK_NONE) continue;
    }
    g_people[p] = { kind, seen };
  }
}

void LogAround() {
  if (!ogame || !ogame->GetGameWorld() || !oCNpc::player) return;
  const zVEC3 hero = oCNpc::player->GetPositionWorld();
  Log("TEST bars %d, wants %d, %u with a mark in the list", ogame->GetShowPlayerStatus(), questie_wants(Core()), (unsigned)g_people.size());
  for (auto* n = ogame->GetGameWorld()->voblist_npcs; n; n = n->GetNextInList()) {
    oCNpc* p = n->GetData();
    if (!p || p == oCNpc::player || Far(hero, p->GetPositionWorld()) > kNear) continue;
    const int kind = MarkOf(p);
    const auto f = g_people.find(p);
    if (!kind && Far(hero, p->GetPositionWorld()) > 1500) continue;
    float x = 0, y = 0, deep = 0;
    const bool there = Project(Above(p), x, y, deep);
    Log("TEST person %s, %.0f m, mark %d, listed %d, seen %d, on the screen %d at %.0f %.0f", p->GetName(0).ToChar(), Far(hero, p->GetPositionWorld()) / 100,
        kind, f != g_people.end(), f != g_people.end() && f->second.seen, there, x, y);
  }
}

// Whom the hero looks at has a name there, and with some plugins (zUtilities: ShowEnemyBarAboveHim) also the bar of life with its number.
// Gives where all of that begins
static float AboveWords(oCNpc* p, float x, float height) {
  const float line = screen ? screen->FontY() * height / 8192 : height * 0.022f;
  zVEC3 at = p->GetPositionWorld();
  // the engine writes the name about there
  at[1] += 105;
  float nameX = 0, name = 0, deep = 0;
  if (!Project(at, nameX, name, deep)) return height;
  float top = name - line * 0.8f;
  const oCViewStatusBar* bar = ogame->focusBar;
  if (bar && bar->ondesk) {
    const float left = bar->vposx * (float)zrenderer->vid_xdim / 8192, right = left + bar->vsizex * (float)zrenderer->vid_xdim / 8192,
                high = bar->vposy * height / 8192;
    // not the one at the top of the screen, which belongs to nobody's head
    if (x > left && x < right && high < name + line * 2 && high > name - line * 7) top = (std::min)(top, high - line * 1.9f);
  }
  return top;
}

void TellAround(QuestieCore* core, bool show) {
  const int wants = questie_wants(core);
  // The bars of the game say nothing here: other plugins switch them off and draw their own
  const char* why = !show                              ? "a talk, a pause or the window"
                    : !wants                           ? "the settings"
                    : !ogame || !ogame->GetGameWorld() ? "no world"
                    : !ogame->GetCameraVob()           ? "no camera"
                    : !oCNpc::player                   ? "no hero"
                                                       : nullptr;
  // Once for each reason, so that the log can say why there is none
  static std::unordered_set<std::string> said;
  if (why) {
    if (said.insert(why).second) Log("compass: hidden by %s", why);
    questie_around(core, 0, 0, 0, nullptr, 0);
    return;
  }
  static std::vector<QuestieMark> marks;
  marks.clear();
  const oCNpc* focus = oCNpc::player->GetFocusNpc();
  const float height = (float)zrenderer->vid_ydim;
  const zVEC3 hero = oCNpc::player->GetPositionWorld(), look = ogame->GetCameraVob()->GetAtVectorWorld();
  // Only those who are still in the world: the others may not exist any more
  if (!g_people.empty())
    for (auto* n = ogame->GetGameWorld()->voblist_npcs; n; n = n->GetNextInList()) {
      oCNpc* p = n->GetData();
      const auto found = g_people.find(p);
      if (found == g_people.end()) continue;
      const zVEC3 at = p->GetPositionWorld();
      QuestieMark m{
        found->second.kind, atan2f(at[0] - hero[0], at[2] - hero[2]), Far(hero, at) / 100, 0, 0, 0, hypotf(at[0] - hero[0], at[2] - hero[2]) / 100
      };
      float deep = 0;
      if (found->second.seen && Project(Above(p), m.x, m.y, deep)) {
        // as large as a head, but never too small to read. Higher than the name that the game writes there
        m.size = std::clamp(height * 32 / deep, height * 0.022f, height * 0.06f);
        m.y -= height * 0.03f;
        if (p == focus) m.y = (std::min)(m.y, AboveWords(p, m.x, height));
      }
      marks.push_back(m);
    }
  // Below the bar of life of whom the hero looks at: it lies in the middle at the top
  float top = height * 0.03f;
  if (oCViewStatusBar* bar = ogame->focusBar) {
    const float low = (bar->vposy + bar->vsizey) * height / 8192;
    if (low > 0 && low < height * 0.2f) top = (std::max)(top, low + height * 0.008f);
  }
  if (said.insert("").second) Log("compass: at %.0f of %.0f pixels, settings %d, bars of the game %d", top, height, wants, ogame->GetShowPlayerStatus());
  questie_around(core, 1, atan2f(look[0], look[2]), top, marks.data(), (unsigned)marks.size());
}

}  // namespace ENGINE
