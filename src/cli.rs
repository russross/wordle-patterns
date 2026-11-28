use std::num::NonZeroUsize;

pub const HELP: &str = "\
Usage: wordle-patterns [--dict DICTIONARY] [--hard | --no-hard] [--reject N]

Dictionary choices (--dict, --dictionary):
  mixed     Long-list guesses scored against short-list answers (default).
            If feedback exhausts the shortlist, score the surviving long list.
  short     Short-list guesses and answers only.
  long      Long-list guesses and answers. A * still marks short-list words.
  --hard is the default. --no-hard enables regular mode.

Scoring:
  Rank guesses by most distinct feedback buckets, then lowest mean turns.
  --reject N          repair failing baseline branches with up to N guesses
                      per board, ranked by six-turn misses then mean.
  Scoring includes continuations beyond turn six.

Play:
  Enter five letters with feedback: uppercase green, .lowercase yellow,
  lowercase gray (example: aR.isE). Press Return once to show suggestions now
  and after each subsequent valid row. The selected dictionary shows up to 20 guesses
  in baseline order. --reject shows its best guess.
  History shows the short and long counts after each guess.
  Commands: $short, $long, $mixed, $hard (toggle), $undo, $reset.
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
    pub rejection: Option<NonZeroUsize>,
}

pub fn options(mut args: impl Iterator<Item = String>) -> Result<Option<Options>, String> {
    let mut pool = None;
    let mut hard = true;
    let mut rejection = None;
    while let Some(arg) = args.next() {
        if matches!(arg.as_str(), "-h" | "--help") {
            return Ok(None);
        }
        if matches!(arg.as_str(), "--hard" | "--no-hard") {
            hard = arg == "--hard";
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
        if flag == "--reject" {
            rejection = Some(
                value()?
                    .parse::<NonZeroUsize>()
                    .map_err(|_| "--reject requires a positive guess limit")?,
            );
            continue;
        }
        return Err(format!("unexpected argument '{arg}'"));
    }
    Ok(Some(Options {
        pool: pool.unwrap_or(Pool::Mixed),
        hard,
        rejection,
    }))
}
