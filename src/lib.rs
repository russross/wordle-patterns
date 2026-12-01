#[cfg(not(target_arch = "wasm32"))]
pub mod openings;
pub mod tail;
#[cfg(any(target_arch = "wasm32", test))]
mod timing;
#[cfg(target_arch = "wasm32")]
mod wasm;
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::ops::AddAssign;
use std::sync::{Arc, LazyLock, OnceLock};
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

// Both interfaces select guesses and answers from the same ordered survivors.
pub fn select_pool<'a>(
    dictionary: &Dictionary,
    pool: Pool,
    legal: &'a [usize],
    answers: &'a [usize],
) -> (&'a [usize], &'a [usize], bool) {
    let short_answers = dictionary.short_prefix(answers);
    let fallback = pool == Pool::Mixed && short_answers.is_empty();
    let targets = if pool == Pool::Long || fallback {
        answers
    } else {
        short_answers
    };
    let guesses = if pool == Pool::Short {
        dictionary.short_prefix(legal)
    } else {
        legal
    };
    (guesses, targets, fallback)
}

pub type Word = [u8; 5];
pub const GREEN: u8 = 242;
pub const PLACES: [u8; 5] = [81, 27, 9, 3, 1];

// A reachable four-green pattern has one gray tile. The unmatched letter
// cannot be yellow because the four greens already consumed their copies.
fn four_greens(pattern: u8) -> bool {
    PLACES.iter().any(|place| pattern == GREEN - 2 * place)
}

const LETTER_BITS: u32 = 26;

fn letter_bit(letter: u8) -> u64 {
    if letter.is_ascii_lowercase() {
        1 << (letter - b'a')
    } else {
        0
    }
}

#[derive(Clone, Copy)]
pub struct LetterScreen {
    mask: u64,
    required: u64,
}

impl LetterScreen {
    pub fn new(guess: Word, pattern: u8) -> Self {
        let mut required = 0;
        let mut gray = 0;
        for (letter, place) in guess.into_iter().zip(PLACES) {
            if (pattern / place).is_multiple_of(3) {
                gray |= letter_bit(letter);
            } else {
                required |= letter_bit(letter);
            }
        }

        // A gray duplicate may cap the count of a required letter.
        let forbidden = gray & !required;
        Self {
            mask: required | (forbidden << LETTER_BITS),
            required,
        }
    }

    fn matches(self, letters: u64) -> bool {
        self.mask & letters == self.required
    }
}

pub struct Hints {
    required: u64,
    greens: [u8; 5],
    yellows: Vec<u8>,
}

impl Hints {
    pub fn new(guess: Word, pattern: u8) -> Self {
        let mut greens = [0; 5];
        let mut yellows = Vec::new();
        let mut required = 0;
        for (i, place) in PLACES.into_iter().enumerate() {
            match pattern / place % 3 {
                2 => {
                    greens[i] = guess[i];
                    required |= letter_bit(guess[i]);
                }
                1 => {
                    yellows.push(guess[i]);
                    required |= letter_bit(guess[i]);
                }
                _ => {}
            }
        }
        Self {
            required,
            greens,
            yellows,
        }
    }

    pub fn allows(&self, mut word: Word) -> bool {
        // Reserve the required greens before checking the remaining letter copies.
        for (letter, green) in word.iter_mut().zip(self.greens) {
            if green != 0 {
                if *letter != green {
                    return false;
                }
                *letter = 0;
            }
        }
        for yellow in &self.yellows {
            let Some(i) = word.iter().position(|letter| letter == yellow) else {
                return false;
            };
            word[i] = 0;
        }
        true
    }
}

pub fn feedback(guess: Word, mut answer: Word) -> u8 {
    let mut tiles = [0; 5];
    for i in 0..5 {
        if guess[i] == answer[i] {
            tiles[i] = 2;
            answer[i] = 0;
        }
    }
    // Greens consume their copies first. Award yellows in reading order.
    for i in 0..5 {
        if tiles[i] == 0
            && let Some(j) = answer.iter().position(|&c| c == guess[i])
        {
            tiles[i] = 1;
            answer[j] = 0;
        }
    }
    tiles.iter().fold(0, |p, t| p * 3 + t)
}

