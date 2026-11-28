mod cli;
use cli::Pool;
use std::cmp::Reverse;
use std::collections::HashMap;
use std::io::{self, BufRead, IsTerminal, Write};

type Word = [u8; 5];
const SUGGESTION_LIMIT: usize = 20;
const GREEN: u8 = 242;

fn feedback(guess: Word, mut answer: Word) -> u8 {
    let mut tiles = [0; 5];
    for i in 0..5 {
        if guess[i] == answer[i] {
            tiles[i] = 2;
            answer[i] = 0;
        }
    }
    // Greens consume their copies first. Award yellows in reading order.
    for i in 0..5 {
        if tiles[i] == 0
            && let Some(j) = answer.iter().position(|&c| c == guess[i])
        {
            tiles[i] = 1;
            answer[j] = 0;
        }
    }
    tiles.iter().fold(0, |p, t| p * 3 + t)
}

fn parse(row: &str) -> Option<(Word, u8)> {
    let mut input = row.trim_end().bytes();
    let mut word = [0; 5];
    let mut pattern = 0;
    for letter in &mut word {
        let c = input.next()?;
        let (value, tile) = match c {
            b'.' | b' ' => {
                let yellow = input.next()?;
                if !yellow.is_ascii_lowercase() {
                    return None;
                }
                (yellow, 1)
            }
            b'A'..=b'Z' => (c.to_ascii_lowercase(), 2),
            b'a'..=b'z' => (c, 0),
            _ => return None,
        };
        *letter = value;
        pattern = pattern * 3 + tile;
    }
    input.next().is_none().then_some((word, pattern))
}

struct Dictionary {
    words: Vec<Word>,
    short: Vec<bool>,
}

fn words(data: &str) -> Vec<Word> {
    data.lines()
        .map(|s| {
            s.as_bytes()
                .try_into()
                .expect("five-letter dictionary entry")
        })
        .collect()
}

impl Dictionary {
    fn load() -> Self {
        let mut long = words(include_str!("../words.txt"));
        long.sort_unstable();
        let mut short = vec![false; long.len()];
        for word in words(include_str!("../short.txt")) {
            short[long.binary_search(&word).expect("short word in dictionary")] = true;
        }
        Self { words: long, short }
    }

    fn pattern(&self, guess: usize, answer: usize) -> u8 {
        feedback(self.words[guess], self.words[answer])
    }

    fn pattern_count(&self, guess: usize, answers: &[usize]) -> usize {
        let mut seen = [false; 243];
        for &answer in answers {
            seen[self.pattern(guess, answer) as usize] = true;
        }
        seen.into_iter().filter(|&present| present).count()
    }

    fn maximum_patterns(&self, legal: &[usize], answers: &[usize]) -> (usize, Vec<usize>) {
        let mut best = 0;
        let mut guesses = Vec::new();
        for &guess in legal {
            let count = self.pattern_count(guess, answers);
            if count > best {
                best = count;
                guesses.clear();
            }
            if count == best {
                guesses.push(guess);
            }
        }
        (best, guesses)
    }
}

// Histories with the same candidate answers may still permit different probes.
type Memo = HashMap<(Vec<usize>, Vec<usize>), usize>;

fn branch_cost(
    d: &Dictionary,
    legal: &[usize],
    answers: &[usize],
    guess: usize,
    memo: &mut Memo,
) -> usize {
    // Every answer incurs the current guess. Only unsolved branches add future guesses.
    let mut cost = answers.len();
    let mut groups = HashMap::<u8, Vec<usize>>::new();
    for &a in answers {
        let p = d.pattern(guess, a);
        if p != GREEN {
            groups.entry(p).or_default().push(a);
        }
    }
    for (p, group) in groups {
        if group.len() == 1 {
            cost += 1;
            continue;
        }
        // Legal probes also depend on the full history, even for identical answer sets.
        let next: Vec<_> = legal
            .iter()
            .copied()
            .filter(|&w| d.pattern(guess, w) == p)
            .collect();
        cost += best_cost(d, next, group, memo);
    }
    cost
}

fn best_cost(d: &Dictionary, legal: Vec<usize>, answers: Vec<usize>, memo: &mut Memo) -> usize {
    let key = (legal, answers);
    if let Some(&cost) = memo.get(&key) {
        return cost;
    }
    let (legal, answers) = &key;
    let (patterns, guesses) = d.maximum_patterns(legal, answers);
    // A perfect split costs one final guess per answer except a direct hit.
    let best = if patterns == answers.len() {
        let hits = guesses.iter().any(|g| answers.binary_search(g).is_ok());
        2 * answers.len() - usize::from(hits)
    } else {
        guesses
            .into_iter()
            .map(|g| branch_cost(d, legal, answers, g, memo))
            .min()
            .unwrap()
    };
    memo.insert(key, best);
    best
}

struct Suggestion {
    guess: usize,
    patterns: usize,
    total: usize,
}

fn suggest(d: &Dictionary, legal: &[usize], answers: &[usize]) -> Vec<Suggestion> {
    let mut candidates: Vec<_> = legal
        .iter()
        .map(|&guess| (d.pattern_count(guess, answers), guess))
        .collect();
    candidates.sort_unstable_by_key(|&(patterns, _)| Reverse(patterns));

    // Score the whole boundary tie before choosing the last displayed word.
    let cutoff = candidates
        .get(SUGGESTION_LIMIT - 1)
        .map_or(0, |entry| entry.0);
    let mut memo = Memo::new();
    let mut rows: Vec<_> = candidates
        .into_iter()
        .take_while(|&(patterns, _)| patterns >= cutoff)
        .map(|(patterns, guess)| Suggestion {
            guess,
            patterns,
            total: branch_cost(d, legal, answers, guess, &mut memo),
        })
        .collect();
    rows.sort_by_key(|r| (Reverse(r.patterns), r.total, r.guess));
    rows.truncate(SUGGESTION_LIMIT);
    rows
}

