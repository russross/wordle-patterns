mod cli;
mod openings;
mod tail;
use cli::Pool;
use std::cmp::Reverse;
use std::collections::HashMap;
use std::io::{self, BufRead, IsTerminal, Write};

type Word = [u8; 5];
const GREEN: u8 = 242;
const PLACES: [u8; 5] = [81, 27, 9, 3, 1];

struct Hints {
    greens: [u8; 5],
    yellows: Vec<u8>,
}

impl Hints {
    fn new(guess: Word, pattern: u8) -> Self {
        let mut greens = [0; 5];
        let mut yellows = Vec::new();
        for (i, place) in PLACES.into_iter().enumerate() {
            match pattern / place % 3 {
                2 => greens[i] = guess[i],
                1 => yellows.push(guess[i]),
                _ => {}
            }
        }
        Self { greens, yellows }
    }

    fn allows(&self, mut word: Word) -> bool {
        // Reserve the required greens before checking the remaining letter copies.
        for (letter, green) in word.iter_mut().zip(self.greens) {
            if green != 0 {
                if *letter != green {
                    return false;
                }
                *letter = 0;
            }
        }
        for yellow in &self.yellows {
            let Some(i) = word.iter().position(|letter| letter == yellow) else {
                return false;
            };
            word[i] = 0;
        }
        true
    }
}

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
    patterns: Option<Vec<u8>>,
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
        Self {
            words: long,
            short,
            patterns: None,
        }
    }

    fn start_word(&self, word: &str) -> Result<usize, String> {
        let lowercase = word.to_ascii_lowercase();
        let word: Word = lowercase
            .as_bytes()
            .try_into()
            .map_err(|_| "Start word must be five letters.".to_owned())?;
        if !word.iter().all(u8::is_ascii_lowercase) {
            return Err("Start word must be five letters.".into());
        }
        self.words
            .binary_search(&word)
            .map_err(|_| format!("Unknown start word '{lowercase}'."))
    }

    fn pattern(&self, guess: usize, answer: usize) -> u8 {
        self.patterns.as_ref().map_or_else(
            || feedback(self.words[guess], self.words[answer]),
            |matrix| matrix[guess * self.words.len() + answer],
        )
    }

    fn pattern_count(&self, guess: usize, answers: &[usize]) -> usize {
        let mut seen = [0u64; 4];
        let mut count = 0;
        if let Some(matrix) = &self.patterns {
            let width = self.words.len();
            let row = &matrix[guess * width..][..width];
            for &answer in answers {
                count += record_pattern(&mut seen, row[answer]);
            }
        } else {
            for &answer in answers {
                count += record_pattern(&mut seen, self.pattern(guess, answer));
            }
        }
        count
    }
}

fn record_pattern(seen: &mut [u64; 4], pattern: u8) -> usize {
    let slot = &mut seen[usize::from(pattern >> 6)];
    let bit = 1u64 << (pattern & 63);
    let new = usize::from(*slot & bit == 0);
    *slot |= bit;
    new
}

// Histories with the same candidate answers may still permit different probes.
type Memo = HashMap<(Vec<usize>, Vec<usize>), usize>;

struct Search<'a> {
    dictionary: &'a Dictionary,
    hard: bool,
    memo: Memo,
}