pub fn parse(row: &str) -> Option<(Word, u8)> {
    let mut input = row.trim_end().bytes();
    let mut word = [0; 5];
    let mut pattern = 0;
    for letter in &mut word {
        let c = input.next()?;
        let (value, tile) = match c {
            b'.' | b' ' => {
                let yellow = input.next()?;
                if !yellow.is_ascii_lowercase() {
                    return None;
                }
                (yellow, 1)
            }
            b'A'..=b'Z' => (c.to_ascii_lowercase(), 2),
            b'a'..=b'z' => (c, 0),
            _ => return None,
        };
        *letter = value;
        pattern = pattern * 3 + tile;
    }
    input.next().is_none().then_some((word, pattern))
}

#[derive(Clone)]
pub struct Dictionary {
    words: Arc<[Word]>,
    short_count: usize,
    letters: Arc<[u64]>,
    patterns: Arc<OnceLock<Box<[u8]>>>,
}

fn words(data: &str) -> Vec<Word> {
    data.lines()
        .map(|s| {
            s.as_bytes()
                .try_into()
                .expect("five-letter dictionary entry")
        })
        .collect()
}

impl Dictionary {
    pub fn words(&self) -> &[Word] {
        &self.words
    }

    pub fn short_count(&self) -> usize {
        self.short_count
    }

    pub fn is_short(&self, id: usize) -> bool {
        id < self.short_count
    }

