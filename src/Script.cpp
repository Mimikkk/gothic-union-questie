// Conditions and dialogs are never called. A condition may change something, and calling hundreds of them would be the end of every
// surprise. Instead their byte code is followed step by step: values are read from the game, whatever would be written stays in here.
// What cannot be known in this way (a random number, a function of the engine that is not in the list) makes the answer unknown, and
// nobody gets a mark for it.

#include "Script.h"
#include <algorithm>
#include <cstring>

namespace Script {

namespace {

// Talks on the way to a quest, one after the other, and how often a condition is tried in all
constexpr size_t kWay = 8;
constexpr int kTries = 40;

Value Number(int n) { return { Value::NUMBER, n }; }

// Length of what follows an operation
int Extra(unsigned char op) {
  switch (op) {
    case 245: return 5;
    case 61:
    case 62:
    case 64:
    case 65:
    case 67:
    case 75:
    case 76:
    case 80: return 4;
  }
  return 0;
}

}  // namespace

Reader::Reader(Game& game, std::vector<Symbol> all, const unsigned char* code, int size) : game(game), symbols(std::move(all)), code(code), size(size) {
  hero = game.Find("HERO");
  other = game.Find("OTHER");
  self = game.Find("SELF");
  stateTalk = game.Find("ZS_TALK");
  static const struct {
    const char* name;
    External what;
  } known[] = {
    { "NPC_KNOWSINFO", E_KNOWS },
    { "NPC_ISINSTATE", E_STATE },
    { "NPC_HASITEMS", E_ITEMS },
    { "NPC_GETTRUEGUILD", E_GUILD },
    { "WLD_ISTIME", E_TIME },
    { "NPC_ISDEAD", E_DEAD },
    { "NPC_GETTALENTSKILL", E_TALENT },
    { "NPC_GETDISTTONPC", E_DISTANCE },
    { "NPC_GETDISTTOPLAYER", E_DISTANCE },
    { "NPC_REFUSETALK", E_REFUSE },
    { "WLD_GETDAY", E_DAY },
    { "LOG_SETTOPICSTATUS", E_STATUS },
    { "INFO_ADDCHOICE", E_CHOICE },
    // Archolos writes the state of a quest through the address of its variable
    { "_@", E_ADDRESS },
    { "MEM_WRITEINT", E_WRITE },
  };
  for (auto& k : known) {
    const int i = game.Find(k.name);
    if (i >= 0) externals[i] = k.what;
  }
  for (int i = 0; i < (int)symbols.size(); i++)
    if (IsFunction(i)) functions[symbols[i].address] = i;
}

bool Reader::IsFunction(int symbol) const {
  return symbol >= 0 && symbol < (int)symbols.size() && symbols[symbol].kind == Symbol::FUNCTION && !symbols[symbol].external && symbols[symbol].address >= 0;
}

void* Reader::PersonOf(const Run& run, int symbol) {
  if (symbol == hero || symbol == other) return game.Hero();
  if (symbol == self) return run.npc;
  return symbol >= 0 && symbol < (int)symbols.size() && symbols[symbol].kind == Symbol::PERSON ? game.Person(symbol) : nullptr;
}

Value Reader::Read(const Run& run, const Value& v) {
  if (v.kind != Value::VARIABLE) return v;
  const auto found = run.written.find({ v.number, v.index, v.of });
  if (found != run.written.end()) return found->second;
  const Symbol& s = symbols[v.number];
  if (s.kind == Symbol::PERSON) return { Value::PERSON, v.number };
  // a text is known by the constant that holds it
  if (s.kind == Symbol::TEXT) return v;
  if (s.kind != Symbol::NUMBER) return {};
  int n = 0;
  if (s.member) return v.of && game.Member(v.of, v.number, v.index, n) ? Number(n) : Value{};
  return v.index >= 0 && v.index < std::max(1, s.count) && game.Number(v.number, v.index, n) ? Number(n) : Value{};
}

Value Reader::Engine(Run& run, External what, const std::vector<Value>& a) {
  auto number = [&](size_t i, int& n) {
    const Value v = i < a.size() ? Read(run, a[i]) : Value{};
    n = v.number;
    // a person or an item stands for its number
    return v.kind == Value::NUMBER || v.kind == Value::PERSON;
  };
  auto ask = [&](Question q, bool withNumber) -> Value {
    const Value v = a.empty() ? Value{} : Read(run, a[0]);
    void* p = v.kind == Value::PERSON ? PersonOf(run, v.number) : nullptr;
    int n = 0, to = 0;
    if (!p || (withNumber && !number(1, n)) || !game.Ask(q, p, n, to)) return {};
    return Number(to);
  };
  int n = 0, to = 0;
  switch (what) {
    case E_KNOWS:
      if (!number(1, n)) return {};
      if (Told(n) || run.told.count(n)) return Number(1);
      run.asked.push_back(n);
      return Number(0);
    // the condition is asked while they talk
    case E_STATE: return number(1, n) && n == stateTalk ? Number(1) : Value{};
    case E_ITEMS: return ask(ASK_ITEMS, true);
    case E_GUILD: return ask(ASK_GUILD, false);
    // the hero can wait for the right hour
    case E_TIME: return Number(1);
    case E_DEAD: return ask(ASK_DEAD, false);
    case E_TALENT: return ask(ASK_TALENT, true);
    case E_DISTANCE: return Number(200);
    case E_REFUSE: return Number(0);
    case E_DAY: return game.Ask(ASK_DAY, nullptr, 0, to) ? Number(to) : Value{};
    default: return {};
  }
}

void Reader::Write(Run& run, const Value& to, const Value& what) {
  run.written[{ to.number, to.index, to.of }] = what;
  if (what.kind != Value::NUMBER || to.index) return;
  if (run.going && what.number == SUCCESS && run.going->jobs.count(to.number)) run.found = true;
  if (run.job == to.number && what.number == RUNNING) run.found = true;
}

Value Reader::Follow(Run& run, int function, std::vector<Value> stack, int depth) {
  if (!IsFunction(function) || depth > 6) return {};
  struct Count {
    Reader& r;
    Run& run;
    int from;
    ~Count() { r.done += run.steps - from; }
  } count{ *this, run, run.steps };
  int at = symbols[function].address;
  void* inUse = nullptr;
  auto pop = [&]() -> Value {
    if (stack.empty()) return {};
    const Value v = stack.back();
    stack.pop_back();
    return v;
  };
  while (at >= 0 && at < size && ++run.steps < run.most && !run.found) {
    const unsigned char op = code[at++];
    int v = 0, index = 0;
    if (const int extra = Extra(op)) {
      if (at + extra > size) return {};
      memcpy(&v, code + at, 4);
      if (extra == 5) index = code[at + 4];
      at += extra;
    }
    switch (op) {
      case 60: return stack.empty() ? Number(0) : Read(run, stack.back());
      case 64: stack.push_back(Number(v)); break;
      case 65:
      case 245:
      case 67: {
        if (v < 0 || v >= (int)symbols.size()) return {};
        Value x{ Value::VARIABLE, v, index };
        if (symbols[v].member) x.of = inUse;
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
      case 61:
      case 62: {
        int symbol = v;
        if (op == 61) {
          const auto found = functions.find(v);
          if (found == functions.end()) return {};
          symbol = found->second;
        }
        if (symbol < 0 || symbol >= (int)symbols.size()) return {};
        const Symbol& s = symbols[symbol];
        std::vector<Value> args(s.count);
        for (int i = s.count - 1; i >= 0; i--) args[i] = pop();
        const auto known = externals.find(symbol);
        if (known != externals.end() && known->second == E_ADDRESS) {
          // of the variable itself, not of what is in it
          stack.push_back(args.size() == 1 && args[0].kind == Value::VARIABLE ? Value{ Value::ADDRESS, args[0].number, args[0].index, args[0].of } : Value{});
          break;
        }
        for (Value& a : args) a = Read(run, a);
        if (s.returns) {
          if (op == 62) stack.push_back(known == externals.end() ? Value{} : Engine(run, known->second, args));
          else stack.push_back(Follow(run, symbol, args, depth + 1));
          break;
        }
        if (!run.effects) break;
        if (known != externals.end() && known->second == E_WRITE) {
          if (args.size() == 2 && args[0].kind == Value::ADDRESS) Write(run, args[0], args[1]);
          break;
        }
        if (op == 61) {
          Follow(run, symbol, args, depth + 1);
          break;
        }
        if (known == externals.end()) break;
        if (known->second == E_STATUS && run.going && args.size() == 2 && args[0].kind == Value::VARIABLE && args[1].kind == Value::NUMBER &&
            args[1].number == SUCCESS) {
          const char* title = game.Text(args[0].number, args[0].index);
          if (title && run.going->titles.count(title)) run.found = true;
        }
        // an answer that the player can choose
        if (known->second == E_CHOICE && run.answers && args.size() == 3 && args[2].kind == Value::NUMBER && IsFunction(args[2].number))
          Follow(run, args[2].number, {}, depth + 1);
        break;
      }
      case 30:
      case 31:
      case 32:
      case 33: {
        Value a = Read(run, pop());
        if (a.kind == Value::NUMBER) a.number = op == 31 ? -a.number : op == 32 ? !a.number : op == 33 ? ~a.number : a.number;
        else a = {};
        stack.push_back(a);
        break;
      }
      case 9:
      case 19:
      case 20:
      case 21:
      case 22:
      case 70:
      case 71:
      case 72:
      case 73:
      case 74: {
        const Value to = pop(), from = Read(run, pop());
        if (to.kind != Value::VARIABLE) break;
        const Value old = Read(run, to);
        Value now = from;
        if (op == 19 || op == 20)
          now = old.kind == Value::NUMBER && from.kind == Value::NUMBER ? Number(op == 19 ? old.number + from.number : old.number - from.number) : Value{};
        else if (op == 70) now = from.kind == Value::VARIABLE ? from : Value{};
        else if (op != 9 && op != 72 && op != 74) now = {};
        Write(run, to, now);
        break;
      }
      default: {
        if (op > 18 || op == 10) return {};
        const Value a = Read(run, pop()), b = Read(run, pop());
        const bool ka = a.kind == Value::NUMBER || a.kind == Value::PERSON, kb = b.kind == Value::NUMBER || b.kind == Value::PERSON;
        // one half can decide alone
        if (op == 12 && ((ka && !a.number) || (kb && !b.number))) {
          stack.push_back(Number(0));
          break;
        }
        if (op == 11 && ((ka && a.number) || (kb && b.number))) {
          stack.push_back(Number(1));
          break;
        }
        if (!ka || !kb) {
          stack.push_back({});
          break;
        }
        const int x = a.number, y = b.number;
        int z = 0;
        switch (op) {
          case 0: z = x + y; break;
          case 1: z = x - y; break;
          case 2: z = x * y; break;
          case 3:
            if (!y) return {};
            z = x / y;
            break;
          case 4:
            if (!y) return {};
            z = x % y;
            break;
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

void Reader::Dialogs(std::vector<Dialog> all) {
  dialogs = std::move(all);
  byInstance.clear();
  for (int i = 0; i < (int)dialogs.size(); i++) byInstance[dialogs[i].instance] = i;
}

void Reader::Job(int variable, const std::vector<int>& instances) {
  for (int i : instances) jobsOf[i].push_back(variable);
}

bool Reader::Told(int instance) {
  int to = 0;
  return game.Ask(ASK_TOLD, nullptr, instance, to) && to;
}

Value Reader::Condition(Run& run, const Dialog& d) {
  run.asked.clear();
  run.steps = 0;
  return d.conditions > 0 ? Follow(run, d.conditions, {}, 0) : Number(1);
}

// Whether the hero can come to a dialog at once, only by talking to this person: each dialog on the way has to be possible as well.
// Items, other people, chapters and guilds are what they are, so that a condition that wants more of them stays false.
// On success `run` is as if they had talked so far
bool Reader::LeadsTo(Run& run, const Dialog& d, std::vector<int>& way, int& tries) {
  if (--tries < 0) return false;
  const Value v = Condition(run, d);
  if (v.kind == Value::UNKNOWN) return false;
  if (v.number) return true;
  if (way.size() >= kWay) return false;
  const std::vector<int> wanted = run.asked;
  way.push_back(d.instance);
  for (int instance : wanted) {
    const auto found = byInstance.find(instance);
    // Somebody else has to say it, or it leads round in a circle
    if (found == byInstance.end() || dialogs[found->second].npc != d.npc || std::find(way.begin(), way.end(), instance) != way.end()) continue;
    const Dialog& before = dialogs[found->second];
    Run then = run;
    if (!LeadsTo(then, before, way, tries)) continue;
    // It is told, with what it does. Which answer the player gives is open, so nothing is taken from there
    then.told.insert(instance);
    then.effects = true;
    then.steps = 0;
    Follow(then, before.information, {}, 0);
    then.effects = false;
    // The others may still be missing. Or it must not have been told, and the next one is tried without it
    way.pop_back();
    const bool there = LeadsTo(then, d, way, tries);
    if (there) {
      run = std::move(then);
      return true;
    }
    way.push_back(d.instance);
  }
  way.pop_back();
  return false;
}

Begin Reader::LookAt(int dialog, void* npc, bool known, bool going) {
  const Dialog& d = dialogs[dialog];
  Begin out;
  const bool told = Told(d.instance);
  const auto jobs = jobsOf.find(d.instance);
  auto state = [&](int job) {
    int n = -1;
    return game.Number(job, 0, n) ? n : -1;
  };
  // Several people can begin a quest: the one who was talked to has given it. For a job its own state counts, not that of the quest above
  if (told) out.gave = jobs == jobsOf.end() ? going : std::any_of(jobs->second.begin(), jobs->second.end(), [&](int j) { return state(j) == RUNNING; });
  if (told && !d.permanent) return out;
  Run run{ npc };
  const Value v = Condition(run, d);
  out.unknown = v.kind == Value::UNKNOWN;
  out.ready = v.kind == Value::NUMBER && v.number;
  if (out.unknown) return out;
  std::vector<int> open;
  if (jobs != jobsOf.end())
    for (int j : jobs->second)
      if (state(j) == NOT_YET) open.push_back(j);
  if (known && open.empty()) return out;
  if (!out.ready) {
    std::vector<int> way;
    int tries = kTries;
    if (!LeadsTo(run, d, way, tries)) return out;
  }
  if (!known) {
    out.begins = true;
    return out;
  }
  // The quest above is in the journal: only when this talk, or an answer in it, really begins the job
  for (int j : open) {
    Run talk = run;
    talk.steps = 0;
    talk.most = 20000;
    talk.effects = talk.answers = true;
    talk.job = j;
    Follow(talk, d.information, {}, 0);
    if (talk.found) {
      out.begins = true;
      break;
    }
  }
  return out;
}

bool Reader::Ends(int dialog, void* npc, const Going& going, int& steps) {
  const Dialog& d = dialogs[dialog];
  steps += 5;
  if (!d.permanent && Told(d.instance)) return false;
  Run ask{ npc };
  const Value v = Condition(ask, d);
  steps += ask.steps;
  if (v.kind != Value::NUMBER || !v.number) return false;
  Run talk{ npc };
  talk.most = 20000;
  talk.effects = talk.answers = true;
  talk.going = &going;
  Follow(talk, d.information, {}, 0);
  steps += talk.steps;
  return talk.found;
}

std::vector<int> Reader::Closers(const std::unordered_set<int>& jobs) {
  // where each function begins, in the order of the code
  std::vector<std::pair<int, int>> begins(functions.begin(), functions.end());
  std::sort(begins.begin(), begins.end());
  std::unordered_map<int, std::vector<int>> callers;
  std::vector<int> todo;
  for (size_t i = 0; i < begins.size(); i++) {
    const int symbol = begins[i].second, end = i + 1 < begins.size() ? begins[i + 1].first : size;
    int last = -1;
    for (int at = begins[i].first; at >= 0 && at < end;) {
      const unsigned char op = code[at++];
      const int extra = Extra(op);
      int v = 0;
      if (extra) {
        if (at + extra > size) break;
        memcpy(&v, code + at, 4);
        at += extra;
      }
      if (op == 61) {
        const auto f = functions.find(v);
        if (f != functions.end()) callers[f->second].push_back(symbol);
      }
      // the function of an answer is given as its number
      if (op == 64 && IsFunction(v)) callers[v].push_back(symbol);
      if (op == 62) {
        const auto e = externals.find(v);
        if (e != externals.end() && e->second == E_STATUS) todo.push_back(symbol);
      }
      // the variable of a job is written
      if (op == 9 && jobs.count(last)) todo.push_back(symbol);
      last = op == 65 ? v : -1;
    }
  }
  std::unordered_set<int> closing;
  while (!todo.empty()) {
    const int f = todo.back();
    todo.pop_back();
    if (!closing.insert(f).second) continue;
    const auto from = callers.find(f);
    if (from != callers.end()) todo.insert(todo.end(), from->second.begin(), from->second.end());
  }
  std::vector<int> out;
  for (int i = 0; i < (int)dialogs.size(); i++)
    if (closing.count(dialogs[i].information)) out.push_back(i);
  return out;
}

}  // namespace Script
