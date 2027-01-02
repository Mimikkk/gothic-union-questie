// Who gets a mark, checked with the compiled scripts of a game and without the game itself.
//
//     marks g1|g2|archolos GOTHIC.DAT core/web/g1.tsv
//
// Everybody is alive and near, everything else is what a new game has, unless a check changes it.
#include "../src/Script.h"
#include <algorithm>
#include <chrono>
#include <cstdio>
#include <cstring>
#include <fstream>
#include <iterator>
#include <set>
#include <sstream>

using namespace Script;

static int g_bad = 0;
static void Check(bool good, const std::string& what) {
  printf("%s  %s\n", good ? "ok " : "BAD", what.c_str());
  if (!good) g_bad++;
}

struct World : Game {
  std::vector<std::string> names;
  std::vector<Symbol> symbols;
  std::vector<std::vector<int>> numbers;
  std::vector<std::vector<std::string>> texts;
  std::vector<unsigned char> code;
  std::unordered_map<std::string, int> by;
  // what a check changes
  std::set<int> told, dead;
  std::map<int, int> items;
  int guild = 0, day = 0;

  int Find(const char* name) override {
    const auto f = by.find(name);
    return f == by.end() ? -1 : f->second;
  }
  bool Number(int s, int i, int& to) override {
    if (i < 0 || i >= (int)numbers[s].size()) return false;
    to = numbers[s][i];
    return true;
  }
  const char* Text(int s, int i) override { return i >= 0 && i < (int)texts[s].size() ? texts[s][i].c_str() : nullptr; }
  static void* Of(int symbol) { return (void*)(size_t)(symbol + 1); }
  void* Hero() override { return (void*)(size_t)-1; }
  void* Person(int s) override { return Of(s); }
  bool Member(void* p, int s, int, int& to) override {
    to = p == Hero() && names[s] == "C_NPC.GUILD" ? guild : 0;
    return true;
  }
  bool Ask(Question what, void* p, int n, int& to) override {
    switch (what) {
      case ASK_TOLD: to = told.count(n) != 0; return true;
      case ASK_ITEMS: {
        const auto f = items.find(n);
        to = p == Hero() && f != items.end() ? f->second : 0;
        return true;
      }
      case ASK_GUILD: to = p == Hero() ? guild : 0; return true;
      case ASK_DEAD: to = dead.count((int)(size_t)p - 1) != 0; return true;
      case ASK_TALENT: to = 0; return true;
      case ASK_DAY: to = day; return true;
    }
    return false;
  }

  void Set(const char* name, int to) {
    const int i = Find(name);
    if (i >= 0 && !numbers[i].empty()) numbers[i][0] = to;
    else Check(false, std::string(name) + " is not there");
  }
  void Tell(const char* name) {
    const int i = Find(name);
    if (i >= 0) told.insert(i);
    else Check(false, std::string(name) + " is not there");
  }

  bool Load(const char* path) {
    std::ifstream f(path, std::ios::binary);
    const std::vector<unsigned char> d((std::istreambuf_iterator<char>(f)), {});
    size_t p = 1;
    auto number = [&] {
      unsigned v = 0;
      if (p + 4 <= d.size()) memcpy(&v, &d[p], 4);
      p += 4;
      return v;
    };
    auto line = [&] {
      std::string s;
      while (p < d.size() && d[p] != '\n') s += (char)d[p++];
      p++;
      return s;
    };
    if (d.size() < 100) return false;
    const unsigned n = number();
    p += 4 * n;
    for (unsigned i = 0; i < n && p < d.size(); i++) {
      std::string name;
      if (number()) name = line();
      for (char& c : name) c = (char)toupper((unsigned char)c);
      p += 4;
      const unsigned bits = number();
      p += 20;
      Symbol s;
      const unsigned type = bits >> 12 & 15, flags = bits >> 16 & 63;
      s.count = bits & 0xFFF;
      s.member = (flags & 4) != 0;
      s.external = (flags & 8) != 0;
      s.returns = (flags & 2) != 0;
      s.kind = type == 2 ? Symbol::NUMBER : type == 3 ? Symbol::TEXT : type == 5 ? Symbol::FUNCTION : type == 7 ? Symbol::PERSON : Symbol::OTHER;
      std::vector<int> ints;
      std::vector<std::string> strings;
      if (!s.member) {
        if (type == 1) p += 4 * s.count;
        else if (type == 2)
          for (int k = 0; k < s.count; k++) ints.push_back((int)number());
        else if (type == 3)
          for (int k = 0; k < s.count; k++) strings.push_back(line());
        else if (type >= 4 && type <= 7) {
          const int at = (int)number();
          if ((type == 5 && flags & 1 && !s.external) || type == 7) ints.push_back(at);
          if (type == 5 && flags & 1 && !s.external) s.address = at;
        }
      }
      p += 4;
      if (!name.empty()) by[name] = (int)i;
      names.push_back(name);
      symbols.push_back(s);
      numbers.push_back(ints);
      texts.push_back(strings);
    }
    const unsigned size = number();
    if (p + size > d.size()) return false;
    code.assign(d.begin() + p, d.begin() + p + size);
    return true;
  }