    /// Returns the short words from a list of IDs in ascending order.
    pub fn short_prefix<'a>(&self, ids: &'a [usize]) -> &'a [usize] {
        &ids[..ids.partition_point(|&id| self.is_short(id))]
    }

    pub fn word_id(&self, word: &Word) -> Option<usize> {
        let (short, extra) = self.words.split_at(self.short_count);
        short.binary_search(word).ok().or_else(|| {
            extra
                .binary_search(word)
                .ok()
                .map(|id| self.short_count + id)
        })
    }

    pub fn load() -> Self {
        let dictionary = Self::metadata();
        dictionary.prepare();
        dictionary
    }

    fn metadata() -> Self {
        static SHARED: LazyLock<Dictionary> = LazyLock::new(|| {
            let dictionary = Dictionary::new(words(include_str!("../words.txt")));
            assert!(
                dictionary.short_count < dictionary.words.len(),
                "missing dictionary sort boundary"
            );
            dictionary
        });
        SHARED.clone()
    }

    fn new(words: Vec<Word>) -> Self {
        // Both runs are sorted. The first descending pair ends the short list.
        let short_count = words
            .windows(2)
            .position(|pair| pair[0] > pair[1])
            .map_or(words.len(), |index| index + 1);
        let (short, extra) = words.split_at(short_count);
        assert!(
            [short, extra]
                .into_iter()
                .all(|run| run.windows(2).all(|pair| pair[0] < pair[1])),
            "dictionary runs must be strictly increasing"
        );

        // Letter presence uses the same dictionary IDs as the words.
        let letters = words
            .iter()
            .map(|word| {
                let present = word
                    .iter()
                    .fold(0, |bits, &letter| bits | letter_bit(letter));
                present | (present << LETTER_BITS)
            })
            .collect();
        Self {
            words: words.into(),
            letters,
            short_count,
            patterns: Arc::default(),
        }
    }

    pub fn matches_clue(
        &self,
        screen: LetterScreen,
        guess: usize,
        pattern: u8,
        answer: usize,
    ) -> bool {
        screen.matches(self.letters[answer]) && self.pattern(guess, answer) == pattern
    }

    pub fn allows_guess(&self, hints: &Hints, guess: usize) -> bool {
        self.letters[guess] & hints.required == hints.required && hints.allows(self.words[guess])
    }

    pub fn start_word(&self, word: &str) -> Result<usize, String> {
        let lowercase = word.to_ascii_lowercase();
        let word: Word = lowercase
            .as_bytes()
            .try_into()
            .map_err(|_| "Start word must be five letters.".to_owned())?;
        if !word.iter().all(u8::is_ascii_lowercase) {
            return Err("Start word must be five letters.".into());
        }
        self.word_id(&word)
            .ok_or_else(|| format!("Unknown start word '{lowercase}'."))
    }

    fn prepare(&self) {
        self.prepare_with_progress(|_| {});
    }

    fn prepare_with_progress(&self, progress: fn(usize)) {
        self.patterns.get_or_init(|| {
            let width = self.words.len();
            // Both axes use dictionary IDs, so short answers occupy the start of each row.
            let answers: Vec<_> = self
                .words
                .iter()
                .zip(self.letters.iter())
                .map(|(&word, &letters)| (word, letters as u32))
                .collect();
            let mut table = vec![0; width * width];
            for (guess_id, row) in table.chunks_exact_mut(width).enumerate() {
                let guess = self.words[guess_id];
                if (self.letters[guess_id] as u32 & ((1 << LETTER_BITS) - 1)).count_ones() == 5 {
                    // Each letter is tested once, so a green cannot consume
                    // a copy needed by any other position in the guess.
                    let bits = guess.map(|letter| letter_bit(letter) as u32);
                    for (cell, &(answer, present)) in row.iter_mut().zip(&answers) {
                        let mut pattern = 0;
                        for i in 0..5 {
                            let tile =
                                u8::from(present & bits[i] != 0) + u8::from(guess[i] == answer[i]);
                            pattern = pattern * 3 + tile;
                        }
                        *cell = pattern;
                    }
                } else {
                    let bits = guess.map(|letter| letter_bit(letter) as u32);
                    let mut seen = 0;
                    let mut repeated = 0;
                    for bit in bits {
                        repeated |= seen & bit;
                        seen |= bit;
                    }
                    // A five-letter guess can repeat at most two distinct letters.
                    // Give those positions zero weight in the singleton calculation.
                    let mut singleton_weights = PLACES;
                    let mut groups = [(0, 0, [0; 32]); 2];
                    let mut group_count = 0;
                    while repeated != 0 {
                        let bit = 1 << repeated.trailing_zeros();
                        repeated ^= bit;
                        let mut positions = 0u8;
                        for i in 0..5 {
                            if bits[i] == bit {
                                positions |= 1 << i;
                                singleton_weights[i] = 0;
                            }
                        }
                        // Index by the five answer positions containing this letter.
                        // Greens reserve their copies before yellows consume the rest.
                        let patterns = std::array::from_fn(|matches| {
                            let matches = matches as u8;
                            let greens = positions & matches;
                            let mut copies = (matches & !greens).count_ones();
                            let mut pattern = 0;
                            for (i, place) in PLACES.into_iter().enumerate() {
                                if greens & (1 << i) != 0 {
                                    pattern += 2 * place;
                                } else if copies > 0 && positions & (1 << i) != 0 {
                                    pattern += place;
                                    copies -= 1;
                                }
                            }
                            pattern
                        });
                        groups[group_count] =
                            (guess[positions.trailing_zeros() as usize], bit, patterns);
                        group_count += 1;
                    }
                    // Add the singleton tiles and the independent contributions
                    // of any repeated letters that actually occur in the answer.
                    for (cell, &(answer, present)) in row.iter_mut().zip(&answers) {
                        let mut pattern = 0;
                        for i in 0..5 {
                            let tile =
                                u8::from(present & bits[i] != 0) + u8::from(guess[i] == answer[i]);
                            pattern += tile * singleton_weights[i];
                        }
                        for &(letter, bit, ref patterns) in &groups[..group_count] {
                            if present & bit != 0 {
                                let matches = (0..5).fold(0, |mask, i| {
                                    mask | (usize::from(answer[i] == letter) << i)
                                });
                                pattern += patterns[matches];
                            }
                        }
                        *cell = pattern;
                    }
                }
                let completed = guess_id + 1;
                if completed.is_multiple_of(100) {
                    progress(completed);
                }
            }
            table.into_boxed_slice()
        });
    }

    fn row(&self, guess: usize) -> &[u8] {
        let width = self.words.len();
        let table = self.patterns.get().expect("feedback table initialized");
        &table[guess * width..][..width]
    }

    pub fn pattern(&self, guess: usize, answer: usize) -> u8 {
        self.row(guess)[answer]
    }

    fn ranked(&self, legal: &[usize], answers: &[usize], limit: usize) -> Vec<Suggestion> {
        // Search boards fit compact counters. Keep the wider path for callers
        // supplying a larger answer slice through the native search API.
        if u16::try_from(answers.len()).is_ok() {
            self.rank_with_counters::<u16>(legal, answers, limit)
        } else {
            self.rank_with_counters::<u64>(legal, answers, limit)
        }
    }

    fn rank_with_counters<Count>(
        &self,
        legal: &[usize],
        answers: &[usize],
        limit: usize,
    ) -> Vec<Suggestion>
    where
        Count: Copy + From<u8> + Into<u64> + AddAssign,
    {
        let mut best = BinaryHeap::new();
        for &guess in legal {
            let row = self.row(guess);
            let mut buckets = [Count::from(0); GREEN as usize + 1];
            let (mut distinct, mut squares) = (0, 0u64);

            // All-green outcomes are solved. Each other bucket adds 2k+1
            // to the squared score when it grows from k to k+1.
            for &answer in answers {
                let pattern = row[answer];
                let size = &mut buckets[usize::from(pattern)];
                let previous = (*size).into();
                distinct += usize::from(previous == 0);
                if pattern != GREEN {
                    squares += 2 * previous + 1;
                }
                *size += Count::from(1);
            }
            if distinct <= 1 {
                continue;
            }

            // Count colored tiles across answers, including solved outcomes.
            let (mut greens, mut yellows) = (0u64, 0u64);
            for (pattern, &size) in buckets.iter().enumerate() {
                let mut tiles = pattern;
                for _ in 0..5 {
                    match tiles % 3 {
                        2 => greens += size.into(),
                        1 => yellows += size.into(),
                        _ => {}
                    }
                    tiles /= 3;
                }
            }
            // IDs are alphabetical within each dictionary run.
            let rank = (
                Reverse(distinct),
                !self.is_short(guess),
                squares,
                Reverse(greens),
                Reverse(yellows),
                guess,
            );
            if best.len() < limit {
                best.push(rank);
            } else if let Some(mut worst) = best.peek_mut()
                && rank < *worst
            {
                *worst = rank;
            }
        }
        best.into_sorted_vec()
            .into_iter()
            .map(|(Reverse(patterns), _, _, _, _, guess)| Suggestion { guess, patterns })
            .collect()
    }
}