impl Search<'_> {
    fn branch_cost(&mut self, legal: &[usize], answers: &[usize], guess: usize) -> usize {
        let d = self.dictionary;
        // Every answer incurs the current guess. Only unsolved branches add future guesses.
        let mut cost = answers.len();
        let mut groups = HashMap::<u8, Vec<usize>>::new();
        for &answer in answers {
            let pattern = d.pattern(guess, answer);
            if pattern != GREEN {
                groups.entry(pattern).or_default().push(answer);
            }
        }

        for (pattern, group) in groups {
            let continuation = if group.len() == 1 {
                1
            } else if group.len() == 2 {
                3
            } else {
                // The branch answers match the full pattern. Its probes only need the hints.
                let next;
                let legal = if self.hard {
                    let hints = Hints::new(d.words[guess], pattern);
                    next = legal
                        .iter()
                        .copied()
                        .filter(|&w| hints.allows(d.words[w]))
                        .collect::<Vec<_>>();
                    &next
                } else {
                    legal
                };
                self.best_cost(legal, group)
            };
            cost += continuation;
        }
        cost
    }

    fn best_cost(&mut self, legal: &[usize], answers: Vec<usize>) -> usize {
        // Regular-mode guesses are fixed for this entire search.
        let key = (
            if self.hard {
                legal.to_vec()
            } else {
                Vec::new()
            },
            answers,
        );
        if let Some(&cost) = self.memo.get(&key) {
            return cost;
        }
        let answers = &key.1;
        let small = answers.len() <= 12;
        if small
            && answers
                .iter()
                .any(|&guess| self.dictionary.pattern_count(guess, answers) == answers.len())
        {
            return 2 * answers.len() - 1;
        }
        if answers.len() == 3 {
            return 6;
        }

        let mut maximum = 0;
        let mut guesses = Vec::new();
        for &guess in legal {
            let patterns = self.dictionary.pattern_count(guess, answers);
            if small && patterns == answers.len() {
                let cost = 2 * answers.len();
                self.memo.insert(key, cost);
                return cost;
            }
            if patterns > maximum {
                maximum = patterns;
                guesses.clear();
            }
            if patterns == maximum {
                guesses.push(guess);
            }
        }

        // A perfect split needs one more turn per answer except a direct hit.
        let best = if maximum == answers.len() {
            let hit = guesses.iter().any(|g| answers.binary_search(g).is_ok());
            2 * answers.len() - usize::from(hit)
        } else if maximum + 1 == answers.len() {
            // The only multi-answer bucket is a pair, which takes exactly three guesses in total.
            let hit = guesses.iter().any(|g| answers.binary_search(g).is_ok());
            2 * answers.len() + 1 - usize::from(hit)
        } else {
            guesses
                .into_iter()
                .map(|guess| self.branch_cost(legal, answers, guess))
                .min()
                .unwrap()
        };
        self.memo.insert(key, best);
        best
    }
}

struct Suggestion {
    guess: usize,
    patterns: usize,
    total: usize,
}

impl Search<'_> {
    fn ranked(&mut self, legal: &[usize], answers: &[usize], limit: usize) -> Vec<Suggestion> {
        let mut candidates: Vec<_> = legal
            .iter()
            .map(|&guess| (guess, self.dictionary.pattern_count(guess, answers)))
            .collect();
        // Score the whole boundary tie before choosing the last displayed word.
        let cutoff = if limit < candidates.len() {
            candidates
                .select_nth_unstable_by_key(limit - 1, |&(_, patterns)| Reverse(patterns))
                .1
                .1
        } else {
            0
        };
        let mut rows: Vec<_> = candidates
            .into_iter()
            .filter(|&(_, patterns)| patterns >= cutoff)
            .map(|(guess, patterns)| Suggestion {
                guess,
                patterns,
                total: if patterns == answers.len() || patterns + 1 == answers.len() {
                    let hit = usize::from(answers.binary_search(&guess).is_ok());
                    2 * answers.len() + (answers.len() - patterns) - hit
                } else {
                    self.branch_cost(legal, answers, guess)
                },
            })
            .collect();
        let key = |row: &Suggestion| (Reverse(row.patterns), row.total, row.guess);
        if limit < rows.len() {
            rows.select_nth_unstable_by_key(limit, key);
            rows.truncate(limit);
        }
        rows.sort_unstable_by_key(key);
        rows
    }
}

struct Turn {
    row: String,
    pattern: u8,
    answers: Vec<usize>,
    hard_guesses: Vec<usize>,
    short_count: usize,
}

fn show_history(history: &[Turn]) {
    if !history.is_empty() {
        println!("Turn  Guess        Short   Long");
    }
    for (index, turn) in history.iter().enumerate() {
        println!(
            "{:>4}  {}  {:>5}  {:>5}",
            index + 1,
            turn.row,
            turn.short_count,
            turn.answers.len()
        );
    }
}

