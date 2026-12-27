// Which quests can begin at this moment: the condition of a dialog that begins one is true, its person is here and alive.
//
// The conditions are never called. A condition may change something, and calling hundreds of them would be the end of every surprise.
// Instead their byte code is followed step by step: values are read from the game, whatever would be written stays in here.
// What cannot be known in this way (a random number, a function of the engine that is not in the list) makes the answer unknown, and
// such a quest is not called ready.

#include <Windows.h>
#include <Union/Hook.h>
#include <ZenGin/zGothicAPI.h>
#include "Questie.h"
#include <string>
#include <unordered_map>
#include <vector>

namespace ENGINE {

namespace {

struct Value {
  enum Kind { UNKNOWN, NUMBER, VARIABLE, PERSON } kind = UNKNOWN;
  int number = 0;
  // the element of an array, and whose member it is
  int index = 0;
  oCNpc* of = nullptr;
};
Value Number(int n) { return { Value::NUMBER, n }; }

enum External { E_OTHER, E_KNOWS, E_STATE, E_ITEMS, E_GUILD, E_TIME, E_DEAD, E_TALENT, E_DISTANCE, E_REFUSE };

struct Reader {
  zCPar_Symbol* const* table;
  int count;
  const unsigned char* code;
  int size;
  int hero, other, self;
  int stateTalk;
  // from an object of the engine to what the scripts see of it
  int toScript;
  std::unordered_map<int, External> externals;
  // functions by their place in the code
  std::unordered_map<int, int> functions;
};
Reader g_r;

struct Run {
  oCNpc* npc;
  int steps = 0;
  // what would have been written: symbol and element
  std::unordered_map<long long, Value> written;
};

oCNpc* PersonOf(const Run& run, int symbol) {
  if (symbol == g_r.hero || symbol == g_r.other) return oCNpc::player;
  if (symbol == g_r.self) return run.npc;
  // another one: their address is in the symbol, when they are in this world
  zCPar_Symbol* s = symbol >= 0 && symbol < g_r.count ? g_r.table[symbol] : nullptr;
  if (!s || s->type != zPAR_TYPE_INSTANCE) return nullptr;
  char* at = (char*)s->GetInstanceAdr();
  if (!at) return nullptr;
  zCVob* vob = (zCVob*)(at - g_r.toScript);
  auto* list = ogame->GetGameWorld()->voblist_npcs;
  for (auto* n = list; n; n = n->GetNextInList()) if ((zCVob*)n->GetData() == vob) return n->GetData();
  return nullptr;
}

long long KeyOf(const Value& v) { return (long long)v.number << 16 | (v.index & 0xFFFF); }

Value Read(const Run& run, const Value& v) {
  if (v.kind != Value::VARIABLE) return v;
  const auto found = run.written.find(KeyOf(v));
  if (found != run.written.end()) return found->second;
  zCPar_Symbol* s = g_r.table[v.number];
  if (!s) return {};
  if (s->type == zPAR_TYPE_INSTANCE) return { Value::PERSON, v.number };
  if (s->type != zPAR_TYPE_INT) return {};
  if (s->flags & zPAR_FLAG_CLASSVAR) return v.of ? Number(((int*)((char*)v.of + g_r.toScript + s->offset))[v.index]) : Value{};
  if (s->ele <= 1) return Number(s->single_intdata);
  return s->intdata && v.index >= 0 && v.index < (int)s->ele ? Number(s->intdata[v.index]) : Value{};
}

Value Engine(const Run& run, External what, const std::vector<Value>& a) {
  auto number = [&](size_t i, int& n) {
    const Value v = i < a.size() ? Read(run, a[i]) : Value{};
    n = v.number;
    // a person or an item stands for its number
    return v.kind == Value::NUMBER || v.kind == Value::PERSON;
  };
  auto person = [&](size_t i) -> oCNpc* {
    if (i >= a.size()) return nullptr;
    const Value v = Read(run, a[i]);
    return v.kind == Value::PERSON ? PersonOf(run, v.number) : nullptr;
  };
  int n = 0;
  switch (what) {
    case E_KNOWS: return number(1, n) ? Number(ogame->GetInfoManager()->InformationTold(n) != 0) : Value{};
    // the condition is asked while they talk
    case E_STATE: return number(1, n) && n == g_r.stateTalk ? Number(1) : Value{};
    case E_ITEMS: {
      oCNpc* p = person(0);
      if (!p || !number(1, n)) return {};
      oCItem* item = p->IsInInv(n, 1);
      return Number(item ? item->amount : 0);
    }
    case E_GUILD: { oCNpc* p = person(0); return p ? Number(p->GetTrueGuild()) : Value{}; }
    // the hero can wait for the right hour
    case E_TIME: return Number(1);
    case E_DEAD: { oCNpc* p = person(0); return p ? Number(p->GetAttribute(NPC_ATR_HITPOINTS) <= 0) : Value{}; }
    case E_TALENT: { oCNpc* p = person(0); return p && number(1, n) ? Number(p->GetTalentSkill(n)) : Value{}; }
    case E_DISTANCE: return Number(200);
    case E_REFUSE: return Number(0);
    default: return {};
  }
}

Value Follow(Run& run, int function, std::vector<Value> stack, int depth) {
  zCPar_Symbol* f = function >= 0 && function < g_r.count ? g_r.table[function] : nullptr;
  if (!f || depth > 6) return {};
  int at = f->single_intdata;
  oCNpc* inUse = nullptr;
  auto pop = [&]() -> Value {
    if (stack.empty()) return {};
    const Value v = stack.back();
    stack.pop_back();
    return v;
  };
  while (at >= 0 && at < g_r.size && ++run.steps < 4000) {
    const unsigned char op = g_r.code[at++];
    int v = 0, index = 0;
    switch (op) {
      case 245: case 61: case 62: case 64: case 65: case 67: case 75: case 76: case 80:
        if (at + 4 > g_r.size) return {};
        memcpy(&v, g_r.code + at, 4);
        at += 4;
        if (op == 245) index = g_r.code[at++];
    }
    switch (op) {
      case 60: return stack.empty() ? Number(0) : Read(run, stack.back());
      case 64: stack.push_back(Number(v)); break;
      case 65: case 245: case 67: {
        if (v < 0 || v >= g_r.count) return {};
        Value x{ Value::VARIABLE, v, index };
        if (g_r.table[v] && g_r.table[v]->flags & zPAR_FLAG_CLASSVAR) x.of = inUse;
        // An instance as a number is its number
        if (op == 67) x = { Value::PERSON, v };
        stack.push_back(x);
        break;
      }
      case 80: inUse = PersonOf(run, v); break;
      case 75: at = v; break;
      case 76: {
        const Value c = Read(run, pop());
        // Both ways are open: nobody knows
        if (c.kind != Value::NUMBER) return {};
        if (!c.number) at = v;
        break;
      }
      case 61: case 62: {
        int symbol = v;
        if (op == 61) {
          const auto found = g_r.functions.find(v);
          if (found == g_r.functions.end()) return {};
          symbol = found->second;
        }
        zCPar_Symbol* s = g_r.table[symbol];
        std::vector<Value> args(s->ele);
        for (int i = (int)s->ele - 1; i >= 0; i--) args[i] = pop();
        if (!(s->flags & zPAR_FLAG_RETURN)) break;
        if (op == 62) {
          const auto known = g_r.externals.find(symbol);
          stack.push_back(known == g_r.externals.end() ? Value{} : Engine(run, known->second, args));
        } else {
          for (Value& a : args) a = Read(run, a);
          stack.push_back(Follow(run, symbol, args, depth + 1));
        }
        break;
      }
      case 30: case 31: case 32: case 33: {
        Value a = Read(run, pop());
        if (a.kind == Value::NUMBER) a.number = op == 31 ? -a.number : op == 32 ? !a.number : op == 33 ? ~a.number : a.number;
        else a = {};
        stack.push_back(a);
        break;
      }
      case 9: case 19: case 20: case 21: case 22: case 70: case 71: case 72: case 73: case 74: {
        const Value to = pop(), from = Read(run, pop());
        if (to.kind != Value::VARIABLE) break;
        const Value old = Read(run, to);
        Value now = from;
        if (op == 19 || op == 20) now = old.kind == Value::NUMBER && from.kind == Value::NUMBER ? Number(op == 19 ? old.number + from.number : old.number - from.number) : Value{};
        else if (op != 9 && op != 72 && op != 74) now = {};
        run.written[KeyOf(to)] = now;
        break;
      }
      default: {
        if (op > 18 || op == 10) return {};
        const Value a = Read(run, pop()), b = Read(run, pop());
        const bool ka = a.kind == Value::NUMBER || a.kind == Value::PERSON, kb = b.kind == Value::NUMBER || b.kind == Value::PERSON;
        // one half can decide alone
        if (op == 12 && ((ka && !a.number) || (kb && !b.number))) { stack.push_back(Number(0)); break; }
        if (op == 11 && ((ka && a.number) || (kb && b.number))) { stack.push_back(Number(1)); break; }
        if (!ka || !kb) { stack.push_back({}); break; }
        const int x = a.number, y = b.number;
        int z = 0;
        switch (op) {
          case 0: z = x + y; break;
          case 1: z = x - y; break;
          case 2: z = x * y; break;
          case 3: if (!y) return {}; z = x / y; break;
          case 4: if (!y) return {}; z = x % y; break;
          case 5: z = x | y; break;
          case 6: z = x & y; break;
          case 7: z = x < y; break;
          case 8: z = x > y; break;
          case 11: z = x || y; break;
          case 12: z = x && y; break;
          case 13: z = x << (y & 31); break;
          case 14: z = x >> (y & 31); break;
          case 15: z = x <= y; break;
          case 16: z = x == y; break;
          case 17: z = x != y; break;
          case 18: z = x >= y; break;
        }
        stack.push_back(Number(z));
      }
    }
  }
  return {};
}

struct Begin { int quest; oCInfo* info; };
std::vector<Begin> g_begins;

// Once for each game: names become numbers
bool Prepare() {
  static bool done = false, fine = false;
  if (done) return fine;
  done = true;
  auto& t = parser->symtab.table;
  g_r.count = t.GetNum();
  g_r.table = &t[0];
  g_r.code = (const unsigned char*)parser->stack.stack;
  g_r.size = parser->stack.stacksize;
  g_r.hero = parser->GetIndex(zSTRING("HERO"));
  g_r.other = parser->GetIndex(zSTRING("OTHER"));
  g_r.self = parser->GetIndex(zSTRING("SELF"));
  g_r.stateTalk = parser->GetIndex(zSTRING("ZS_TALK"));
  static const struct { const char* name; External what; } known[] = {
    { "NPC_KNOWSINFO", E_KNOWS }, { "NPC_ISINSTATE", E_STATE }, { "NPC_HASITEMS", E_ITEMS }, { "NPC_GETTRUEGUILD", E_GUILD }, { "WLD_ISTIME", E_TIME },
    { "NPC_ISDEAD", E_DEAD }, { "NPC_GETTALENTSKILL", E_TALENT }, { "NPC_GETDISTTONPC", E_DISTANCE }, { "NPC_GETDISTTOPLAYER", E_DISTANCE }, { "NPC_REFUSETALK", E_REFUSE },
  };
  for (auto& k : known) { const int i = parser->GetIndex(zSTRING(k.name)); if (i >= 0) g_r.externals[i] = k.what; }
  for (int i = 0; i < g_r.count; i++) {
    zCPar_Symbol* s = g_r.table[i];
    if (s && s->type == zPAR_TYPE_FUNC && !(s->flags & (zPAR_FLAG_EXTERNAL | zPAR_FLAG_CLASSVAR)) && s->flags & zPAR_FLAG_CONST) g_r.functions[s->single_intdata] = i;
  }
  fine = g_r.code && g_r.size > 0 && g_r.hero >= 0;
  if (!fine) Log("!!! the scripts could not be read, no hints");
  return fine;
}

} // namespace

// After every load: the dialogs are the same, but the engine may have made them again
void Ready_Reset() { g_begins.clear(); }

void TellReady(QuestieCore* core) {
  if (!questie_hints(core) || !ogame || !ogame->GetInfoManager() || !oCNpc::player || !ogame->GetGameWorld() || !Prepare()) return;
  LARGE_INTEGER a, b, f;
  QueryPerformanceCounter(&a);
  // where the scripts see the hero, and where the engine has them
  char* seen = (char*)g_r.table[g_r.hero]->GetInstanceAdr();
  if (!seen) return;
  g_r.toScript = (int)(seen - (char*)oCNpc::player);
  const bool first = g_begins.empty();
  if (first) {
    std::unordered_map<std::string, oCInfo*> all;
    for (auto* n = ogame->GetInfoManager()->infoList.GetNextInList(); n; n = n->GetNextInList()) {
      oCInfo* i = n->GetData();
      if (i && i->instance >= 0 && i->instance < g_r.count && g_r.table[i->instance]) all[g_r.table[i->instance]->name.ToChar()] = i;
    }
    int quest = 0;
    for (unsigned n = 0; const char* name = questie_dialog(core, n, &quest); n++) {
      const auto found = all.find(name);
      if (found != all.end()) g_begins.push_back({ quest, found->second });
    }
  }
  // who is in this world, by the number of their instance
  std::unordered_map<int, oCNpc*> people;
  for (auto* n = ogame->GetGameWorld()->voblist_npcs; n; n = n->GetNextInList()) {
    oCNpc* p = n->GetData();
    if (p && p != oCNpc::player && p->GetAttribute(NPC_ATR_HITPOINTS) > 0) people.emplace(p->GetInstance(), p);
  }
  std::vector<int> ready;
  int unknown = 0;
  for (const Begin& g : g_begins) {
    const oCInfo& i = *g.info;
    if (i.told && !i.pd.permanent) continue;
    const auto npc = people.find(i.pd.npc);
    if (npc == people.end()) continue;
    if (!ready.empty() && ready.back() == g.quest) continue;
    Run run{ npc->second };
    const Value v = i.pd.conditions > 0 ? Follow(run, i.pd.conditions, {}, 0) : Number(1);
    if (v.kind == Value::UNKNOWN) unknown++;
    if (v.kind == Value::NUMBER && v.number) ready.push_back(g.quest);
  }
  questie_ready(core, ready.data(), (unsigned)ready.size());
  if (g_testing) {
    std::string all;
    for (int q : ready) all += " " + std::to_string(q);
    static std::string last;
    if (all != last) Log("TEST ready:%s", all.c_str());
    last = all;
  }
  QueryPerformanceCounter(&b);
  QueryPerformanceFrequency(&f);
  if (first) Log("%u dialogs begin quests, %u quests can begin now, %d answers unknown, %u people, %.2f ms", (unsigned)g_begins.size(), (unsigned)ready.size(), unknown, (unsigned)people.size(), (b.QuadPart - a.QuadPart) * 1000.0 / f.QuadPart);
}

// The waypoint next to the hero says in which place they are
void TellPlace(QuestieCore* core) {
  if (!questie_hints(core) || !oCNpc::player || !ogame || !ogame->GetGameWorld() || !ogame->GetGameWorld()->wayNet) return;
  if (zCWaypoint* w = ogame->GetGameWorld()->wayNet->GetNearestWaypoint(oCNpc::player->GetPositionWorld())) questie_walk(core, w->name.ToChar());
}

} // namespace ENGINE