  // Instances whose code sets a condition or what is said: the last value before each member
  std::vector<Dialog> Dialogs() {
    const int npc = Find("C_INFO.NPC"), cond = Find("C_INFO.CONDITION"), info = Find("C_INFO.INFORMATION"), perm = Find("C_INFO.PERMANENT");
    std::vector<Dialog> out;
    for (int i = 0; i < (int)symbols.size(); i++) {
      if (symbols[i].kind != Symbol::PERSON || numbers[i].empty()) continue;
      Dialog d{ i, -1, 0, 0, false };
      int a = 0, b = 0;
      bool is = false;
      for (size_t at = (size_t)std::max(0, numbers[i][0]); numbers[i][0] > 0 && at < code.size() && code[at] != 60;) {
        const unsigned char op = code[at++];
        int v = 0;
        const bool more = op == 61 || op == 62 || op == 64 || op == 65 || op == 67 || op == 75 || op == 76 || op == 80 || op == 245;
        if (more) {
          if (at + 4 > code.size()) break;
          memcpy(&v, &code[at], 4);
          at += op == 245 ? 5 : 4;
        }
        if (op == 64 || op == 67) {
          a = b;
          b = v;
          continue;
        }
        if (op == 65) {
          a = b;
          b = v >= 0 && v < (int)symbols.size() && !symbols[v].member && symbols[v].kind == Symbol::NUMBER && !numbers[v].empty() ? numbers[v][0] : v;
          continue;
        }
        if (op == 9 || op == 72) {
          if (b == npc) d.npc = a;
          if (b == cond) d.conditions = a, is = true;
          if (b == info) d.information = a, is = true;
          if (b == perm) d.permanent = a != 0;
        }
      }
      if (is) out.push_back(d);
    }
    return out;
  }
};

struct Web {
  std::vector<std::string> codes, titles;
  struct Begins {
    int quest;
    std::string dialog;
  };
  std::vector<Begins> begins;
  std::vector<std::vector<std::string>> jobs;
  explicit Web(const char* path) {
    std::ifstream f(path, std::ios::binary);
    for (std::string l; std::getline(f, l);) {
      if (!l.empty() && l.back() == '\r') l.pop_back();
      std::vector<std::string> p;
      std::stringstream s(l);
      for (std::string x; std::getline(s, x, '\t');) p.push_back(x);
      if (p.empty()) continue;
      if (p[0] == "Q") {
        codes.push_back(p[1]);
        titles.push_back(p[2]);
      }
      if (p[0] == "D")
        for (size_t i = 2; i < p.size(); i++) begins.push_back({ atoi(p[1].c_str()), p[i] });
      if (p[0] == "J") jobs.emplace_back(p.begin() + 1, p.end());
    }
  }
};

enum { SILENT = 0, NEW = 1, GOLD = 2, SILVER = 4 };