struct Report {
    pool: Pool,
    answers: usize,
    fallback: bool,
    rows: Vec<Suggestion>,
}

fn run() -> Result<(), String> {
    let Some(options) = cli::options(std::env::args().skip(1))
        .map_err(|e| format!("{e}. Use --help for usage."))?
    else {
        println!("{}", cli::HELP);
        return Ok(());
    };
    let d = Dictionary::load();
    let mut legal: Vec<_> = (0..d.words.len()).collect();
    let mut history = Vec::new();
    let mut reports = Vec::new();
    let mut auto_suggest = false;
    println!(
        "Enter a row (GREEN, .yellow, gray), or press Return to start automatic suggestions. * = shortlist."
    );
    let stdin = io::stdin();
    let mut lines = stdin.lock().lines();
    loop {
        print!("guess {}> ", history.len() + 1);
        io::stdout().flush().map_err(|e| e.to_string())?;
        let Some(line) = lines.next() else { break };
        let line = line.map_err(|e| e.to_string())?;
        if !line.trim().is_empty() {
            let Some((word, p)) = parse(&line) else {
                println!("Invalid row. Example: aR.isE");
                continue;
            };
            let Ok(g) = d.words.binary_search(&word) else {
                println!("Unknown word.");
                continue;
            };
            if options.pools == [Pool::Short] && !d.short[g] {
                println!("Guess is outside the short dictionary.");
                continue;
            }
            if legal.binary_search(&g).is_err() {
                println!("Guess conflicts with earlier feedback.");
                continue;
            }
            let next: Vec<_> = legal
                .iter()
                .copied()
                .filter(|&w| d.pattern(g, w) == p)
                .collect();
            if next.is_empty() {
                println!("Feedback leaves no possible word. Re-enter this row.");
                continue;
            }
            legal = next;
            let rendered = if io::stdout().is_terminal() {
                let mut colored = String::new();
                for (letter, place) in word.iter().zip([81, 27, 9, 3, 1]) {
                    let color = ["90", "33", "32"][(p / place % 3) as usize];
                    colored.push_str(&format!("\x1b[{color}m{}\x1b[0m", char::from(*letter)));
                }
                format!("{colored}     ")
            } else {
                format!("{:<10}", line.trim_end())
            };
            let short_count = legal.iter().filter(|&&w| d.short[w]).count();
            history.push((rendered, short_count, legal.len()));
            println!("Turn  Guess        Short   Long");
            for (index, (guess, short, long)) in history.iter().enumerate() {
                println!("{:>4}  {guess}  {short:>5}  {long:>5}", index + 1);
            }
            if p == GREEN {
                println!("Solved in {}.", history.len());
                break;
            }
            if history.len() == 6 {
                println!("Six turns used.");
                break;
            }
            if !auto_suggest {
                continue;
            }
            reports.clear();
        } else {
            auto_suggest = true;
        }
        // Filter once per board so every comparison uses the same observations.
        if reports.is_empty() {
            let short: Vec<_> = legal.iter().copied().filter(|&w| d.short[w]).collect();
            for &pool in options.pools {
                let guesses = if pool == Pool::Short { &short } else { &legal };
                let fallback = pool == Pool::Mixed && short.is_empty();
                let answers = if pool == Pool::Long || fallback {
                    &legal
                } else {
                    &short
                };
                let rows = if answers.is_empty() {
                    Vec::new()
                } else {
                    suggest(&d, guesses, answers)
                };
                reports.push(Report {
                    pool,
                    answers: answers.len(),
                    fallback,
                    rows,
                });
            }
        }
        for report in &reports {
            println!("{} ({} answers)", report.pool.name(), report.answers);
            if report.answers == 0 {
                println!("No short-list answers remain.");
                continue;
            }
            if report.fallback {
                println!("Shortlist exhausted. Scoring long-list survivors.")
            }
            for r in &report.rows {
                println!(
                    "{}{}  {} patterns  {:.3} mean guesses to solve",
                    if d.short[r.guess] { "*" } else { " " },
                    std::str::from_utf8(&d.words[r.guess]).unwrap(),
                    r.patterns,
                    r.total as f64 / report.answers as f64
                );
            }
        }
    }
    Ok(())
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_letters_reserve_greens_and_award_leftmost_yellow() {
        let (guess, pattern) = parse(".allee").unwrap();
        assert_eq!(feedback(guess, *b"cigar"), pattern);
        assert_eq!(feedback(*b"sheep", *b"wheel"), parse("sHEEp").unwrap().1);
        assert_eq!(feedback(*b"esses", *b"cress"), parse(".e.sseS").unwrap().1);
    }

    #[test]
    fn restricted_dp_totals_guesses_across_all_answers() {
        // Every legal guess can peel only its own answer from this family.
        let d = Dictionary {
            words: words("light\nmight\nnight\nright\nsight"),
            short: vec![true; 5],
        };
        let ids = [0, 1, 2, 3, 4];
        let rows = suggest(&d, &ids, &ids);
        assert_eq!(rows.len(), 5);
        assert!(rows.iter().all(|r| r.total == 15 && r.patterns == 2));
    }
}
