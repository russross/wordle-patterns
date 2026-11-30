use super::{
    Dictionary, Pool,
    tail::{Mode, TailSearch},
};
use std::io::{self, Write};
use std::num::NonZeroUsize;
use std::thread;

pub fn write(d: &Dictionary, effort: NonZeroUsize, mut output: impl Write) -> io::Result<()> {
    let all: Vec<_> = (0..d.words.len()).collect();
    let short: Vec<_> = all.iter().copied().filter(|&word| d.short[word]).collect();
    let pools = [Pool::Mixed, Pool::Short, Pool::Long];
    let modes = [
        ("hard", Mode::Hard),
        ("normal", Mode::Normal),
        ("strict", Mode::Strict),
    ];
    let plans = thread::scope(|scope| {
        let mut jobs = Vec::new();
        for pool in pools {
            for (name, mode) in modes {
                let guesses = if pool == Pool::Short { &short } else { &all };
                let answers = if pool == Pool::Long { &all } else { &short };
                jobs.push(scope.spawn(move || {
                    let rows = TailSearch::new(d, mode, effort).suggestions(guesses, answers);
                    eprintln!("Computed {} {name} opening list.", pool.name());
                    rows
                }));
            }
        }
        jobs.into_iter()
            .map(|job| job.join().unwrap())
            .collect::<Vec<_>>()
    });

    // Only dictionary words and integers are serialized. Keep progress on stderr.
    writeln!(output, "{{")?;
    writeln!(output, "  \"modes\": {{")?;
    for (index, pool) in pools.into_iter().enumerate() {
        writeln!(output, "    \"{}\": {{", pool.name())?;
        for (mode_index, (name, _)) in modes.into_iter().enumerate() {
            let rows = &plans[index * modes.len() + mode_index];
            writeln!(output, "      \"{name}\": {{")?;
            writeln!(output, "        \"{effort}\": [")?;
            for (i, row) in rows.iter().enumerate() {
                let word = std::str::from_utf8(&d.words[row.guess]).unwrap();
                let comma = if i + 1 < rows.len() { "," } else { "" };
                writeln!(
                    output,
                    "          {{ \"word\": \"{word}\", \"counts\": {:?} }}{comma}",
                    row.counts
                )?;
            }
            let comma = if mode_index + 1 < modes.len() {
                ","
            } else {
                ""
            };
            writeln!(output, "        ]\n      }}{comma}")?;
        }
        let comma = if index + 1 < pools.len() { "," } else { "" };
        writeln!(output, "    }}{comma}")?;
    }
    writeln!(output, "  }}\n}}")
}
