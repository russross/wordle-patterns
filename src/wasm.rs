// Only the persistent search worker builds the feedback table. Dictionary
// storage stays fixed so JavaScript can copy its five-byte entries directly.
use crate::{
    Dictionary, Hints, LETTER_BITS, LetterScreen, Word, feedback,
    tail::{Choice, TailSearch},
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
    fn build_progress(completed: usize);
    fn row(id: usize, counts: *const usize, len: usize, preview: bool, fallback: bool);
}

#[unsafe(no_mangle)]
extern "C" fn suggest(short_guesses: bool, long_answers: bool, hard: bool, effort: usize) -> bool {
    let d = &*DICTIONARY;
    let mut answers: Vec<_> = (0..d.words.len()).collect();
    let mut legal = answers.clone();
    CLUES.with_borrow_mut(|rows| {
        for (id, pattern) in rows.drain(..) {
            let guess = d.words[id];
            let screen = LetterScreen::new(guess, pattern);
            answers.retain(|&i| d.matches_clue(screen, id, pattern, i));
            if hard {
                let hints = Hints::new(guess, pattern);
                legal.retain(|&i| d.allows_guess(&hints, i));
            }
        }
    });
    let fallback = !short_guesses && !long_answers && !answers.iter().any(|&i| d.short[i]);
    if !fallback && !long_answers {
        answers.retain(|&i| d.short[i]);
    }
    if short_guesses {
        legal.retain(|&i| d.short[i]);
    }

    // The host copies each histogram synchronously while the slice is live.
    let emit = |choice: &Choice, preview| unsafe {
        row(
            choice.guess,
            choice.counts.as_ptr(),
            choice.counts.len(),
            preview,
            fallback,
        );
    };
    let mut search = TailSearch::new(d, hard, NonZeroUsize::new(effort).unwrap());
    for choice in search.suggestions_with_progress(&legal, &answers, |c| emit(c, true)) {
        emit(&choice, false);
    }
    fallback
}
