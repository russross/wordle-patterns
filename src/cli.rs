use std::num::NonZeroUsize;
use wordle_patterns::{
    Pool,
    tail::{Metric, Mode},
};

pub const HELP: &str = "\
Usage: wordle-patterns [--short | --mixed | --long] [--normal | --hard | --strict] [--minlong | --maxshort | --minmean | --shortwins] [--suggestions N] [--effort N] [--start WORD]
       wordle-patterns --web-openings [--short | --mixed | --long] [--normal | --hard | --strict] [--minlong | --maxshort | --minmean | --shortwins] [--suggestions N] [--effort N] [--progress]

Dictionary choices:
  mixed     Long-list guesses scored against short-list answers (default).
            If feedback exhausts the shortlist, score the surviving long list.
  short     Short-list guesses and answers only.
  long      Long-list guesses and answers. A * still marks short-list words.
  Use --short, --mixed, or --long to select a dictionary.
  --normal, --hard (default), and --strict select the guessing rules.

Scoring:
  --suggestions N  Score up to N guesses for the current board (default 10).
  --effort N  Try up to N heuristic-ranked continuations per board (default 12).
  --minlong     Minimize long games.
  --maxshort    Maximize short games.
  --minmean     Minimize average game length.
  --shortwins   Minimize games lasting seven or more turns, then maximize short games (default).
            Use --effort 1 to follow the top heuristic guess at each step.
  Rank by most feedback buckets, then smallest sum of
  squared bucket sizes excluding all-green outcomes. Prefer short-list words,
  then alphabetical order within each list.
  --web-openings  Update openings.json for the selected dictionary, rules and metric.
                  Effort and suggestions both default to 32 in this mode.
  --progress  Show search progress on stderr (only with --web-openings).
  --start WORD  Show the opening histogram for WORD without recording a guess.
  Scoring includes continuations beyond turn six.

Play:
  Enter five letters with feedback: uppercase green, .lowercase yellow,
  lowercase gray (example: aR.isE). Press Return once to show suggestions now
  and after each subsequent valid row.
  History shows the short and long counts after each guess.
  Commands: $short, $mixed, $long, $normal, $hard, $strict,
  $minlong, $maxshort, $minmean, $shortwins, $suggestions N, $effort N, $undo, $reset.
  Use $start WORD on an empty board. Recording feedback or using $reset clears it.
Press Ctrl-D to exit. Use -h or --help to show this help.

Examples:
  wordle-patterns --dict short
  wordle-patterns --dict long";

pub struct Options {
    pub pool: Pool,
    pub mode: Mode,
    pub metric: Metric,
    pub suggestions: NonZeroUsize,
    pub effort: NonZeroUsize,
    pub start: Option<String>,
    pub web_openings: bool,
    pub progress: bool,
}