fn show_suggestions(
    d: &Dictionary,
    options: &cli::Options,
    guesses: &[usize],
    answers: &[usize],
    turns_played: usize,
    start: Option<usize>,
) {
    let pool = options.pool;
    let short: Vec<_> = answers.iter().copied().filter(|&w| d.short[w]).collect();
    let targets = match pool {
        Pool::Long => answers,
        Pool::Mixed if short.is_empty() => answers,
        _ => &short,
    };
    println!("{} ({} answers)", pool.name(), targets.len());
    if targets.is_empty() {
        println!("No short-list answers remain.");
        return;
    }
    if pool == Pool::Mixed && short.is_empty() {
        println!("Shortlist exhausted. Scoring long-list survivors.");
    }

    let short_guesses;
    let guesses = if pool == Pool::Short {
        short_guesses = guesses
            .iter()
            .copied()
            .filter(|&w| d.short[w])
            .collect::<Vec<_>>();
        &short_guesses
    } else {
        guesses
    };
    let mut search = tail::TailSearch::new(d, options.hard, options.tail);
    let rows = match start {
        Some(guess) if turns_played == 0 => vec![search.start(guesses, targets, guess)],
        _ => search.suggestions(guesses, targets),
    };
    for result in rows {
        let word = std::str::from_utf8(&d.words[result.guess]).unwrap();
        let marker = if d.short[result.guess] { "*" } else { " " };
        let total: usize = result
            .counts
            .iter()
            .enumerate()
            .map(|(i, count)| (i + 1) * count)
            .sum();
        let mean = total as f64 / targets.len() as f64 + turns_played as f64;
        let distribution = result
            .counts
            .iter()
            .enumerate()
            .map(|(i, count)| format!("{}={count}", i + 1 + turns_played))
            .collect::<Vec<_>>()
            .join(" ");
        println!("{marker}{word}  {mean:.3} mean total turns  {distribution}");
    }
}

fn render_row(line: &str, word: Word, pattern: u8) -> String {
    if !io::stdout().is_terminal() {
        return format!("{:<10}", line.trim_end());
    }
    let mut colored = String::new();
    for (letter, place) in word.into_iter().zip(PLACES) {
        let color = ["90", "33", "32"][(pattern / place % 3) as usize];
        colored.push_str(&format!("\x1b[{color}m{}\x1b[0m", char::from(letter)));
    }
    format!("{colored}     ")
}

fn mode_name(hard: bool) -> &'static str {
    if hard { "hard" } else { "regular" }
}