struct Suggestion {
    guess: usize,
    patterns: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_letters_reserve_greens_and_award_leftmost_yellow() {
        let (guess, pattern) = parse(".allee").unwrap();
        assert_eq!(feedback(guess, *b"cigar"), pattern);
        assert_eq!(feedback(*b"sheep", *b"wheel"), parse("sHEEp").unwrap().1);
        assert_eq!(feedback(*b"esses", *b"cress"), parse(".e.sseS").unwrap().1);
    }

    #[test]
    fn feedback_cache_shares_rows_and_preserves_all_patterns() {
        let d = Dictionary::new(words("civic\nsheep\nwheel\narray\neerie\nsells\nslate"));
        assert_eq!(d.short_count(), 3);
        assert_eq!(d.short_prefix(&[0, 2, 3, 6]), &[0, 2]);
        assert_eq!(d.word_id(b"wheel"), Some(2));
        assert_eq!(d.word_id(b"array"), Some(3));
        assert_eq!(d.word_id(b"crane"), None);
        let other = d.clone();
        d.prepare();
        assert_eq!(d.patterns.get().unwrap().len(), 49);
        assert!(Arc::ptr_eq(&d.patterns, &other.patterns));

        std::thread::scope(|scope| {
            for dictionary in [&d, &other] {
                scope.spawn(move || {
                    for (guess, &word) in dictionary.words.iter().enumerate() {
                        for (answer, &target) in dictionary.words.iter().enumerate() {
                            let actual = feedback(word, target);
                            assert_eq!(dictionary.pattern(guess, answer), actual);

                            // Include impossible patterns and gray duplicates.
                            for pattern in 0..=GREEN {
                                let screen = LetterScreen::new(word, pattern);
                                let hints = Hints::new(word, pattern);
                                assert_eq!(
                                    dictionary.matches_clue(screen, guess, pattern, answer),
                                    pattern == actual
                                );
                                assert_eq!(
                                    dictionary.allows_guess(&hints, answer),
                                    hints.allows(target)
                                );
                            }
                        }
                    }
                });
            }
        });
    }

