use std::num::NonZeroUsize;

pub const HELP: &str = "\
Usage: wordle-patterns [--dict DICTIONARY] [--hard | --no-hard] [--tail N] [--start WORD]
       wordle-patterns --web-openings [--tail N]

Dictionary choices (--dict, --dictionary):
  mixed     Long-list guesses scored against short-list answers (default).
            If feedback exhausts the shortlist, score the surviving long list.
  short     Short-list guesses and answers only.
  long      Long-list guesses and answers. A * still marks short-list words.
  --hard is the default. --no-hard enables regular mode.

Scoring:
  --tail N  Try up to N baseline-ranked guesses per board (default 12).
            Minimize counts of the longest games first.
            Use --tail 1 for the max-buckets baseline.
  Baseline ranking uses most feedback buckets, then lowest mean turns.
  --web-openings  Write opening-cache JSON for every dictionary and Hard Mode setting.
  --start WORD  Show the opening histogram for WORD without recording a guess.
  Scoring includes continuations beyond turn six.

Play:
  Enter five letters with feedback: uppercase green, .lowercase yellow,
  lowercase gray (example: aR.isE). Press Return once to show suggestions now
  and after each subsequent valid row. The solver shows up to 20 guesses,
  capped by the number of possible answers. The first N candidates use tail
  search. Additional rows follow the baseline and use effort one.
  History shows the short and long counts after each guess.
  Commands: $short, $long, $mixed, $hard (toggle), $undo, $reset.
  Use $start WORD on an empty board. Recording feedback or using $reset clears it.
Press Ctrl-D to exit. Use -h or --help to show this help.

Examples:
  wordle-patterns --dict short
  wordle-patterns --dict long";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Pool {
    Short,
    Long,
    Mixed,
}

impl Pool {
    pub fn name(self) -> &'static str {
        match self {
            Self::Short => "short",
            Self::Long => "long",
            Self::Mixed => "mixed",
        }
    }
}

pub struct Options {
    pub pool: Pool,
    pub hard: bool,
    pub tail: NonZeroUsize,
    pub start: Option<String>,
    pub web_openings: bool,
}

pub fn options(mut args: impl Iterator<Item = String>) -> Result<Option<Options>, String> {
    let mut pool = None;
    let mut hard = true;
    let mut tail = NonZeroUsize::new(12).unwrap();
    let mut start = None;
    let mut web_openings = false;
    while let Some(arg) = args.next() {
        if matches!(arg.as_str(), "-h" | "--help") {
            return Ok(None);
        }
        if matches!(arg.as_str(), "--hard" | "--no-hard") {
            hard = arg == "--hard";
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
        if flag == "--tail" {
            tail = value()?
                .parse::<NonZeroUsize>()
                .map_err(|_| "--tail requires a positive shortlist size")?;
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
    Ok(Some(Options {
        pool: pool.unwrap_or(Pool::Mixed),
        hard,
        tail,
        start,
        web_openings,
    }))
}