struct Marks {
  World& w;
  Web& web;
  Reader reader;
  std::unordered_map<int, int> place;
  // state of the quests in the journal, by code. Missing = not in it
  std::map<std::string, int> journal;
  Marks(World& w, Web& web) : w(w), web(web), reader(w, w.symbols, w.code.data(), (int)w.code.size()) {
    reader.Dialogs(w.Dialogs());
    for (int i = 0; i < (int)reader.Dialogs().size(); i++) place[reader.Dialogs()[i].instance] = i;
    UseJobs();
  }
  void UseJobs() {
    for (auto& j : web.jobs) {
      std::vector<int> all;
      for (size_t i = 1; i < j.size(); i++)
        if (const int d = w.Find(j[i].c_str()); d >= 0) all.push_back(d);
      if (const int v = w.Find(j[0].c_str()); v >= 0) reader.Job(v, all);
    }
  }
  // name of the person -> marks. As in Ready.cpp
  std::map<std::string, int> Look(std::set<int>* ready = nullptr) {
    std::map<std::string, int> out;
    std::set<int> have;
    auto one = [&](int quest, const std::string& name) {
      const auto f = place.find(w.Find(name.c_str()));
      if (f == place.end() || (quest < 0 && have.count(f->second))) return;
      have.insert(f->second);
      const int npc = reader.Dialogs()[f->second].npc;
      if (npc < 0 || npc >= (int)w.names.size() || w.dead.count(npc)) return;
      const auto t = quest < 0 ? journal.end() : journal.find(web.codes[quest]);
      const Begin b = reader.LookAt(f->second, World::Of(npc), quest < 0 || t != journal.end(), t != journal.end() && t->second == RUNNING);
      if (b.begins) out[w.names[npc]] |= NEW;
      if (b.gave) out[w.names[npc]] |= SILVER;
      if (b.ready && ready && quest >= 0) ready->insert(quest);
    };
    for (auto& b : web.begins) one(b.quest, b.dialog);
    for (auto& j : web.jobs)
      for (size_t i = 1; i < j.size(); i++) one(-1, j[i]);
    Going going;
    for (size_t q = 0; q < web.codes.size(); q++)
      if (const auto t = journal.find(web.codes[q]); t != journal.end() && t->second == RUNNING) going.titles.insert(web.titles[q]);
    std::unordered_set<int> jobs;
    for (auto& j : web.jobs)
      if (const int v = w.Find(j[0].c_str()); v >= 0) {
        jobs.insert(v);
        if (w.numbers[v][0] == RUNNING) going.jobs.insert(v);
      }
    if (!closed) {
      closers = reader.Closers(jobs);
      closed = true;
    }
    int steps = 0;
    for (int d : closers) {
      const int npc = reader.Dialogs()[d].npc;
      if (npc >= 0 && npc < (int)w.names.size() && !w.dead.count(npc) && !going.empty() && reader.Ends(d, World::Of(npc), going, steps))
        out[w.names[npc]] |= GOLD;
    }
    return out;
  }
  int Of(const char* who) {
    const auto all = Look();
    const auto f = all.find(who);
    return f == all.end() ? SILENT : f->second;
  }
  bool closed = false;
  std::vector<int> closers;
};

static std::string Say(int m) {
  std::string s;
  if (m & NEW) s += "!";
  if (m & GOLD) s += "gold ?";
  else if (m & SILVER) s += "silver ?";
  return s.empty() ? "nothing" : s;
}

static void Whistler(World& w, Web& web) {
  Marks m(w, web);
  const char* who = "STT_309_WHISTLER";
  auto want = [&](int mark, const char* when) {
    const int is = m.Of(who);
    Check((is & GOLD ? is & ~SILVER : is) == mark, std::string("Whistler, ") + when + ": " + Say(is));
  };
  const World fresh = w;
  want(NEW, "nothing told, empty journal");
  m.journal["CH1_JOINOC"] = RUNNING;
  want(NEW, "nothing told, the way into the camp is in the journal");
  w.Tell("DIA_WHISTLER_IAMNEW");
  want(NEW, "after I AM NEW");
  w.Tell("DIA_WHISTLER_FAVOUR");
  want(SILENT, "asked, but the hero has said no");
  w.Set("WHISTLER_BUYMYSWORD", RUNNING);
  w.day = 3;
  w.Set("WHISTLER_BUYMYSWORD_DAY", 3);
  want(SILVER, "taken");
  const int sword = 4435;
  w.items[sword] = 1;
  want(GOLD, "with the sword on the same day");
  w.day = 4;
  want(GOLD, "with the sword a day later");
  w.day = 5;
  want(SILVER, "with the sword, but too late");
  w.items.clear();
  w.day = 4;
  want(SILVER, "without the sword");
  w.Set("WHISTLER_BUYMYSWORD", SUCCESS);
  w.Tell("DIA_WHISTLER_MYSWORD_SUCCESS");
  want(SILENT, "handed in, the way into the camp still goes on");
  for (int state : { 3, 4 }) {
    w.Set("WHISTLER_BUYMYSWORD", state);
    want(SILENT, state == 3 ? "failed" : "given back");
  }
  w = fresh;
  // Somebody of a camp is not new any more, and nobody offers anything then
  m.journal["CH1_JOINOC"] = RUNNING;
  w.guild = 1;
  want(SILENT, "the hero belongs to a camp");
  w = fresh;
  w.dead.insert(w.Find(who));
  want(SILENT, "dead");
  w = fresh;
}

