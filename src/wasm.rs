// Only the persistent search worker builds the feedback table. Dictionary
// storage stays fixed so JavaScript can copy its five-byte entries directly.
use crate::{
    Dictionary, Hints, LETTER_BITS, LetterScreen, Word, feedback,
    tail::{Choice, Job, Mode, TailSearch},
};
use std::{cell::RefCell, num::NonZeroUsize, sync::LazyLock};

static DICTIONARY: LazyLock<Dictionary> = LazyLock::new(Dictionary::metadata);
thread_local! { static CLUES: RefCell<Vec<(usize,u8)>> = const { RefCell::new(Vec::new()) }; }

#[unsafe(no_mangle)]
extern "C" fn prepare() {
    DICTIONARY.prepare_with_progress(|completed| unsafe { build_progress(completed) });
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
extern "C" fn is_short(id: usize) -> bool {
    DICTIONARY.short[id]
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
    fn row(id: usize, counts: *const usize, len: usize, preview: bool, fallback: bool);
}

#[unsafe(no_mangle)]
extern "C" fn suggest(short_guesses: bool, long_answers: bool, mode: u32, effort: usize) -> bool {
    let mode = match mode {
        0 => Mode::Normal,
        1 => Mode::Hard,
        2 => Mode::Strict,
        _ => unreachable!("invalid solver mode"),
    };
    let d = &*DICTIONARY;
    let mut answers: Vec<_> = (0..d.words.len()).collect();
    let mut legal = answers.clone();
    CLUES.with_borrow_mut(|rows| {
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
    });
    if mode == Mode::Strict {
        legal.clone_from(&answers);
    }
    let fallback = !short_guesses && !long_answers && !answers.iter().any(|&i| d.short[i]);
    if !fallback && !long_answers {
        answers.retain(|&i| d.short[i]);
    }
    if short_guesses {
        legal.retain(|&i| d.short[i]);
    }

    let mut search = TailSearch::new(d, mode, NonZeroUsize::new(effort).unwrap());
    let job = search.plan(legal.into(), answers, true);
    emit_candidates(&job);
    ACTIVE.with_borrow_mut(|active| *active = Some((search, job, fallback)));
    fallback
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

#[unsafe(no_mangle)]
extern "C" fn cancel() {
    ACTIVE.with_borrow_mut(|active| *active = None);
}
