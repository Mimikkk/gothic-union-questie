//! Makes the journals for the tests from the lists of quests: cargo run --example journals (in core/)
//! The texts are invented and say nothing about the story. The first 30 lines of each file are an early save, all of them a late one.
use questie_core::web;
use std::fmt::Write;

const EARLY: usize = 30;

fn main() {
    for game in ["g1", "g2", "archolos"] {
        let w = web(game, &[]);
        let mut order: Vec<usize> = (0..w.quests.len()).collect();
        order.sort_by_key(|&i| (w.quests[i].chapter.max(1), i));
        // Each quest gets one to five entries. The next ones begin before it is over, as in a real journal
        let mut lines: Vec<(usize, usize, String)> = vec![];
        for (n, &i) in order.iter().enumerate() {
            let count = 1 + n * 7 % 5;
            for k in 0..count {
                let state = match (k + 1 == count, n % 7) {
                    (false, _) | (true, 0 | 3) => "active",
                    (true, 5) => "fail",
                    _ => "done",
                };
                lines.push((n + k * 4, n, format!("{}|{state}|Zapis próbny {} z {count}: zażółć gęślą jaźń.", w.quests[i].code, k + 1)));
            }
        }
        lines.sort_by_key(|l| (l.0, l.1));
        let mut text = String::from("# Made by core/examples/journals.rs. code|state|entry\n");
        for (n, l) in lines.iter().enumerate() {
            if n % 25 == 10 {
                writeln!(text, "Notatki próbne {}|note|Ktoś uczy czegoś, numer {n}.", n % 3 + 1).unwrap();
            }
            writeln!(text, "{}", l.2).unwrap();
        }
        assert!(lines.len() > 2 * EARLY);
        std::fs::write(format!("../tests/journals/{game}.txt"), text).unwrap();
    }
    // What a journal can have at the edges: a quest of another mod, a long entry, the same entry in two topics, letters and signs of all kinds
    let mut t = String::from("# Made by core/examples/journals.rs. code|state|entry\n");
    writeln!(t, "Zadanie spoza skryptów|active|Pierwszy wpis.").unwrap();
    writeln!(t, "Zadanie spoza skryptów|done|Drugi wpis.").unwrap();
    writeln!(t, "Drugie obce zadanie|fail|ĄĆĘŁŃÓŚŹŻ ąćęłńóśźż „cudzysłów” – myślnik… 100% %s %d \\ / & < > \" '").unwrap();
    writeln!(t, "Długi wpis|active|{}", "Bardzo długie zdanie bez końca, ".repeat(60).trim_end_matches(", ")).unwrap();
    writeln!(t, "Długi wpis|active|{}", "x".repeat(300)).unwrap();
    // The game itself refuses the same entry twice in one topic, but two topics can share it
    writeln!(t, "To samo tutaj|active|Ten sam wpis.").unwrap();
    writeln!(t, "To samo gdzie indziej|done|Ten sam wpis.").unwrap();
    writeln!(t, "Bardzo długi tytuł zadania, który na pewno nie zmieści się w jednej linii żadnego okna|active|Krótko.").unwrap();
    writeln!(t, "Notatka|note|a|b|c").unwrap();
    for i in 0..40 {
        writeln!(t, "Wiele wpisów|active|Wpis numer {i}.").unwrap();
    }
    std::fs::write("../tests/journals/edge.txt", t).unwrap();
}
