// Which quests can begin at this moment, and who has one or waits for the end of one. How dialogs are read is in Script.cpp; in here is
// only what it has to know about the game: people, items, variables and the dialogs that were held.

#include <Windows.h>
#include <Union/Hook.h>
#include <ZenGin/zGothicAPI.h>
#include "Questie.h"
#include "Script.h"
#include <memory>
#include <string>

namespace ENGINE {

namespace {

struct Scripts : Script::Game {
  zCPar_Symbol* const* table = nullptr;
  int count = 0;
  // from an object of the engine to what the scripts see of it
  int toScript = 0;
  // the dialogs by their instance: the engine looks through its whole list for each question
  std::unordered_map<int, oCInfo*> infos;

  zCPar_Symbol* At(int i) const { return i >= 0 && i < count ? table[i] : nullptr; }
  int Find(const char* name) override { return parser->GetIndex(zSTRING(name)); }
  bool Number(int symbol, int index, int& to) override {
    zCPar_Symbol* s = At(symbol);
    if (!s || (s->ele > 1 && !s->intdata)) return false;
    to = s->ele <= 1 ? s->single_intdata : s->intdata[index];
    return true;
  }
  const char* Text(int symbol, int index) override {
    zCPar_Symbol* s = At(symbol);
    return s && s->type == zPAR_TYPE_STRING && s->stringdata && index >= 0 && index < (int)s->ele ? s->stringdata[index].ToChar() : nullptr;
  }
  void* Hero() override { return oCNpc::player; }
  // their address is in the symbol, when they are in this world
  void* Person(int symbol) override {
    zCPar_Symbol* s = At(symbol);
    char* at = s ? (char*)s->GetInstanceAdr() : nullptr;
    if (!at) return nullptr;
    zCVob* vob = (zCVob*)(at - toScript);
    for (auto* n = ogame->GetGameWorld()->voblist_npcs; n; n = n->GetNextInList())
      if ((zCVob*)n->GetData() == vob) return n->GetData();
    return nullptr;
  }
  bool Member(void* person, int symbol, int index, int& to) override {
    to = ((int*)((char*)person + toScript + table[symbol]->offset))[index];
    return true;
  }
  bool Ask(Script::Question what, void* person, int n, int& to) override {
    oCNpc* p = (oCNpc*)person;
    switch (what) {
      case Script::ASK_TOLD: {
        const auto f = infos.find(n);
        to = f != infos.end() && f->second->told != 0;
        return true;
      }
      case Script::ASK_ITEMS: {
        oCItem* item = p->IsInInv(n, 1);
        to = item ? item->amount : 0;
        return true;
      }
      case Script::ASK_GUILD: to = p->GetTrueGuild(); return true;
      case Script::ASK_DEAD: to = p->GetAttribute(NPC_ATR_HITPOINTS) <= 0; return true;
      case Script::ASK_TALENT: to = p->GetTalentSkill(n); return true;
      case Script::ASK_DAY:
        if (!ogame->GetWorldTimer()) return false;
        to = ogame->GetWorldTimer()->GetDay();
        return true;
    }
    return false;
  }
};
Scripts g_scripts;
std::unique_ptr<Script::Reader> g_reader;

// a dialog that begins something. quest -1 = only a job
struct Begins {
  int quest, dialog;
};
std::vector<Begins> g_begins;
bool g_known = false;
// the place in this list, for a look that is spread over many pictures, and pictures to wait before the next one
size_t g_nextBegin = 0;
int g_pauseBegin = 0;
// the variables of the jobs, in the order of the core, -1 = these scripts do not have it
std::vector<int> g_jobs;
// people with a mark. Only compared with those who are in the world: they may be gone in the meantime
std::unordered_set<oCNpc*> g_beginners, g_enders, g_givers;

// Once for each game: names become numbers
bool Prepare(QuestieCore* core) {
  static bool done = false;
  if (done) return g_reader != nullptr;
  done = true;
  auto& t = parser->symtab.table;
  g_scripts.count = t.GetNum();
  g_scripts.table = &t[0];
  const auto* code = (const unsigned char*)parser->stack.stack;
  const int size = parser->stack.stacksize;
  if (!code || size <= 0 || g_scripts.Find("HERO") < 0) {
    Log("!!! the scripts could not be read, no hints");
    return false;
  }
  std::vector<Script::Symbol> all(g_scripts.count);
  for (int i = 0; i < g_scripts.count; i++) {
    const zCPar_Symbol* s = g_scripts.table[i];
    if (!s) continue;
    Script::Symbol& x = all[i];
    x.member = (s->flags & zPAR_FLAG_CLASSVAR) != 0;
    x.external = (s->flags & zPAR_FLAG_EXTERNAL) != 0;
    x.returns = (s->flags & zPAR_FLAG_RETURN) != 0;
    x.count = (int)s->ele;
    switch (s->type) {
      case zPAR_TYPE_INT: x.kind = Script::Symbol::NUMBER; break;
      case zPAR_TYPE_STRING: x.kind = Script::Symbol::TEXT; break;
      case zPAR_TYPE_INSTANCE: x.kind = Script::Symbol::PERSON; break;
      case zPAR_TYPE_FUNC:
        x.kind = Script::Symbol::FUNCTION;
        if (s->flags & zPAR_FLAG_CONST && !x.external && !x.member) x.address = s->single_intdata;
        break;
    }
  }
  g_reader = std::make_unique<Script::Reader>(g_scripts, std::move(all), code, size);
  for (unsigned n = 0; const char* name = questie_job(core, n, 0); n++) {
    const int variable = g_scripts.Find(name);
    g_jobs.push_back(variable);
    std::vector<int> dialogs;
    for (unsigned k = 1; const char* dialog = questie_job(core, n, k); k++)
      if (const int i = g_scripts.Find(dialog); i >= 0) dialogs.push_back(i);
    if (variable >= 0) g_reader->Job(variable, dialogs);
  }
  return true;
}

// The dialogs of the game, once for each load
void FindDialogs(QuestieCore* core) {
  g_known = true;
  std::vector<Script::Dialog> all;
  std::unordered_map<int, int> place;
  g_scripts.infos.clear();
  for (auto* n = ogame->GetInfoManager()->infoList.GetNextInList(); n; n = n->GetNextInList()) {
    oCInfo* i = n->GetData();
    if (!i || i->instance < 0 || i->instance >= g_scripts.count) continue;
    place[i->instance] = (int)all.size();
    g_scripts.infos[i->instance] = i;
    all.push_back({ i->instance, i->pd.npc, i->pd.conditions, i->pd.information, i->pd.permanent != 0 });
  }
  g_reader->Dialogs(std::move(all));
  g_begins.clear();
  std::unordered_set<int> have;
  auto add = [&](int quest, const char* name) {
    const auto found = place.find(g_scripts.Find(name));
    if (found == place.end() || (quest < 0 && have.count(found->second))) return;
    have.insert(found->second);
    g_begins.push_back({ quest, found->second });
  };
  int quest = 0;
  for (unsigned n = 0; const char* name = questie_dialog(core, n, &quest); n++) add(quest, name);
  // a job whose dialog begins no quest
  for (unsigned n = 0; questie_job(core, n, 0); n++)
    for (unsigned k = 1; const char* name = questie_job(core, n, k); k++) add(-1, name);
}

// Where the scripts see the hero, and where the engine has them
bool FindHero() {
  zCPar_Symbol* s = g_scripts.At(g_scripts.Find("HERO"));
  char* seen = s ? (char*)s->GetInstanceAdr() : nullptr;
  if (seen) g_scripts.toScript = (int)(seen - (char*)oCNpc::player);
  return seen != nullptr;
}

bool Playing() { return ogame && ogame->GetInfoManager() && oCNpc::player && ogame->GetGameWorld(); }

// Who is alive in this world, by the number of their instance
void FindPeople(std::unordered_map<int, oCNpc*>& people) {
  people.clear();
  for (auto* n = ogame->GetGameWorld()->voblist_npcs; n; n = n->GetNextInList()) {
    oCNpc* p = n->GetData();
    if (p && p != oCNpc::player && p->GetAttribute(NPC_ATR_HITPOINTS) > 0) people.emplace(p->GetInstance(), p);
  }
}

// Dialogs that can end a quest or a job at all. Once for each load: later only these few are followed
std::vector<int> g_closers;
bool g_closersKnown = false;
// the place in this list, and what has been found on this way through it
size_t g_next = 0;
std::unordered_set<oCNpc*> g_found;

}  // namespace

// After every load: the dialogs are the same, but the engine may have made them again
void Ready_Reset() {
  g_known = false;
  g_scripts.infos.clear();
  g_nextBegin = 0;
  g_pauseBegin = 0;
  g_begins.clear();
  g_beginners.clear();
  g_givers.clear();
  g_closers.clear();
  g_closersKnown = false;
  g_next = 0;
  g_found.clear();
  g_enders.clear();
}

int MarkOf(oCNpc* npc) { return (g_beginners.count(npc) ? MARK_BEGIN : 0) | (g_enders.count(npc) ? MARK_END : 0) | (g_givers.count(npc) ? MARK_GOING : 0); }

void TellJobs(QuestieCore* core) {
  if (!Playing() || !Prepare(core)) return;
  std::vector<int> states;
  for (int j : g_jobs) {
    int n = 0;
    if (j >= 0) g_scripts.Number(j, 0, n);
    states.push_back(n);
  }
  questie_jobs(core, states.data(), (unsigned)states.size());
}

// At once for the window. While playing some dialogs with every picture, and what is known only changes after the last one
void TellReady(QuestieCore* core, bool whole) {
  if (whole) g_nextBegin = 0;
  else if (g_pauseBegin > 0) {
    g_pauseBegin--;
    return;
  }
  if ((!questie_hints(core) && !questie_wants(core)) || !Playing() || !Prepare(core) || !FindHero()) return;
  LARGE_INTEGER a, b, f;
  QueryPerformanceCounter(&a);
  if (!g_known) FindDialogs(core);
  static std::unordered_map<int, oCNpc*> people;
  FindPeople(people);
  static std::vector<int> ready;
  static std::unordered_set<oCNpc*> beginners, givers;
  static int unknown = 0, pictures = 0;
  static double all = 0, most = 0;
  if (g_nextBegin == 0) {
    ready.clear();
    beginners.clear();
    givers.clear();
    unknown = 0;
    pictures = 0;
    all = most = 0;
  }
  const long long end = g_reader->done + 3000;
  while (g_nextBegin < g_begins.size() && (whole || g_reader->done < end)) {
    const Begins& g = g_begins[g_nextBegin++];
    g_reader->done += 5;
    const auto npc = people.find(g_reader->Dialogs()[g.dialog].npc);
    if (npc == people.end()) continue;
    const bool quest = g.quest >= 0;
    const Script::Begin x = g_reader->LookAt(g.dialog, npc->second, !quest || questie_known(core, g.quest), quest && questie_going(core, g.quest));
    if (x.gave) givers.insert(npc->second);
    if (x.unknown) unknown++;
    if (x.begins) beginners.insert(npc->second);
    if (x.ready && quest && (ready.empty() || ready.back() != g.quest)) ready.push_back(g.quest);
  }
  QueryPerformanceCounter(&b);
  QueryPerformanceFrequency(&f);
  const double ms = (b.QuadPart - a.QuadPart) * 1000.0 / f.QuadPart;
  pictures++;
  all += ms;
  most = ms > most ? ms : most;
  if (g_nextBegin < g_begins.size()) return;
  g_nextBegin = 0;
  g_pauseBegin = 60;
  g_beginners = beginners;
  g_givers = givers;
  questie_ready(core, ready.data(), (unsigned)ready.size());
  if (g_testing) {
    std::string now;
    for (int q : ready) now += " " + std::to_string(q);
    static std::string last;
    if (now != last) Log("TEST ready:%s", now.c_str());
    last = now;
    static int looks = 0;
    if (looks++ % 20 == 0) Log("TEST look %d: %.2f ms in %d pictures, at most %.2f ms in one", looks, all, pictures, most);
  }
  static bool told = false;
  if (!told)
    Log("%u dialogs begin quests or jobs, %u quests can begin now, %d answers unknown, %u people, %u of them with a \"!\", %.2f ms", (unsigned)g_begins.size(),
        (unsigned)ready.size(), unknown, (unsigned)people.size(), (unsigned)g_beginners.size(), all);
  told = true;
}

// Some dialogs with every picture, so that no picture waits. After the last one the result is used, and it begins again
void LookForEnds(QuestieCore* core) {
  if (!Playing() || !Prepare(core)) return;
  static std::unordered_map<int, oCNpc*> people;
  static Script::Going going;
  static int pause = 0;
  // the dialogs come with the first look at who has a quest
  if (!g_known) return;
  if (!g_closersKnown) {
    g_closersKnown = true;
    g_closers = g_reader->Closers({ g_jobs.begin(), g_jobs.end() });
    Log("%u dialogs can end a quest or a job", (unsigned)g_closers.size());
    return;
  }
  if (g_next == 0) {
    if (pause-- > 0) return;
    if (!FindHero()) return;
    going = {};
    for (auto* n = oCLogManager::GetLogManager().m_lstTopics.GetNextInList(); n; n = n->GetNextInList()) {
      oCLogTopic* t = n->GetData();
      if (t && t->m_enuSection != oCLogTopic::zELogSection_Notes && (int)t->m_enuStatus == Script::RUNNING && t->m_strDescription.ToChar())
        going.titles.insert(t->m_strDescription.ToChar());
    }
    for (int j : g_jobs) {
      int n = 0;
      if (j >= 0 && g_scripts.Number(j, 0, n) && n == Script::RUNNING) going.jobs.insert(j);
    }
    g_found.clear();
  }
  // The people may change between two pictures
  FindPeople(people);
  int steps = 0;
  while (!going.empty() && g_next < g_closers.size() && steps < 4000) {
    const int d = g_closers[g_next++];
    const auto npc = people.find(g_reader->Dialogs()[d].npc);
    if (npc == people.end() || g_found.count(npc->second)) {
      steps += 5;
      continue;
    }
    if (g_reader->Ends(d, npc->second, going, steps)) g_found.insert(npc->second);
  }
  if (!going.empty() && g_next < g_closers.size()) return;
  g_next = 0;
  pause = 30;
  g_enders = g_found;
  if (g_testing) {
    static size_t last = (size_t)-1;
    if (last != g_enders.size()) Log("TEST %u people wait for the end of a quest", (unsigned)g_enders.size());
    last = g_enders.size();
  }
}

// The waypoint next to the hero says in which place they are. Also without hints: who asks for them later has been there all the same.
// True when they have never been there before
bool TellPlace(QuestieCore* core) {
  if (!oCNpc::player || !ogame || !ogame->GetGameWorld() || !ogame->GetGameWorld()->wayNet) return false;
  zCWaypoint* w = ogame->GetGameWorld()->wayNet->GetNearestWaypoint(oCNpc::player->GetPositionWorld());
  return w && w->name.ToChar() && questie_walk(core, w->name.ToChar());
}

}  // namespace ENGINE
