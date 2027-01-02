// Follows the byte code of dialogs without running it, and says who has something for the hero. Nothing in here needs the engine, so that
// all of it can be checked with the scripts of a game alone (tests/check-marks.cpp).
#pragma once
#include <map>
#include <string>
#include <tuple>
#include <unordered_map>
#include <unordered_set>
#include <vector>

namespace Script {

struct Symbol {
  enum Kind : unsigned char { OTHER, NUMBER, TEXT, PERSON, FUNCTION } kind = OTHER;
  // a member of a class; a function of the engine; one that gives something back
  bool member = false, external = false, returns = false;
  // elements of an array, for functions the number of parameters
  int count = 0;
  // where the code of a function begins, -1 = it has none
  int address = -1;
};

enum Question { ASK_TOLD, ASK_ITEMS, ASK_GUILD, ASK_DEAD, ASK_TALENT, ASK_DAY };

// What has to be known about the game. Everything is only read
struct Game {
  virtual ~Game() = default;
  virtual int Find(const char* name) = 0;
  virtual bool Number(int symbol, int index, int& to) = 0;
  virtual const char* Text(int symbol, int index) = 0;
  // people of this world, nullptr = not here
  virtual void* Hero() = 0;
  virtual void* Person(int symbol) = 0;
  virtual bool Member(void* person, int symbol, int index, int& to) = 0;
  virtual bool Ask(Question what, void* person, int n, int& to) = 0;
};

struct Dialog {
  int instance, npc, conditions, information;
  bool permanent;
};

struct Value {
  enum Kind { UNKNOWN, NUMBER, VARIABLE, PERSON, ADDRESS } kind = UNKNOWN;
  int number = 0;
  // the element of an array, and whose member it is
  int index = 0;
  void* of = nullptr;
};

// states of a quest and of a job in the scripts
enum { NOT_YET = 0, RUNNING = 1, SUCCESS = 2 };

struct Going {
  // titles of the quests, variables of the jobs
  std::unordered_set<std::string> titles;
  std::unordered_set<int> jobs;
  bool empty() const { return titles.empty() && jobs.empty(); }
};

// One look at somebody. What would be written stays in here
struct Run {
  void* npc;
  int steps = 0, most = 4000;
  std::map<std::tuple<int, int, void*>, Value> written;
  // dialogs that are taken for told, and those that a condition wanted to have been told
  std::unordered_set<int> told;
  std::vector<int> asked;
  // what is said is followed as well: with what it does, and with the answers of the player
  bool effects = false, answers = false;
  // stops as soon as one of these is a success, or this variable gets running
  const Going* going = nullptr;
  int job = -1;
  bool found = false;
};

struct Begin {
  bool ready = false, unknown = false, begins = false, gave = false;
};

class Reader {
public:
  Reader(Game& game, std::vector<Symbol> symbols, const unsigned char* code, int size);

  // again after every load
  void Dialogs(std::vector<Dialog> all);
  const std::vector<Dialog>& Dialogs() const { return dialogs; }
  // a job below a quest: its variable and the dialogs that begin it
  void Job(int variable, const std::vector<int>& instances);
  void ForgetJobs() { jobsOf.clear(); }

  // a dialog that begins a quest or a job. `known`, `going`: what the journal says about the quest, for a job alone true and false
  Begin LookAt(int dialog, void* npc, bool known, bool going);
  // whether a quest or a job can be finished with it now. Adds what it has cost
  bool Ends(int dialog, void* npc, const Going& going, int& steps);
  // dialogs that can end something at all, by what they call
  std::vector<int> Closers(const std::unordered_set<int>& jobs);

  // operations that were followed so far, so that the work can be cut into parts
  long long done = 0;

private:
  enum External { E_KNOWS, E_STATE, E_ITEMS, E_GUILD, E_TIME, E_DEAD, E_TALENT, E_DISTANCE, E_REFUSE, E_DAY, E_STATUS, E_CHOICE, E_ADDRESS, E_WRITE };
  bool IsFunction(int symbol) const;
  void* PersonOf(const Run& run, int symbol);
  Value Read(const Run& run, const Value& v);
  Value Engine(Run& run, External what, const std::vector<Value>& a);
  void Write(Run& run, const Value& to, const Value& what);
  Value Follow(Run& run, int function, std::vector<Value> stack, int depth);
  bool Told(int instance);
  Value Condition(Run& run, const Dialog& d);
  bool LeadsTo(Run& run, const Dialog& d, std::vector<int>& way, int& tries);

  Game& game;
  std::vector<Symbol> symbols;
  const unsigned char* code;
  int size, hero, other, self, stateTalk;
  std::unordered_map<int, External> externals;
  // functions by their place in the code
  std::unordered_map<int, int> functions;
  std::vector<Dialog> dialogs;
  std::unordered_map<int, int> byInstance;
  std::unordered_map<int, std::vector<int>> jobsOf;
};

}