pub fn options(mut args: impl Iterator<Item = String>) -> Result<Option<Options>, String> {
    let mut pool = None;
    let mut mode = Mode::Hard;
    let mut metric = Metric::default();
    let mut suggestions = None;
    let mut effort = None;
    let mut start = None;
    let mut web_openings = false;
    let mut progress = false;
    while let Some(arg) = args.next() {
        if matches!(arg.as_str(), "-h" | "--help") {
            return Ok(None);
        }
        if let Some(selected) = arg.strip_prefix("--").and_then(Metric::from_name) {
            metric = selected;
            continue;
        }
        match arg.as_str() {
            "--normal" | "--no-hard" => mode = Mode::Normal,
            "--hard" => mode = Mode::Hard,
            "--strict" => mode = Mode::Strict,
            "--short" | "--mixed" | "--long" => {
                if pool.is_some() {
                    return Err("dictionary specified twice".into());
                }
                pool = Some(match arg.as_str() {
                    "--short" => Pool::Short,
                    "--long" => Pool::Long,
                    _ => Pool::Mixed,
                });
            }
            _ => {}
        }
        if matches!(
            arg.as_str(),
            "--normal" | "--no-hard" | "--hard" | "--strict" | "--short" | "--mixed" | "--long"
        ) {
            continue;
        }
        if arg == "--progress" {
            progress = true;
            continue;
        }
        if arg == "--web-openings" {
            web_openings = true;
            continue;
        }
        let (flag, inline) = arg
            .split_once('=')
            .map_or((arg.as_str(), None), |(f, v)| (f, Some(v)));
        let mut value = || {
            inline
                .map(str::to_owned)
                .or_else(|| args.next())
                .ok_or_else(|| format!("{flag} requires a value"))
        };
        if matches!(flag, "--dict" | "--dictionary") {
            if pool.is_some() {
                return Err("dictionary specified twice".into());
            }
            pool = Some(match value()?.as_str() {
                "short" => Pool::Short,
                "long" => Pool::Long,
                "mixed" => Pool::Mixed,
                s => return Err(format!("unknown dictionary '{s}'")),
            });
            continue;
        }
        if matches!(flag, "--effort" | "--suggestions") {
            let count = value()?
                .parse::<NonZeroUsize>()
                .map_err(|_| format!("{flag} requires a positive integer"))?;
            if flag == "--effort" {
                effort = Some(count);
            } else {
                suggestions = Some(count);
            }
            continue;
        }
        if flag == "--start" {
            if start.is_some() {
                return Err("start word specified twice".into());
            }
            start = Some(value()?);
            continue;
        }
        return Err(format!("unexpected argument '{arg}'"));
    }
    if web_openings && start.is_some() {
        return Err("--web-openings cannot be combined with --start".into());
    }
    if progress && !web_openings {
        return Err("--progress requires --web-openings".into());
    }
    Ok(Some(Options {
        pool: pool.unwrap_or(Pool::Mixed),
        mode,
        metric,
        suggestions: suggestions
            .unwrap_or(NonZeroUsize::new(if web_openings { 32 } else { 10 }).unwrap()),
        effort: effort.unwrap_or(NonZeroUsize::new(if web_openings { 32 } else { 12 }).unwrap()),
        start,
        web_openings,
        progress,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Options, String> {
        options(args.iter().map(|arg| (*arg).to_owned())).map(|result| result.unwrap())
    }

    #[test]
    fn defaults_for_interactive_cli() {
        let options = parse(&[]).unwrap();
        assert!(options.pool == Pool::Mixed && options.mode == Mode::Hard);
        assert_eq!(options.metric, Metric::ShortWins);
        assert_eq!(options.suggestions.get(), 10);
        assert_eq!(options.effort.get(), 12);
    }

    #[test]
    fn selects_modes_pools_and_counts() {
        for (flag, mode) in [
            ("--normal", Mode::Normal),
            ("--hard", Mode::Hard),
            ("--strict", Mode::Strict),
        ] {
            assert!(parse(&[flag]).unwrap().mode == mode);
        }
        for (flag, pool) in [
            ("--short", Pool::Short),
            ("--mixed", Pool::Mixed),
            ("--long", Pool::Long),
        ] {
            assert!(parse(&[flag]).unwrap().pool == pool);
        }
        let options = parse(&["--suggestions=3", "--effort", "2"]).unwrap();
        assert_eq!(options.suggestions.get(), 3);
        assert_eq!(options.effort.get(), 2);
        assert!(parse(&["--suggestions", "0"]).is_err());
        assert!(parse(&["--effort", "0"]).is_err());
    }
    #[test]
    fn web_openings_defaults_and_overrides() {
        let defaults = parse(&["--web-openings"]).unwrap();
        assert_eq!(defaults.effort.get(), 32);
        assert_eq!(defaults.suggestions.get(), 32);
        assert!(!defaults.progress);
        let selected = parse(&[
            "--effort",
            "3",
            "--progress",
            "--suggestions",
            "4",
            "--web-openings",
            "--long",
            "--normal",
        ])
        .unwrap();
        assert_eq!(selected.effort.get(), 3);
        assert_eq!(selected.suggestions.get(), 4);
        assert!(selected.progress && selected.pool == Pool::Long && selected.mode == Mode::Normal);
        assert!(parse(&["--progress"]).is_err());
        assert!(parse(&["--web-openings", "--start", "stare"]).is_err());
    }
}