fn run() -> Result<(), String> {
    let Some(mut options) = cli::options(std::env::args().skip(1))
        .map_err(|e| format!("{e}. Use --help for usage."))?
    else {
        println!("{}", cli::HELP);
        return Ok(());
    };
    let mut d = Dictionary::load();
    if options.web_openings {
        return openings::write(&mut d, options.tail, io::stdout().lock())
            .map_err(|e| e.to_string());
    }
    let all: Vec<_> = (0..d.words.len()).collect();
    let mut history: Vec<Turn> = Vec::new();
    let mut start = options
        .start
        .as_deref()
        .map(|word| d.start_word(word))
        .transpose()?;
    let mut auto_suggest = start.is_some();
    println!(
        "Dictionaries: {} short, {} long.",
        d.short.iter().filter(|&&short| short).count(),
        all.len()
    );
    println!(
        "Mode: {}, {}.",
        options.pool.name(),
        mode_name(options.hard)
    );
    println!("Enter feedback (GREEN, .yellow, gray), or press Return to enable suggestions.");
    println!("Commands: $short, $long, $mixed, $hard (toggle), $start WORD, $undo, $reset.");
    if start.is_some() {
        show_suggestions(&d, &options, &all, &all, 0, start);
    }

    let stdin = io::stdin();
    let mut lines = stdin.lock().lines();
    loop {
        let solved = history.last().is_some_and(|turn| turn.pattern == GREEN);
        let finished = solved || history.len() == 6;
        if finished {
            print!("finished> ");
        } else {
            print!("guess {}> ", history.len() + 1);
        }
        io::stdout().flush().map_err(|e| e.to_string())?;
        let Some(line) = lines.next() else { break };
        let line = line.map_err(|e| e.to_string())?;
        let input = line.trim();
        match input {
            "" => auto_suggest = true,
            "$short" | "$long" | "$mixed" => {
                let pool = match input {
                    "$short" => Pool::Short,
                    "$long" => Pool::Long,
                    _ => Pool::Mixed,
                };
                if options.pool == pool {
                    continue;
                }
                options.pool = pool;
                println!(
                    "Mode: {}, {}.",
                    options.pool.name(),
                    mode_name(options.hard)
                );
            }
            "$hard" => {
                options.hard = !options.hard;
                println!(
                    "Mode: {}, {}.",
                    options.pool.name(),
                    mode_name(options.hard)
                );
            }
            "$undo" => {
                if history.pop().is_none() {
                    println!("No guess to undo.");
                    continue;
                }
                show_history(&history);
            }
            "$reset" => {
                history.clear();
                start = None;
                println!("Board reset.");
            }
            _ if input.split_whitespace().next() == Some("$start") => {
                if !history.is_empty() {
                    println!("Use $start on an empty board.");
                    continue;
                }
                let mut words = input.split_whitespace().skip(1);
                let Some(word) = words.next().filter(|_| words.next().is_none()) else {
                    println!("Usage: $start WORD");
                    continue;
                };
                match d.start_word(word) {
                    Ok(guess) => start = Some(guess),
                    Err(error) => {
                        println!("{error}");
                        continue;
                    }
                }
                auto_suggest = true;
            }
            _ if input.starts_with('$') => {
                println!(
                    "Unknown command. Use $short, $long, $mixed, $hard, $start WORD, $undo, or $reset."
                );
                continue;
            }
            _ if finished => {
                println!("Use $undo or $reset to continue.");
                continue;
            }
            _ => {
                let Some((word, pattern)) = parse(&line) else {
                    println!("Invalid row. Example: aR.isE");
                    continue;
                };
                if d.words.binary_search(&word).is_err() {
                    println!("Unknown word.");
                    continue;
                }
                // A recorded probe may be outside the suggestion pool. Its feedback
                // still has to leave a possible answer in the long dictionary.
                let prior = history.last();
                let answers: Vec<_> = prior
                    .map_or(&all, |turn| &turn.answers)
                    .iter()
                    .copied()
                    .filter(|&w| feedback(word, d.words[w]) == pattern)
                    .collect();
                if answers.is_empty() {
                    println!("Feedback leaves no possible word. Re-enter this row.");
                    continue;
                }
                let hints = Hints::new(word, pattern);
                let hard_guesses = prior
                    .map_or(&all, |turn| &turn.hard_guesses)
                    .iter()
                    .copied()
                    .filter(|&w| hints.allows(d.words[w]))
                    .collect();
                let short_count = answers.iter().filter(|&&w| d.short[w]).count();
                start = None;
                history.push(Turn {
                    row: render_row(&line, word, pattern),
                    pattern,
                    answers,
                    hard_guesses,
                    short_count,
                });
                show_history(&history);
                if pattern == GREEN {
                    println!("Solved in {}.", history.len());
                    continue;
                }
                if history.len() == 6 {
                    println!("Six turns used.");
                    continue;
                }
            }
        }

        // Undo restores both snapshots. Regular mode always uses the original guess list.
        if auto_suggest
            && history.len() < 6
            && history.last().is_none_or(|turn| turn.pattern != GREEN)
        {
            let answers = history.last().map_or(&all, |turn| &turn.answers);
            let guesses = if options.hard {
                history.last().map_or(&all, |turn| &turn.hard_guesses)
            } else {
                &all
            };
            show_suggestions(&d, &options, guesses, answers, history.len(), start);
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
    fn hard_hints_allow_gray_letters_and_previously_yellow_slots() {
        let hints = Hints::new(*b"slate", feedback(*b"slate", *b"crane"));
        assert!(hints.allows(*b"scale"));
        assert!(!hints.allows(*b"steel"));

        let hints = Hints::new(*b"eerie", feedback(*b"eerie", *b"serve"));
        assert!(hints.allows(*b"eerie"));
        assert!(!hints.allows(*b"carve"));
    }

    #[test]
    fn restricted_dp_totals_guesses_across_all_answers() {
        // Every legal guess can peel only its own answer from this family.
        let d = Dictionary {
            words: words("light\nmight\nnight\nright\nsight"),
            short: vec![true; 5],
            patterns: None,
        };
        let ids = [0, 1, 2, 3, 4];
        let mut search = Search {
            dictionary: &d,
            hard: true,
            memo: Memo::new(),
        };
        let rows = search.ranked(&ids, &ids, ids.len());
        assert_eq!(rows.len(), 5);
        assert!(rows.iter().all(|row| row.total == 15 && row.patterns == 2));
    }
}
