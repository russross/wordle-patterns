mod cli;
use std::io::{self, BufRead, IsTerminal, Write};
use std::path::Path;
use wordle_patterns::tail::Mode;
use wordle_patterns::{
    Dictionary, GREEN, Hints, LetterScreen, PLACES, Pool, Word, openings, parse, select_pool, tail,
};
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
    let (guesses, targets, fallback) = select_pool(d, pool, guesses, answers);
    println!("{} ({} answers)", pool.name(), targets.len());
    if targets.is_empty() {
        println!("No short-list answers remain.");
        return;
    }
    if fallback {
        println!("Shortlist exhausted. Scoring long-list survivors.");
    }

    let mut search = tail::TailSearch::new(d, options.mode, options.effort)
        .with_scoring(options.metric, turns_played);
    let rows = match start {
        Some(guess) if turns_played == 0 => vec![search.start(guesses, targets, guess)],
        _ => search.suggestions_with_progress(guesses, targets, options.suggestions, |_| {}),
    };
    for result in rows {
        let word = std::str::from_utf8(&d.words()[result.guess]).unwrap();
        let marker = if d.is_short(result.guess) { "*" } else { " " };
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

fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Normal => "normal",
        Mode::Hard => "hard",
        Mode::Strict => "strict",
    }
}

fn run() -> Result<(), String> {
    let Some(mut options) = cli::options(std::env::args().skip(1))
        .map_err(|e| format!("{e}. Use --help for usage."))?
    else {
        println!("{}", cli::HELP);
        return Ok(());
    };
    let d = Dictionary::load();
    if options.web_openings {
        return openings::update(
            &d,
            Path::new("openings.json"),
            options.pool,
            (options.mode, options.metric),
            options.effort,
            options.suggestions,
            options.progress,
        );
    }
    let all: Vec<_> = (0..d.words().len()).collect();
    let mut history: Vec<Turn> = Vec::new();
    let mut start = options
        .start
        .as_deref()
        .map(|word| d.start_word(word))
        .transpose()?;
    let mut auto_suggest = start.is_some();
    println!(
        "Dictionaries: {} short, {} long.",
        d.short_count(),
        all.len()
    );
    println!(
        "Mode: {}, {}.",
        options.pool.name(),
        mode_name(options.mode)
    );
    println!("Scoring: {}.", options.metric.name());
    println!("Enter feedback (GREEN, .yellow, gray), or press Return to enable suggestions.");
    println!(
        "Commands: $short, $mixed, $long, $normal, $hard, $strict, $minlong, $maxshort, $minmean, $shortwins, $suggestions N, $effort N, $start WORD, $undo, $reset."
    );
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
                    mode_name(options.mode)
                );
            }
            "$normal" | "$hard" | "$strict" => {
                options.mode = match input {
                    "$normal" => Mode::Normal,
                    "$hard" => Mode::Hard,
                    _ => Mode::Strict,
                };
                println!(
                    "Mode: {}, {}.",
                    options.pool.name(),
                    mode_name(options.mode)
                );
            }
            "$minlong" | "$maxshort" | "$minmean" | "$shortwins" => {
                options.metric = tail::Metric::from_name(&input[1..]).unwrap();
                println!("Scoring: {}.", options.metric.name());
            }
            _ if matches!(
                input.split_whitespace().next(),
                Some("$effort" | "$suggestions")
            ) =>
            {
                let mut values = input.split_whitespace();
                let command = values.next().unwrap();
                let count = values.next().and_then(|value| value.parse().ok());
                if let (Some(count), None) = (count, values.next()) {
                    if command == "$effort" {
                        options.effort = count;
                        println!("Effort: {count}.");
                    } else {
                        options.suggestions = count;
                        println!("Suggestions: {count}.");
                    }
                } else {
                    println!("Usage: {command} N (positive integer)");
                    continue;
                }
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
                    "Unknown command. Use $short, $mixed, $long, $normal, $hard, $strict, $minlong, $maxshort, $minmean, $shortwins, $suggestions N, $effort N, $start WORD, $undo, or $reset."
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
                let Some(guess) = d.word_id(&word) else {
                    println!("Unknown word.");
                    continue;
                };
                // A recorded probe may be outside the suggestion pool. Its feedback
                // still has to leave a possible answer in the long dictionary.
                let prior = history.last();
                let screen = LetterScreen::new(word, pattern);
                let answers: Vec<_> = prior
                    .map_or(&all, |turn| &turn.answers)
                    .iter()
                    .copied()
                    .filter(|&w| d.matches_clue(screen, guess, pattern, w))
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
                    .filter(|&w| d.allows_guess(&hints, w))
                    .collect();
                let short_count = d.short_prefix(&answers).len();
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

        // Undo restores both snapshots; strict guesses match every recorded clue.
        if auto_suggest
            && history.len() < 6
            && history.last().is_none_or(|turn| turn.pattern != GREEN)
        {
            let answers = history.last().map_or(&all, |turn| &turn.answers);
            let guesses = match options.mode {
                Mode::Normal => &all,
                Mode::Hard => history.last().map_or(&all, |turn| &turn.hard_guesses),
                Mode::Strict => answers,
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
