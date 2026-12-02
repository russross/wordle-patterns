// Search workers build or restore the feedback table. Dictionary
// storage stays fixed so JavaScript can copy its five-byte entries directly.
use crate::{
    Dictionary, Hints, LETTER_BITS, LetterScreen, Pool, Word, feedback, select_pool,
    tail::{Choice, Job, Metric, Mode, TailSearch},
    timing::{RootTiming, effort_for, opening_effort_for},
};
use std::{cell::RefCell, num::NonZeroUsize, sync::LazyLock};

static DICTIONARY: LazyLock<Dictionary> = LazyLock::new(Dictionary::metadata);
thread_local! { static CLUES: RefCell<Vec<(usize,u8)>> = const { RefCell::new(Vec::new()) }; }

#[unsafe(no_mangle)]
extern "C" fn prepare(restore: bool) -> *const u8 {
    if restore {
        DICTIONARY.patterns.get_or_init(|| {
            let mut table = vec![0; DICTIONARY.words.len().pow(2)].into_boxed_slice();
            // JavaScript fills the allocation synchronously before searches can read it.
            unsafe { restore_patterns(table.as_mut_ptr(), table.len()) };
            table
        });
    } else {
        DICTIONARY.prepare_with_progress(|completed| unsafe { build_progress(completed) });
    }
    DICTIONARY.patterns.get().unwrap().as_ptr()
}

#[unsafe(no_mangle)]
extern "C" fn word_count() -> usize {
    DICTIONARY.words.len()
}
#[unsafe(no_mangle)]
extern "C" fn word_bytes() -> *const Word {
    DICTIONARY.words.as_ptr()
}
#[unsafe(no_mangle)]
extern "C" fn short_count() -> usize {
    DICTIONARY.short_count()
}

// Prefix editing packs five letters into five-bit fields, with 31 for a blank.
#[unsafe(no_mangle)]
extern "C" fn pattern(packed: u32, answer: usize) -> u8 {
    let guess = std::array::from_fn(|i| b'a' + ((packed >> (5 * i)) & 31) as u8);
    feedback(guess, DICTIONARY.words[answer])
}

// The board has no feedback table. Pass the two mask halves as ordinary
// JavaScript numbers and compute full feedback only for candidates that pass.
#[unsafe(no_mangle)]
extern "C" fn letter_screen(guess: usize, pattern: u8) -> u64 {
    LetterScreen::new(DICTIONARY.words[guess], pattern).mask
}

#[unsafe(no_mangle)]
extern "C" fn matches_clue(
    guess: usize,
    pattern: u8,
    answer: usize,
    required: u32,
    forbidden: u32,
) -> bool {
    let required = u64::from(required);
    let screen = LetterScreen {
        mask: required | (u64::from(forbidden) << LETTER_BITS),
        required,
    };
    let d = &*DICTIONARY;
    screen.matches(d.letters[answer]) && feedback(d.words[guess], d.words[answer]) == pattern
}

#[unsafe(no_mangle)]
extern "C" fn clue(id: usize, pattern: u8) {
    CLUES.with_borrow_mut(|rows| rows.push((id, pattern)));
}

#[link(wasm_import_module = "env")]
unsafe extern "C" {
    fn candidate(id: usize, patterns: usize);
    fn build_progress(completed: usize);
    fn restore_patterns(table: *mut u8, len: usize);
    fn row(id: usize, counts: *const usize, len: usize, preview: bool, fallback: bool);
}

#[unsafe(no_mangle)]
extern "C" fn suggest(
    short_guesses: bool,
    long_answers: bool,
    mode: u32,
    metric: u32,
    seconds: usize,
    suggestions: usize,
    proposed: usize,
    effort: usize,
) -> usize {
    let mode = match mode {
        0 => Mode::Normal,
        1 => Mode::Hard,
        2 => Mode::Strict,
        _ => unreachable!("invalid solver mode"),
    };
    let metric = match metric {
        0 => Metric::MinLong,
        1 => Metric::MaxShort,
        2 => Metric::MinMean,
        3 => Metric::ShortWins,
        _ => unreachable!("invalid scoring metric"),
    };
    let d = &*DICTIONARY;
    let mut answers: Vec<_> = (0..d.words.len()).collect();
    let mut legal = answers.clone();
    let turns = CLUES.with_borrow_mut(|rows| {
        let turns = rows.len();
        for (id, pattern) in rows.drain(..) {
            let guess = d.words[id];
            let screen = LetterScreen::new(guess, pattern);
            answers.retain(|&i| d.matches_clue(screen, id, pattern, i));
            match mode {
                Mode::Normal | Mode::Strict => {}
                Mode::Hard => {
                    let hints = Hints::new(guess, pattern);
                    legal.retain(|&i| d.allows_guess(&hints, i));
                }
            }
        }
        turns
    });
    if mode == Mode::Strict {
        legal.clone_from(&answers);
    }
    // Filtering clues preserves ID order for shared short-list selection.
    let pool = if short_guesses {
        Pool::Short
    } else if long_answers {
        Pool::Long
    } else {
        Pool::Mixed
    };
    let (legal, answers, fallback) = select_pool(d, pool, &legal, &answers);

    // A draft without a board effort is a fresh one-root search. Its own
    // feedback partition supplies the estimate even when openings are cached.
    let (job, effort) = if proposed < d.words.len() {
        let root = RootTiming::for_guess(d, proposed, answers);
        let effort = NonZeroUsize::new(effort).unwrap_or_else(|| {
            if turns == 0 {
                opening_effort_for(pool, mode, answers.len(), root, seconds)
            } else {
                effort_for(mode, legal.len(), answers.len(), &[root], seconds)
            }
        });
        (
            Job::plan_guess(legal.into(), answers.to_vec(), proposed, root.patterns()),
            effort,
        )
    } else {
        let job = Job::plan(
            d,
            legal.into(),
            answers.to_vec(),
            NonZeroUsize::new(suggestions).unwrap(),
            true,
        );
        let roots: Vec<_> = job
            .candidates()
            .map(|(guess, _)| RootTiming::for_guess(d, guess, answers))
            .collect();
        let effort = effort_for(mode, legal.len(), answers.len(), &roots, seconds);
        (job, effort)
    };
    let search = TailSearch::new(d, mode, effort).with_scoring(metric, turns);
    emit_candidates(&job);
    ACTIVE.with_borrow_mut(|active| *active = Some((search, job, fallback)));
    // Pack the fallback flag into the low bit of the returned effort.
    (effort.get() << 1) | usize::from(fallback)
}

fn emit_candidates(job: &Job) {
    for (id, patterns) in job.candidates() {
        unsafe { candidate(id, patterns) }
    }
}

type Active = (TailSearch<'static>, Job, bool);
thread_local! {static ACTIVE: RefCell<Option<Active>> = const {RefCell::new(None)};}

// The host copies each histogram before the job releases its storage.
fn emit(choice: &Choice, preview: bool, fallback: bool) {
    unsafe {
        row(
            choice.guess,
            choice.counts.as_ptr(),
            choice.counts.len(),
            preview,
            fallback,
        );
    }
}

#[unsafe(no_mangle)]
extern "C" fn advance() -> f64 {
    ACTIVE.with_borrow_mut(|active| {
        let (search, job, fallback) = active.as_mut().unwrap();
        if let Some(percent) = job.advance(search, |c| emit(c, true, *fallback)) {
            return percent;
        }
        for choice in &job.rows {
            emit(choice, false, *fallback);
        }
        *active = None;
        -1.0
    })
}
