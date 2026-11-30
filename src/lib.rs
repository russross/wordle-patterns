#[cfg(not(target_arch = "wasm32"))]
pub mod openings;
pub mod tail;
#[cfg(target_arch = "wasm32")]
mod wasm;
use std::cmp::Reverse;
use std::collections::HashMap;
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
    short: Arc<[bool]>,
    letters: Arc<[u64]>,
    patterns: Arc<OnceLock<Box<[u8]>>>,
    columns: Arc<[usize]>,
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

    pub fn short(&self) -> &[bool] {
        &self.short
    }

    // Dictionary IDs are alphabetical within each membership group.
    fn word_order(&self, guess: usize) -> (bool, usize) {
        (!self.short[guess], guess)
    }

    pub fn load() -> Self {
        let dictionary = Self::metadata();
        dictionary.prepare();
        dictionary
    }

    fn metadata() -> Self {
        static SHARED: LazyLock<Dictionary> = LazyLock::new(|| {
            let mut long = words(include_str!("../words.txt"));
            long.sort_unstable();
            let mut short = vec![false; long.len()];
            for word in words(include_str!("../short.txt")) {
                short[long.binary_search(&word).expect("short word in dictionary")] = true;
            }
            Dictionary::new(long, short)
        });
        SHARED.clone()
    }

    fn new(words: Vec<Word>, short: Vec<bool>) -> Self {
        // Score short answers densely even though their dictionary IDs are interleaved.
        // Place long-only answers after the short list within each row.
        let short_count = short.iter().filter(|&&member| member).count();
        let mut next = [0, short_count];
        let columns = short
            .iter()
            .map(|&is_short| {
                let cursor = &mut next[usize::from(!is_short)];
                let column = *cursor;
                *cursor += 1;
                column
            })
            .collect();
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
            short: short.into(),
            patterns: Arc::default(),
            columns,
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
        self.words
            .binary_search(&word)
            .map_err(|_| format!("Unknown start word '{lowercase}'."))
    }

    fn prepare(&self) {
        self.prepare_with_progress(|_| {});
    }

    fn prepare_with_progress(&self, progress: fn(usize)) {
        self.patterns.get_or_init(|| {
            let width = self.words.len();
            // Keep answer words and presence masks together in table column order.
            let mut answers = vec![([0; 5], 0); width];
            for ((&word, &letters), &column) in self
                .words
                .iter()
                .zip(self.letters.iter())
                .zip(self.columns.iter())
            {
                answers[column] = (word, letters as u32);
            }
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
        self.row(guess)[self.columns[answer]]
    }

    // A surviving answer is legal in every descendant. If it distinguishes all
    // answers, the optimal continuation has one direct hit and all others on turn two.
    fn direct_split(&self, answers: &[usize]) -> Option<usize> {
        if answers.len() > usize::from(GREEN) + 1 {
            return None;
        }
        answers.iter().copied().find(|&word| {
            let mut seen = [0u64; 4];
            answers
                .iter()
                .all(|&answer| record_pattern(&mut seen, self.pattern(word, answer)) != 0)
        })
    }

    fn pattern_count(&self, guess: usize, answers: &[usize]) -> usize {
        let mut seen = [0u64; 4];
        let mut count = 0;
        let row = self.row(guess);
        for &answer in answers {
            count += record_pattern(&mut seen, row[self.columns[answer]]);
        }
        count
    }
}

fn record_pattern(seen: &mut [u64; 4], pattern: u8) -> usize {
    let slot = &mut seen[usize::from(pattern >> 6)];
    let bit = 1u64 << (pattern & 63);
    let new = usize::from(*slot & bit == 0);
    *slot |= bit;
    new
}

// Histories with the same candidate answers may still permit different probes.
type Memo = HashMap<(Vec<usize>, Vec<usize>), Vec<usize>>;

struct Search<'a> {
    dictionary: &'a Dictionary,
    hard: bool,
    memo: Memo,
    direct_splits: HashMap<Vec<usize>, bool>,
}