// Small scripts for what the real ones do not show clearly
static void Small() {
  struct Tiny : World {
    int Add(const char* name, Symbol::Kind kind, std::vector<int> v = {}, int params = 1, bool external = false, bool returns = false) {
      by[name] = (int)names.size();
      names.push_back(name);
      Symbol s;
      s.kind = kind;
      s.count = params;
      s.external = external;
      s.returns = returns;
      symbols.push_back(s);
      numbers.push_back(v);
      texts.push_back({});
      return (int)names.size() - 1;
    }
    void Op(int op) { code.push_back((unsigned char)op); }
    void Op(int op, int v) {
      Op(op);
      for (int i = 0; i < 4; i++) code.push_back((unsigned char)(v >> 8 * i));
    }
    int Function(const char* name, bool returns) {
      const int f = Add(name, Symbol::FUNCTION, {}, 0, false, returns);
      symbols[f].address = (int)code.size();
      return f;
    }
  };
  Tiny w;
  w.code.push_back(60);
  const int hero = w.Add("HERO", Symbol::PERSON), knows = w.Add("NPC_KNOWSINFO", Symbol::FUNCTION, {}, 2, true, true),
            has = w.Add("NPC_HASITEMS", Symbol::FUNCTION, {}, 2, true, true);
  const int job = w.Add("JOB", Symbol::NUMBER, { 0 }), flag = w.Add("FLAG", Symbol::NUMBER, { 0 }), one = w.Add("ONE", Symbol::PERSON),
            two = w.Add("TWO", Symbol::PERSON);
  const int random = w.Add("HLP_RANDOM", Symbol::FUNCTION, {}, 1, true, true);
  std::vector<int> d;
  for (int i = 0; i < 12; i++) d.push_back(w.Add(("D" + std::to_string(i)).c_str(), Symbol::PERSON));
  std::vector<Dialog> all;
  auto told = [&](int i) {
    w.Op(67, hero);
    w.Op(64, d[i]);
    w.Op(62, knows);
  };
  auto dialog = [&](int i, int npc, auto condition, auto say) {
    const int c = w.Function(("C" + std::to_string(i)).c_str(), true);
    condition();
    w.Op(60);
    const int s = w.Function(("S" + std::to_string(i)).c_str(), false);
    say();
    w.Op(60);
    all.push_back({ d[i], npc, c, s, false });
  };
  auto set = [&](int variable) {
    return [&w, variable] {
      w.Op(64, 1);
      w.Op(65, variable);
      w.Op(9);
    };
  };
  auto nothing = [] {};
  auto yes = [&] { w.Op(64, 1); };
  dialog(0, one, yes, nothing);
  dialog(1, one, [&] { told(0); }, set(flag));
  // 2: after 1, and only when 1 has set the flag, and not after 3
  dialog(
      2, one,
      [&] {
        told(3);
        w.Op(32);
        told(1);
        w.Op(12);
        w.Op(65, flag);
        w.Op(12);
      },
      set(job));
  dialog(3, one, yes, nothing);
  // 4 and 5 wait for each other
  dialog(4, one, [&] { told(5); }, set(job));
  dialog(5, one, [&] { told(4); }, nothing);
  // 6: somebody else has to say it first
  dialog(6, one, [&] { told(7); }, set(job));
  dialog(7, two, yes, nothing);
  // 8: after a talk that needs an item
  dialog(8, one, [&] { told(9); }, set(job));
  dialog(
      9, one,
      [&] {
        w.Op(67, hero);
        w.Op(64, 77);
        w.Op(62, has);
      },
      nothing);
  // 10: nobody can know it
  dialog(
      10, one,
      [&] {
        w.Op(64, 2);
        w.Op(62, random);
      },
      set(job));
  // 11: an entry in the journal is no job
  dialog(11, one, yes, nothing);
  Reader r(w, w.symbols, w.code.data(), (int)w.code.size());
  r.Dialogs(all);
  std::vector<int> givers;
  for (int i : { 2, 4, 6, 8, 10, 11 }) givers.push_back(d[i]);
  r.Job(job, givers);
  auto begins = [&](int i) { return r.LookAt(i, World::Of(one), true, false).begins; };
  Check(begins(2), "two talks before, one of them sets a value that is needed, and one that must not be told");
  Check(!begins(4), "two talks that wait for each other");
  Check(!begins(6), "somebody else has to say it first");
  w.told.insert(d[7]);
  Check(begins(6), "they have said it");
  Check(!begins(8), "the talk before needs an item");
  w.items[77] = 1;
  Check(begins(8), "with the item");
  Check(!begins(10), "nobody knows");
  Check(!begins(11), "a talk that begins no job");
  Check(w.numbers[flag][0] == 0 && w.numbers[job][0] == 0 && w.told.size() == 1, "nothing in the game has changed");
  for (int state = 1; state <= 4; state++) {
    w.numbers[job][0] = state;
    Check(!begins(2), "the job has the state " + std::to_string(state));
  }
}

