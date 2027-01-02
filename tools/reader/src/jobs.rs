//! Jobs that are no quest of their own: several can hide behind one topic, as those for the way into the Old Camp.
//! The scripts keep the state of each in a variable. One counts as a job when
//!
//! - a dialog sets the variable to LOG_RUNNING, and another place in a dialog sets it to LOG_SUCCESS,
//! - the dialog that starts it writes into the journal, under a quest. Without that the player could not look it up,
//! - it does not simply go together with a whole quest: that one has its topic.
use crate::dat::*;
use crate::fast::*;
use crate::model::*;
use std::collections::{BTreeMap, BTreeSet};

/// They look like jobs, but nobody gives them. All others were looked at one by one.
const NOT_JOBS: &[&str] = &[
    // The hero lures him away from his chest
    "AARON_LOCK",
    // A ritual goes on
    "RITUALRINGRUNS",
    // Biff follows the hero
    "BIFF_FOLLOWSTHROUGHPASS",
    // Only the advice to say so at the gate
    "MIS_ADDON_LESTER_PICKFORCONSTANTINO",
];

pub struct Job {
    pub var: usize,
    /// The dialogs that start it
    pub dialogs: Vec<usize>,
}

pub fn jobs(m: &Model) -> Vec<Job> {
    let d = &m.d;
    let (mut running, mut won) = (BTreeMap::<usize, BTreeSet<usize>>::new(), BTreeMap::<usize, BTreeSet<usize>>::new());
    for f in (0..d.sym.len()).filter(|&f| !m.cheat[f]) {
        let o = m.body(f);
        for k in 2..o.len() {
            // variable = LOG_RUNNING, in Archolos LOG_SETSTATUS(_@(variable), topic, LOG_RUNNING)
            let (var, value) = if o[k].t == op::ASSIGN {
                (o[k - 1], o[k - 2])
            } else if k > 3 && d.callee(o[k]) == "LOG_SETSTATUS" {
                (o[k - 4], o[k - 1])
            } else {
                continue;
            };
            // Not a local variable, and not a member of a person
            if var.t != op::PUSH_VAR || value.t != op::PUSH_VAR || d.name(var.v).contains('.') {
                continue;
            }
            let to = match d.name(value.v) {
                "LOG_RUNNING" => &mut running,
                "LOG_SUCCESS" => &mut won,
                _ => continue,
            };
            to.entry(var.v as usize).or_default().extend(m.dialogs_of(f));
        }
    }
    let journal: Set<usize> = m.quests.iter().flat_map(|q| &q.events).filter(|e| e.kind != Kind::End).map(|e| e.f).collect();
    let writes = |dialog: usize| {
        let (mut seen, mut todo) = (Set::default(), vec![m.info[&dialog]]);
        while let Some(f) = todo.pop() {
            if journal.contains(&f) {
                return true;
            }
            if seen.insert(f) {
                todo.extend(m.calls[f].iter().map(|c| c.1));
            }
        }
        false
    };
    let whole: Vec<BTreeSet<usize>> =
        m.quests.iter().map(|q| q.events.iter().filter(|e| e.kind == Kind::Create).flat_map(|e| m.dialogs_of(e.f)).collect()).collect();
    running
        .into_iter()
        .filter(|(v, from)| !from.is_empty() && won.get(v).is_some_and(|w| !w.is_empty()))
        .filter(|(v, from)| !NOT_JOBS.contains(&d.sym[*v].name.as_str()) && !whole.contains(from) && from.iter().any(|&i| writes(i)))
        .map(|(var, from)| Job { var, dialogs: from.into_iter().collect() })
        .collect()
}