    #[test]
    fn hard_hints_allow_gray_letters_and_previously_yellow_slots() {
        let hints = Hints::new(*b"slate", feedback(*b"slate", *b"crane"));
        assert!(hints.allows(*b"scale"));
        assert!(!hints.allows(*b"steel"));

        let hints = Hints::new(*b"eerie", feedback(*b"eerie", *b"serve"));
        assert!(hints.allows(*b"eerie"));
        assert!(!hints.allows(*b"carve"));
    }

    #[test]
    fn balanced_buckets_win_before_word_order() {
        let dictionary = Dictionary::new(words(
            "adorn bosom brood cloak coupe crowd doing droit erode evoke floss lofty lousy mambo modal nylon polka polyp prior rouse shone snout tarot tower"
                .replace(' ', "\n")
                .as_str(),
        ));
        dictionary.prepare();
        let ids: Vec<_> = (0..24).collect();
        // Check each cutoff against a full sort of independently counted partitions.
        let mut expected = ids.clone();
        expected.sort_by_key(|&guess| {
            let mut sizes = [0usize; 243];
            for &answer in &ids {
                sizes[dictionary.pattern(guess, answer) as usize] += 1;
            }
            (
                Reverse(sizes.iter().filter(|&&s| s > 0).count()),
                !dictionary.is_short(guess),
                sizes[..usize::from(GREEN)]
                    .iter()
                    .map(|s| s * s)
                    .sum::<usize>(),
                Reverse(
                    sizes
                        .iter()
                        .enumerate()
                        .map(|(pattern, size)| {
                            PLACES
                                .iter()
                                .filter(|&&place| pattern / usize::from(place) % 3 == 2)
                                .count()
                                * size
                        })
                        .sum::<usize>(),
                ),
                Reverse(
                    sizes
                        .iter()
                        .enumerate()
                        .map(|(pattern, size)| {
                            PLACES
                                .iter()
                                .filter(|&&place| pattern / usize::from(place) % 3 == 1)
                                .count()
                                * size
                        })
                        .sum::<usize>(),
                ),
                guess,
            )
        });
        for limit in 1..=ids.len() {
            assert!(
                dictionary
                    .ranked(&ids, &ids, limit)
                    .iter()
                    .map(|r| r.guess)
                    .eq(expected[..limit].iter().copied())
            );
        }
    }

    #[test]
    fn an_immediate_solve_breaks_a_tie_between_identical_splits() {
        let dictionary = Dictionary::new(words("abhor\nslosh\nslush\nslyly"));
        dictionary.prepare();

        // Both guesses uniquely identify each answer, but SLOSH can solve immediately.
        let rows = dictionary.ranked(&[0, 1], &[1, 2, 3], 1);
        assert_eq!(rows[0].guess, 1);
    }

    #[test]
    fn baseline_counts_one_solve_per_turn_in_a_forced_family() {
        // Every legal guess can peel only its own answer from this family.
        let d = Dictionary::new(words("might\nright\nsight\nlight\nnight"));
        d.prepare();
        let ids = [0, 1, 2, 3, 4];
        let rows = d.ranked(&ids, &ids, ids.len());
        assert_eq!(rows.len(), 5);
        let order = [0, 1, 2, 3, 4];
        assert!(rows.iter().map(|row| row.guess).eq(order));
        let choices = tail::TailSearch::new(&d, tail::Mode::Hard, std::num::NonZeroUsize::MIN)
            .suggestions(&ids, &ids);
        assert!(choices.iter().map(|row| row.guess).eq(order));
        assert!(choices.iter().all(|row| row.counts == [1, 1, 1, 1, 1]));
    }
}