int main(int argc, char** argv) {
  if (argc < 4) {
    printf("marks g1|g2|archolos GOTHIC.DAT web.tsv\n");
    return 1;
  }
  const std::string game = argv[1];
  Small();
  World w;
  if (!w.Load(argv[2])) {
    printf("%s cannot be read\n", argv[2]);
    return 1;
  }
  Web web(argv[3]);
  if (const int k = w.Find("KAPITEL"); k >= 0) w.numbers[k][0] = 1;
  if (game == "g1") Whistler(w, web);
  Marks m(w, web);
  printf("%u dialogs, %u begin something, %u jobs\n", (unsigned)m.reader.Dialogs().size(), (unsigned)web.begins.size(), (unsigned)web.jobs.size());

  // A new game, and who has got their "!" only by the way through other talks
  std::set<int> ready;
  const auto now = m.Look(&ready);
  std::set<std::string> direct;
  for (auto& b : web.begins) {
    const auto f = m.place.find(w.Find(b.dialog.c_str()));
    if (f != m.place.end() && ready.count(b.quest) && m.reader.LookAt(f->second, World::Of(m.reader.Dialogs()[f->second].npc), false, false).ready)
      direct.insert(w.names[m.reader.Dialogs()[f->second].npc]);
  }
  int news = 0;
  std::string more;
  for (auto& [who, mark] : now)
    if (mark & NEW) {
      news++;
      if (!direct.count(who)) more += " " + who;
    }
  printf("new game: %d people with a \"!\", %u of them without any talk before. Added:%s\n", news, (unsigned)direct.size(), more.c_str());

  // Each job alone: its topic is in the journal, everything of the person was said before it. Marks have to come and go
  for (size_t q = 0; q < web.codes.size(); q++) m.journal[web.codes[q]] = 3;
  for (auto& j : web.jobs) {
    const int v = w.Find(j[0].c_str());
    if (v < 0) {
      Check(false, j[0] + " is not there");
      continue;
    }
    std::string who;
    for (size_t i = 1; i < j.size(); i++) {
      const auto f = m.place.find(w.Find(j[i].c_str()));
      if (f == m.place.end()) continue;
      const int npc = m.reader.Dialogs()[f->second].npc;
      const std::set<int> before = w.told;
      w.told.insert(m.reader.Dialogs()[f->second].instance);
      w.numbers[v][0] = RUNNING;
      const bool goes = m.reader.LookAt(f->second, World::Of(npc), true, false).gave;
      w.numbers[v][0] = SUCCESS;
      const bool rest = m.reader.LookAt(f->second, World::Of(npc), true, false).gave;
      w.numbers[v][0] = 0;
      w.told = before;
      // Another job of the same talk may go on, so only the first is asked
      if (!goes || rest) Check(false, j[0] + ": silver ? of " + w.names[npc]);
      if (npc >= 0) who += (who.empty() ? "" : ", ") + w.names[npc] + (m.reader.LookAt(f->second, World::Of(npc), true, false).begins ? " (now)" : "");
    }
    printf("  %-42s %s\n", j[0].c_str(), who.c_str());
  }
  m.journal.clear();

  // How long it takes: the look that happens all three seconds, and each part of the other one
  double worst = 0, sum = 0;
  constexpr int kTimes = 50;
  for (int i = 0; i < kTimes; i++) {
    const auto a = std::chrono::steady_clock::now();
    for (auto& b : web.begins) {
      const auto f = m.place.find(w.Find(b.dialog.c_str()));
      if (f != m.place.end()) m.reader.LookAt(f->second, World::Of(m.reader.Dialogs()[f->second].npc), false, false);
    }
    const double ms = std::chrono::duration<double, std::milli>(std::chrono::steady_clock::now() - a).count();
    worst = std::max(worst, ms);
    sum += ms;
  }
  printf("one look at all who begin something: %.2f ms, at most %.2f ms\n", sum / kTimes, worst);
  printf(g_bad ? "%d BAD\n" : "EVERYTHING IS RIGHT\n", g_bad);
  return g_bad != 0;
}