impl Search<'_> {
    // Full feedback determines this result entirely from the surviving answers.
    // Histories with different legal probes can share the same result.
    fn has_direct_split(&mut self, answers: &[usize]) -> bool {
        if let Some(&split) = self.direct_splits.get(answers) {
            return split;
        }
        let split = self.dictionary.direct_split(answers).is_some();
        self.direct_splits.insert(answers.to_vec(), split);
        split
    }

    fn baseline(
        &mut self,
        legal: &[usize],
        answers: &[usize],
        guess: usize,
        patterns: usize,
    ) -> Vec<usize> {
        let hit = usize::from(answers.binary_search(&guess).is_ok());
        if answers.len() - patterns <= 1 {
            return direct_counts(hit, patterns, answers.len());
        }

        let d = self.dictionary;
        let mut counts = vec![hit];
        let mut groups = HashMap::<u8, Vec<usize>>::new();
        for &answer in answers {
            let pattern = d.pattern(guess, answer);
            if pattern != GREEN {
                groups.entry(pattern).or_default().push(answer);
            }
        }

        // Add each disjoint feedback group one turn later in the parent's histogram.
        for (pattern, group) in groups {
            if group.len() == 1 {
                tail::add(&mut counts, &[1]);
            } else if self.hard && four_greens(pattern) {
                tail::add(&mut counts, &vec![1; group.len()]);
            } else if group.len() == 2 || (group.len() <= 12 && self.has_direct_split(&group)) {
                tail::add(&mut counts, &[1, group.len() - 1]);
            } else {
                // The branch answers match the full pattern. Its probes only need the hints.
                let next;
                let legal = if self.hard {
                    let hints = Hints::new(d.words[guess], pattern);
                    next = legal
                        .iter()
                        .copied()
                        .filter(|&word| d.allows_guess(&hints, word))
                        .collect::<Vec<_>>();
                    &next
                } else {
                    legal
                };
                tail::add(&mut counts, &self.best_baseline(legal, group));
            }
        }
        counts
    }

    fn best_baseline(&mut self, legal: &[usize], answers: Vec<usize>) -> Vec<usize> {
        // Regular-mode guesses are fixed for this entire search.
        let key = (
            if self.hard {
                legal.to_vec()
            } else {
                Vec::new()
            },
            answers,
        );
        if let Some(counts) = self.memo.get(&key) {
            return counts.clone();
        }
        let answers = &key.1;
        let mut maximum = 0;
        let mut guesses = Vec::new();
        for &guess in legal {
            let patterns = self.dictionary.pattern_count(guess, answers);
            if patterns > maximum {
                maximum = patterns;
                guesses.clear();
            }
            if patterns == maximum {
                guesses.push(guess);
            }
        }

        // With at most one collision, every unsolved bucket is a singleton or a pair.
        let best = if answers.len() - maximum <= 1 {
            let hit = guesses.iter().any(|g| answers.binary_search(g).is_ok());
            direct_counts(usize::from(hit), maximum, answers.len())
        } else {
            guesses
                .into_iter()
                .map(|guess| self.baseline(legal, answers, guess, maximum))
                .min_by(|a, b| tail::compare(a, b))
                .unwrap()
        };
        self.memo.insert(key, best.clone());
        best
    }
}

// With at most one collision, every unsolved bucket is a singleton or pair.
fn direct_counts(hit: usize, patterns: usize, answers: usize) -> Vec<usize> {
    let mut counts = vec![hit];
    if patterns > hit {
        counts.push(patterns - hit);
    }
    if answers > patterns {
        counts.push(answers - patterns);
    }
    counts
}

struct Suggestion {
    guess: usize,
    patterns: usize,
    counts: Vec<usize>,
}

