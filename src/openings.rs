use super::{Dictionary, Pool, feedback, tail};
use std::io::{self, Write};
use std::num::NonZeroUsize;
use std::thread;

// The browser calculates the same FNV-1a hash over sorted dictionary bytes.
fn signature(d: &Dictionary) -> u32 {
    let bytes = d.words.iter().flatten().copied().chain([b'|']).chain(
        d.words
            .iter()
            .zip(&d.short)
            .filter(|&(_, is_short)| *is_short)
            .flat_map(|(word, _)| word.iter().copied()),
    );
    bytes.fold(2166136261, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(16777619)
    })
}

fn precompute_feedback(d: &mut Dictionary) {
    // All six offline jobs share one immutable matrix instead of repeating feedback work.
    let width = d.words.len();
    let mut patterns = vec![0; width * width];
    let workers = thread::available_parallelism().map_or(1, NonZeroUsize::get);
    let rows_per_worker = width.div_ceil(workers);
    thread::scope(|scope| {
        for (index, chunk) in patterns.chunks_mut(rows_per_worker * width).enumerate() {
            let words = &d.words;
            scope.spawn(move || {
                for (offset, row) in chunk.chunks_mut(width).enumerate() {
                    let guess = words[index * rows_per_worker + offset];
                    for (cell, &answer) in row.iter_mut().zip(words) {
                        *cell = feedback(guess, answer);
                    }
                }
            });
        }
    });
    d.patterns = Some(patterns);
}

pub(super) fn write(
    d: &mut Dictionary,
    effort: NonZeroUsize,
    mut output: impl Write,
) -> io::Result<()> {
    precompute_feedback(d);
    let d = &*d;
    let all: Vec<_> = (0..d.words.len()).collect();
    let short: Vec<_> = all.iter().copied().filter(|&word| d.short[word]).collect();
    let pools = [Pool::Mixed, Pool::Short, Pool::Long];
    let plans = thread::scope(|scope| {
        let mut jobs = Vec::new();
        for pool in pools {
            for (mode, hard) in [("hard", true), ("normal", false)] {
                let guesses = if pool == Pool::Short { &short } else { &all };
                let answers = if pool == Pool::Long { &all } else { &short };
                jobs.push(scope.spawn(move || {
                    let rows = tail::TailSearch::new(d, hard, effort).suggestions(guesses, answers);
                    eprintln!("Computed {} {mode} opening list.", pool.name());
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
    writeln!(output, "  \"algorithm\": \"tail-v1\",")?;
    writeln!(output, "  \"signature\": {},", signature(d))?;
    writeln!(output, "  \"modes\": {{")?;
    for (index, pool) in pools.into_iter().enumerate() {
        writeln!(output, "    \"{}\": {{", pool.name())?;
        for (mode_index, mode) in ["hard", "normal"].into_iter().enumerate() {
            let rows = &plans[index * 2 + mode_index];
            writeln!(output, "      \"{mode}\": {{")?;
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
            let comma = if mode_index == 0 { "," } else { "" };
            writeln!(output, "        ]\n      }}{comma}")?;
        }
        let comma = if index + 1 < pools.len() { "," } else { "" };
        writeln!(output, "    }}{comma}")?;
    }
    writeln!(output, "  }}\n}}")
}
