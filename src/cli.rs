pub const HELP: &str = "\
Usage: wordle-patterns [--dict DICTIONARY]

Dictionary choices (--dict, --dictionary):
  mixed     Long-list guesses scored against short-list answers (default).
            If feedback exhausts the shortlist, score the surviving long list.
  short     Short-list guesses and answers only.
  long      Long-list guesses and answers. A * still marks short-list words.
  all       Report short, long, and mixed for the same feedback history.

Scoring uses dp-mean: among maximum-pattern guesses, choose the one with
the fewest expected guesses to solve, including continuations beyond turn six.

Play:
  Enter five letters with feedback: uppercase green, .lowercase yellow,
  lowercase gray (example: aR.isE). Press Return once to show suggestions now
  and after each subsequent valid row. Each dictionary shows up to 20 guesses
  ranked by pattern count and then by mean guesses to solve.
  History shows the short and long counts after each guess.
  Press Ctrl-D to exit. Use -h or --help to show this help.

Examples:
  wordle-patterns --dict all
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
    pub pools: &'static [Pool],
}

pub fn options(mut args: impl Iterator<Item = String>) -> Result<Option<Options>, String> {
    let mut pools: Option<&[Pool]> = None;
    while let Some(arg) = args.next() {
        if matches!(arg.as_str(), "-h" | "--help") {
            return Ok(None);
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
            if pools.is_some() {
                return Err("dictionary specified twice".into());
            }
            pools = Some(match value()?.as_str() {
                "short" => &[Pool::Short],
                "long" => &[Pool::Long],
                "mixed" => &[Pool::Mixed],
                "all" => &[Pool::Short, Pool::Long, Pool::Mixed],
                s => return Err(format!("unknown dictionary '{s}'")),
            });
            continue;
        }
        return Err(format!("unexpected argument '{arg}'"));
    }
    Ok(Some(Options {
        pools: pools.unwrap_or(&[Pool::Mixed]),
    }))
}