impl Search<'_> {
    fn candidates(&self, legal: &[usize], answers: &[usize], limit: usize) -> Vec<Suggestion> {
        let mut rows: Vec<_> = legal
            .iter()
            .map(|&guess| Suggestion {
                guess,
                patterns: self.dictionary.pattern_count(guess, answers),
                counts: Vec::new(),
            })
            .collect();
        if limit < rows.len() {
            let cutoff = rows
                .select_nth_unstable_by_key(limit - 1, |r| Reverse(r.patterns))
                .1
                .patterns;
            rows.retain(|r| r.patterns >= cutoff);
        }
        rows
    }

    fn ranked(&mut self, legal: &[usize], answers: &[usize], limit: usize) -> Vec<Suggestion> {
        let mut rows = self.candidates(legal, answers, limit);
        for r in &mut rows {
            r.counts = self.baseline(legal, answers, r.guess, r.patterns);
        }
        select(self.dictionary, &mut rows, limit);
        rows
    }
}

// Score every boundary tie before selecting, then visit promising guesses first.
fn select(dictionary: &Dictionary, rows: &mut Vec<Suggestion>, limit: usize) {
    let order = |a: &Suggestion, b: &Suggestion| {
        b.patterns
            .cmp(&a.patterns)
            .then_with(|| tail::compare(&a.counts, &b.counts))
            .then_with(|| {
                dictionary
                    .word_order(a.guess)
                    .cmp(&dictionary.word_order(b.guess))
            })
    };
    if limit < rows.len() {
        rows.select_nth_unstable_by(limit, order);
        rows.truncate(limit);
    }
    rows.sort_unstable_by(order);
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
        let d = Dictionary::new(
            words("array\ncivic\neerie\nslate\nsheep\nwheel\nsells"),
            vec![false, true, false, false, true, true, false],
        );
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
    fn baseline_breaks_pattern_ties_by_histogram() {
        // Both guesses split 24 answers into 14 groups and take 58 total turns.
        // TOWER solves every answer by turn three. LOUSY takes one fourth turn.
        let dictionary = Dictionary::new(words("adorn bosom brood cloak coupe crowd doing droit erode evoke floss lofty lousy mambo modal nylon polka polyp prior rouse shone snout tarot tower".replace(' ', "\n").as_str()),vec![true;24]);
        dictionary.prepare();
        let ids: Vec<_> = (0..24).collect();
        let mut search = Search {
            dictionary: &dictionary,
            hard: false,
            memo: Memo::new(),
            direct_splits: HashMap::new(),
        };
        let rows = search.ranked(&ids, &ids, 1);
        assert_eq!(dictionary.words()[rows[0].guess], *b"tower");
        assert_eq!(rows[0].counts, [1, 12, 11]);
        assert_eq!(search.baseline(&ids, &ids, 12, 14), [1, 13, 9, 1]);
    }

    #[test]
    fn baseline_counts_one_solve_per_turn_in_a_forced_family() {
        // Every legal guess can peel only its own answer from this family.
        let d = Dictionary::new(
            words("light\nmight\nnight\nright\nsight"),
            vec![false, true, false, true, true],
        );
        d.prepare();
        let ids = [0, 1, 2, 3, 4];
        let mut search = Search {
            dictionary: &d,
            hard: true,
            memo: Memo::new(),
            direct_splits: HashMap::new(),
        };
        let rows = search.ranked(&ids, &ids, ids.len());
        assert_eq!(rows.len(), 5);
        let order = [1, 3, 4, 0, 2];
        assert!(rows.iter().map(|row| row.guess).eq(order));
        let choices =
            tail::TailSearch::new(&d, true, std::num::NonZeroUsize::MIN).suggestions(&ids, &ids);
        assert!(choices.iter().map(|row| row.guess).eq(order));
        assert!(
            rows.iter()
                .all(|row| row.counts == [1, 1, 1, 1, 1] && row.patterns == 2)
        );
    }
}
