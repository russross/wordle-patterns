use super::Suggestion;
use super::{Dictionary, GREEN, Hints, four_greens};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::num::NonZeroUsize;
use std::rc::Rc;
use std::vec::IntoIter;

#[derive(Clone)]
pub struct Choice {
    pub guess: usize,
    pub counts: Vec<usize>,
}

type Board = (Option<Vec<usize>>, Vec<usize>, usize);
const DEFAULT_SUGGESTIONS: NonZeroUsize = NonZeroUsize::new(10).unwrap();

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Normal,
    Hard,
    Strict,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Metric {
    MinLong,
    MaxShort,
    MinMean,
    #[default]
    ShortWins,
}

#[derive(Clone, Copy)]
enum SearchLevel {
    Root,
    Continuation,
}

impl Metric {
    pub fn name(self) -> &'static str {
        match self {
            Self::MinLong => "minlong",
            Self::MaxShort => "maxshort",
            Self::MinMean => "minmean",
            Self::ShortWins => "shortwins",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        [
            Self::MinLong,
            Self::MaxShort,
            Self::MinMean,
            Self::ShortWins,
        ]
        .into_iter()
        .find(|metric| metric.name() == name)
    }

    fn compare(
        self,
        left: &[usize],
        right: &[usize],
        turns: usize,
        level: SearchLevel,
    ) -> Ordering {
        match self {
            Self::MinLong => compare(left, right),
            Self::MinMean => {
                // Both forecasts cover the same targets, so compare their weighted sums.
                let total = |counts: &[usize]| -> u64 {
                    counts
                        .iter()
                        .zip(1u64..)
                        .map(|(&n, turn)| n as u64 * turn)
                        .sum()
                };
                total(left).cmp(&total(right))
            }
            Self::MaxShort | Self::ShortWins => {
                let late = 6usize.saturating_sub(turns);
                if self == Self::ShortWins {
                    // Count every game beyond turn six equally before comparing shorter games.
                    let losses = |counts: &[usize]| counts.iter().skip(late).sum::<usize>();
                    let order = losses(left).cmp(&losses(right));
                    if !order.is_eq() {
                        return order;
                    }
                }
                let bin_order = |i| right.get(i).unwrap_or(&0).cmp(left.get(i).unwrap_or(&0));
                let immediate = bin_order(0);
                if matches!((self, level), (Self::MaxShort, SearchLevel::Continuation)) {
                    return (0..left.len().max(right.len()))
                        .map(bin_order)
                        .find(|order| !order.is_eq())
                        .unwrap_or(Ordering::Equal);
                }

                // Once the two-turn totals tie, each later bin determines
                // the difference in cumulative wins at that turn.
                let within_two = |counts: &[usize]| counts.iter().take(2).sum::<usize>();
                within_two(right).cmp(&within_two(left)).then_with(|| {
                    (2..left.len().max(right.len()))
                        .map(bin_order)
                        .find(|order| !order.is_eq())
                        .unwrap_or(immediate)
                })
            }
        }
    }
}

pub struct TailSearch<'a> {
    dictionary: &'a Dictionary,
    mode: Mode,
    shortlist: NonZeroUsize,
    metric: Metric,
    turns: usize,
    memo: HashMap<Board, Choice>,
    legal_scratch: Vec<usize>,
}

impl<'a> TailSearch<'a> {
    pub fn new(dictionary: &'a Dictionary, mode: Mode, shortlist: NonZeroUsize) -> Self {
        Self {
            dictionary,
            mode,
            shortlist,
            metric: Metric::MinLong,
            turns: 0,
            memo: HashMap::new(),
            legal_scratch: Vec::new(),
        }
    }

    pub fn with_scoring(mut self, metric: Metric, turns: usize) -> Self {
        self.metric = metric;
        self.turns = turns;
        self.memo.clear();
        self
    }

    fn legal_after(&mut self, legal: &Legal, guess: usize, pattern: u8) -> Legal {
        // Reuse the filter's temporary storage. The child owns a separate
        // slice so its parent and siblings can retain their legal pools.
        let scratch = &mut self.legal_scratch;
        let d = self.dictionary;
        match self.mode {
            Mode::Normal => return legal.clone(),
            Mode::Hard => {
                let hints = Hints::new(d.words[guess], pattern);
                scratch.extend(legal.iter().copied().filter(|&w| d.allows_guess(&hints, w)));
            }
            Mode::Strict => {
                scratch.extend(
                    legal
                        .iter()
                        .copied()
                        .filter(|&word| d.pattern(guess, word) == pattern),
                );
            }
        }
        let child = Rc::from(scratch.as_slice());
        scratch.clear();
        child
    }

    pub fn start(&mut self, legal: &[usize], answers: &[usize], guess: usize) -> Choice {
        let mut walk = Walk::default();
        walk.evaluate(self, legal.into(), answers, guess, None, None);
        while walk.step(self, &mut |_, _, _, _| {}) {}
        Choice {
            guess,
            counts: walk.result.unwrap(),
        }
    }

    pub fn suggestions(&mut self, legal: &[usize], answers: &[usize]) -> Vec<Choice> {
        self.suggestions_with_progress(legal, answers, DEFAULT_SUGGESTIONS, |_| {})
    }

    pub fn suggestions_with_progress(
        &mut self,
        legal: &[usize],
        answers: &[usize],
        suggestions: NonZeroUsize,
        mut preview: impl FnMut(&Choice),
    ) -> Vec<Choice> {
        let mut job = Job::plan(
            self.dictionary,
            legal.into(),
            answers.to_vec(),
            suggestions,
            false,
        );
        while job.advance(self, &mut preview).is_some() {}
        job.rows
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn opening_suggestions(
        &mut self,
        legal: &[usize],
        answers: &[usize],
        suggestions: NonZeroUsize,
        mut progress: impl FnMut(usize, usize, usize, usize, usize, usize),
    ) -> Vec<Choice> {
        let mut job = Job::plan(
            self.dictionary,
            legal.into(),
            answers.to_vec(),
            suggestions,
            false,
        );
        let mut rows = Vec::new();
        while job
            .advance_with_progress(self, |row| rows.push(row.clone()), &mut progress)
            .is_some()
        {}
        rows
    }
}

// Each tick represents 1%. Only frames crossing two or more ticks subdivide.
#[derive(Clone, Copy)]
struct Share(f64, f64);
impl Share {
    fn child(self, i: usize, n: usize) -> Self {
        let edge = |k| {
            if k == n {
                self.1
            } else {
                self.0 + (self.1 - self.0) * (k as f64) / (n as f64)
            }
        };
        Self(edge(i), edge(i + 1))
    }
    fn watched(self) -> bool {
        self.1.floor() - self.0.floor() >= 2.0
    }
}

type Legal = Rc<[usize]>;
type PlannedGuess = (Suggestion, Option<Share>);
pub(crate) struct Job {
    legal: Legal,
    answers: Vec<usize>,
    guesses: IntoIter<PlannedGuess>,
    pub(crate) rows: Vec<Choice>,
    walk: Walk,
    current: Option<PlannedGuess>,
    percent: f64,
}

impl Job {
    pub(crate) fn plan(
        dictionary: &Dictionary,
        legal: Rc<[usize]>,
        answers: Vec<usize>,
        suggestions: NonZeroUsize,
        watch: bool,
    ) -> Job {
        let candidates = match answers.as_slice() {
            [] => Vec::new(),
            &[guess] => vec![Suggestion { guess, patterns: 1 }],
            _ => dictionary.ranked(&legal, &answers, suggestions.get()),
        };
        Self::plan_candidates(legal, answers, candidates, watch)
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn plan_guess(
        legal: Legal,
        answers: Vec<usize>,
        guess: usize,
        patterns: usize,
    ) -> Job {
        let candidates = vec![Suggestion { guess, patterns }];
        Self::plan_candidates(legal, answers, candidates, true)
    }

    fn plan_candidates(
        legal: Legal,
        answers: Vec<usize>,
        candidates: Vec<Suggestion>,
        watch: bool,
    ) -> Job {
        // Allocate each root guess a share of progress proportional to its pattern count.
        let total: usize = candidates.iter().map(|r| r.patterns).sum();
        let mut completed = 0;
        let guesses = candidates
            .into_iter()
            .map(|candidate| {
                let start = completed;
                completed += candidate.patterns;
                let share = watch.then(|| {
                    Share(
                        100.0 * start as f64 / total as f64,
                        100.0 * completed as f64 / total as f64,
                    )
                });
                (candidate, share)
            })
            .collect::<Vec<_>>()
            .into_iter();
        Job {
            legal,
            answers,
            guesses,
            rows: Vec::new(),
            walk: Walk::default(),
            current: None,
            percent: 0.0,
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn candidates(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.guesses
            .as_slice()
            .iter()
            .map(|(r, _)| (r.guess, r.patterns))
    }

    pub(crate) fn advance(
        &mut self,
        search: &mut TailSearch,
        mut preview: impl FnMut(&Choice),
    ) -> Option<f64> {
        self.advance_with_progress(search, &mut preview, &mut |_, _, _, _, _, _| {})
    }

    fn advance_with_progress(
        &mut self,
        search: &mut TailSearch,
        mut preview: impl FnMut(&Choice),
        progress: &mut impl FnMut(usize, usize, usize, usize, usize, usize),
    ) -> Option<f64> {
        loop {
            let root = self
                .current
                .as_ref()
                .map(|(guess, _)| (self.rows.len(), guess.guess));
            if !self
                .walk
                .step(search, &mut |group_index, group_count, index, guess| {
                    if let Some((root_index, root_guess)) = root {
                        progress(
                            root_index,
                            root_guess,
                            group_index,
                            group_count,
                            index,
                            guess,
                        );
                    }
                })
            {
                if let Some((guess, share)) = self.current.take() {
                    let choice = Choice {
                        guess: guess.guess,
                        counts: self.walk.result.take().unwrap(),
                    };
                    preview(&choice);
                    self.rows.push(choice);
                    if let Some(share) = share {
                        self.percent = share.1;
                    }
                    return Some(self.percent);
                } else if let Some((guess, share)) = self.guesses.next() {
                    self.walk.evaluate(
                        search,
                        self.legal.clone(),
                        &self.answers,
                        guess.guess,
                        None,
                        share.filter(|s| s.watched()),
                    );
                    self.current = Some((guess, share));
                } else {
                    self.rows.sort_by(|a, b| {
                        search
                            .metric
                            .compare(&a.counts, &b.counts, search.turns, SearchLevel::Root)
                            .then_with(|| a.guess.cmp(&b.guess))
                    });
                    return None;
                }
            }
            if f64::from(self.walk.progress_ticks) > self.percent {
                self.percent = f64::from(self.walk.progress_ticks);
                return Some(self.percent);
            }
        }
    }
}

// The two loop frames retain their iterator and partial result across child calls.
enum Frame {
    Groups {
        legal: Legal,
        guess: usize,
        groups: IntoIter<(u8, Vec<usize>)>,
        counts: Vec<usize>,
        best: Option<Choice>,
        n: usize,
        share: Option<Share>,
    },
    Guesses {
        legal: Legal,
        key: Board,
        guesses: IntoIter<Suggestion>,
        best: Option<Choice>,
        n: usize,
        share: Option<Share>,
    },
    Add(Option<Share>),
    Consider(usize, Option<Share>),
}
#[derive(Default)]
struct Walk {
    stack: Vec<Frame>,
    result: Option<Vec<usize>>,
    progress_ticks: u16,
}

impl Walk {
    fn finish(&mut self, share: Option<Share>) {
        if let Some(s) = share {
            self.progress_ticks = s.1 as u16;
        }
    }
    fn evaluate(
        &mut self,
        search: &mut TailSearch,
        legal: Legal,
        answers: &[usize],
        guess: usize,
        best: Option<Choice>,
        share: Option<Share>,
    ) {
        let d = search.dictionary;
        let row = d.row(guess);
        let mut sizes = [0usize; GREEN as usize + 1];
        for &answer in answers {
            sizes[usize::from(row[answer])] += 1;
        }

        let mut counts = vec![sizes[usize::from(GREEN)]];
        let unsolved = &sizes[..usize::from(GREEN)];
        if unsolved.iter().all(|&size| size <= 1) {
            let remaining = answers.len() - counts[0];
            if remaining != 0 {
                counts.push(remaining);
            }
            self.result = Some(counts);
            return;
        }

        // Singleton groups need no answer list. Keep their place in the
        // traversal so they retain the same share of the progress display.
        let mut groups = Vec::new();
        let mut indices = [0; GREEN as usize];
        for (pattern, &size) in unsolved.iter().enumerate() {
            if size != 0 {
                indices[pattern] = groups.len();
                groups.push((
                    pattern as u8,
                    Vec::with_capacity(if size > 1 { size } else { 0 }),
                ));
            }
        }
        for &answer in answers {
            let pattern = usize::from(row[answer]);
            if pattern != usize::from(GREEN) && sizes[pattern] > 1 {
                groups[indices[pattern]].1.push(answer);
            }
        }
        groups.sort_unstable_by_key(|(pattern, group)| {
            (std::cmp::Reverse(group.len().max(1)), *pattern)
        });
        self.stack.push(Frame::Groups {
            legal,
            guess,
            n: groups.len(),
            groups: groups.into_iter(),
            counts,
            best,
            share,
        });
    }

    fn choose(
        &mut self,
        search: &mut TailSearch,
        legal: Legal,
        answers: Vec<usize>,
        share: Option<Share>,
    ) {
        // Normal uses a fixed legal pool within this search. Strict can
        // reconstruct its legal pool from the key when it equals the answers.
        let store_legal = search.mode != Mode::Normal
            && (search.mode != Mode::Strict || legal.as_ref() != answers.as_slice());
        // Only ShortWins depends on the number of turns already played.
        let turns = if search.metric == Metric::ShortWins {
            search.turns
                + self
                    .stack
                    .iter()
                    .filter(|frame| matches!(frame, Frame::Add(_)))
                    .count()
        } else {
            0
        };
        let key = (store_legal.then(|| legal.to_vec()), answers, turns);
        if let Some(choice) = search.memo.get(&key) {
            self.result = Some(choice.counts.clone());
            return;
        }
        let guesses = search
            .dictionary
            .ranked(&legal, &key.1, search.shortlist.get());
        self.stack.push(Frame::Guesses {
            legal,
            key,
            n: guesses.len(),
            guesses: guesses.into_iter(),
            best: None,
            share,
        });
    }

    fn step(
        &mut self,
        search: &mut TailSearch,
        progress: &mut impl FnMut(usize, usize, usize, usize),
    ) -> bool {
        // The root group iterator has already advanced to the active feedback group.
        let group = match self.stack.as_slice() {
            [
                Frame::Groups { groups, n, .. },
                Frame::Add(_),
                Frame::Guesses { .. },
            ] => Some((*n - groups.len(), *n)),
            _ => None,
        };
        // Consume a returned histogram before moving the parent iterator.
        let Some(frame) = self.stack.last_mut() else {
            return false;
        };
        match frame {
            Frame::Add(_) => {
                let Some(Frame::Add(share)) = self.stack.pop() else {
                    unreachable!()
                };
                let Some(Frame::Groups { counts, .. }) = self.stack.last_mut() else {
                    unreachable!()
                };
                add(counts, &self.result.take().unwrap());
                self.finish(share);
            }
            Frame::Consider(..) => {
                let Some(Frame::Consider(guess, share)) = self.stack.pop() else {
                    unreachable!()
                };
                let Some(Frame::Guesses { best, key, .. }) = self.stack.last_mut() else {
                    unreachable!()
                };
                if let Some(counts) = self.result.take()
                    && best.as_ref().is_none_or(|old| {
                        search
                            .metric
                            .compare(&counts, &old.counts, key.2, SearchLevel::Continuation)
                            .then_with(|| guess.cmp(&old.guess))
                            .is_lt()
                    })
                {
                    *best = Some(Choice { guess, counts });
                }
                self.finish(share);
            }
            Frame::Groups {
                legal,
                guess,
                groups,
                counts,
                best,
                n,
                share,
            } => {
                if search.metric == Metric::MinLong
                    && best
                        .as_ref()
                        .is_some_and(|old| compare(counts, &old.counts).is_gt())
                {
                    self.stack.pop();
                    self.result = None;
                    return true;
                }
                let Some((pattern, group)) = groups.next() else {
                    self.result = Some(std::mem::take(counts));
                    self.stack.pop();
                    return true;
                };
                let child = share.map(|s| s.child(*n - groups.len() - 1, *n));
                if group.is_empty() {
                    add(counts, &[1]);
                } else if search.mode != Mode::Normal && four_greens(pattern) {
                    add(counts, &vec![1; group.len()]);
                } else if let [first, second] = group.as_slice()
                    && matches!(search.metric, Metric::MinLong | Metric::MinMean)
                    && first != second
                    && child.is_none_or(|s| !s.watched())
                    && legal.binary_search(first).is_ok()
                    && legal.binary_search(second).is_ok()
                {
                    // Either answer gives the best possible histogram and
                    // outranks a probe with two unsolved singleton outcomes.
                    add(counts, &[1, 1]);
                } else {
                    // Filter the guess pool separately from the scored answer group.
                    // In Mixed + Strict, a long-list guess can still match the feedback.
                    let next = search.legal_after(legal, *guess, pattern);
                    self.stack.push(Frame::Add(child));
                    self.choose(search, next, group, child.filter(|s| s.watched()));
                    return true;
                }
                self.finish(child);
            }
            Frame::Guesses {
                legal,
                key,
                guesses,
                best,
                n,
                share,
            } => {
                let Some(candidate) = guesses.next() else {
                    let choice = best.take().expect("a possible answer makes progress");
                    self.result = Some(choice.counts.clone());
                    search.memo.insert(std::mem::take(key), choice);
                    self.stack.pop();
                    return true;
                };
                let child = share.map(|s| s.child(*n - guesses.len() - 1, *n));
                let guess = candidate.guess;
                let answers = &key.1;
                if candidate.patterns == 1
                    || search.metric == Metric::MinLong
                        && best.as_ref().is_some_and(|old| {
                            let hit = usize::from(answers.binary_search(&guess).is_ok());
                            let bound = [
                                hit,
                                candidate.patterns - hit,
                                answers.len() - candidate.patterns,
                            ];
                            let len = if bound[2] == 0 { 2 } else { 3 };
                            !compare(&bound[..len], &old.counts)
                                .then_with(|| guess.cmp(&old.guess))
                                .is_lt()
                        })
                {
                    self.finish(child);
                    return true;
                }
                if let Some((group_index, group_count)) = group {
                    progress(group_index, group_count, *n - guesses.len() - 1, guess);
                }
                let (legal, answers, best) = (legal.clone(), answers.clone(), best.clone());
                self.stack.push(Frame::Consider(guess, child));
                self.evaluate(
                    search,
                    legal,
                    &answers,
                    guess,
                    best,
                    child.filter(|s| s.watched()),
                );
            }
        }
        true
    }
}

pub(super) fn compare(left: &[usize], right: &[usize]) -> Ordering {
    left.len()
        .cmp(&right.len())
        .then_with(|| left.iter().rev().cmp(right.iter().rev()))
}

pub(super) fn add(counts: &mut Vec<usize>, continuation: &[usize]) {
    counts.resize(counts.len().max(continuation.len() + 1), 0);
    for (total, count) in counts[1..].iter_mut().zip(continuation) {
        *total += count;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words;

    #[test]
    fn scoring_metrics_distinguish_probes_means_and_the_turn_limit() {
        let probe = [0, 3];
        let answer = [1, 1, 1];
        assert!(
            Metric::MaxShort
                .compare(&probe, &answer, 0, SearchLevel::Root)
                .is_lt()
        );
        assert!(
            Metric::MinMean
                .compare(&probe, &[1, 2], 0, SearchLevel::Root)
                .is_gt()
        );

        for metric in [Metric::MaxShort, Metric::ShortWins] {
            assert!(
                metric
                    .compare(&probe, &[1, 2], 0, SearchLevel::Root)
                    .is_gt()
            );
        }

        let late = [0, 2, 0, 0, 0, 0, 1];
        let early = [0, 1, 2];
        assert!(
            Metric::MaxShort
                .compare(&late, &early, 0, SearchLevel::Root)
                .is_lt()
        );
        assert!(
            Metric::ShortWins
                .compare(&late, &early, 0, SearchLevel::Root)
                .is_gt()
        );
        assert!(
            Metric::ShortWins
                .compare(&probe, &answer, 3, SearchLevel::Root)
                .is_lt()
        );
        assert!(
            Metric::ShortWins
                .compare(&probe, &[1, 2], 5, SearchLevel::Root)
                .is_gt()
        );
    }

    #[test]
    fn short_wins_counts_all_losses_before_favoring_short_games() {
        // After three guesses, the third bin is turn six and the fourth is turn seven.
        let one_loss = [0, 0, 2, 0, 1];
        let two_losses = [1, 0, 0, 2];
        let one_loss_with_immediate_solve = [1, 0, 1, 1];

        for level in [SearchLevel::Root, SearchLevel::Continuation] {
            assert!(
                Metric::ShortWins
                    .compare(&one_loss, &two_losses, 3, level)
                    .is_lt()
            );
            assert!(
                Metric::ShortWins
                    .compare(&one_loss_with_immediate_solve, &one_loss, 3, level)
                    .is_lt()
            );
        }
    }

    #[test]
    fn short_game_metrics_rank_answers_above_probes_with_two_targets() {
        let dictionary = Dictionary::new(words("bacon\nbatch\ncatch"));
        dictionary.prepare();
        for metric in [Metric::MaxShort, Metric::ShortWins] {
            let mut search = TailSearch::new(&dictionary, Mode::Normal, NonZeroUsize::MIN)
                .with_scoring(metric, 1);
            let rows = search.suggestions(&[0, 1, 2], &[1, 2]);
            assert_eq!(
                rows.iter().map(|row| row.guess).collect::<Vec<_>>(),
                [1, 2, 0]
            );
        }
    }

    #[test]
    fn maxshort_counts_immediate_wins_in_continuations() {
        let dictionary = Dictionary::new(words("bacon\nbatch\ncatch\nsissy"));
        dictionary.prepare();
        let effort = NonZeroUsize::new(4).unwrap();
        let mut search =
            TailSearch::new(&dictionary, Mode::Normal, effort).with_scoring(Metric::MaxShort, 2);

        // Sissy leaves both answers. Bacon separates them, but guessing
        // either answer can solve the game one turn sooner.
        let choice = search.start(&[0, 1, 2, 3], &[1, 2], 3);
        assert_eq!(choice.counts, [0, 1, 1]);
    }

    #[test]
    fn longest_games_dominate_the_histogram_order() {
        assert!(compare(&[0, 0, 3], &[2, 0, 0, 1]).is_lt());
        assert!(compare(&[0, 2, 1], &[1, 0, 2]).is_lt());
    }

    #[test]
    fn every_root_guess_is_scored_once_at_selected_effort() {
        let d = Dictionary::new(words("batch\ncatch\nchamp\nhatch\nmatch\npatch"));
        d.prepare();
        let legal = [0, 1, 2, 3, 4, 5];
        let answers = [0, 1, 3, 4, 5];
        for width in [1, 2, 6] {
            let effort = NonZeroUsize::new(width).unwrap();
            let suggestions = NonZeroUsize::new(3).unwrap();
            let roots = d.ranked(&legal, &answers, suggestions.get());
            let mut search = TailSearch::new(&d, Mode::Normal, effort);
            let mut previews = Vec::new();
            let rows = search.suggestions_with_progress(&legal, &answers, suggestions, |choice| {
                previews.push(choice.clone())
            });
            assert!(
                previews
                    .iter()
                    .map(|c| c.guess)
                    .eq(roots.iter().map(|r| r.guess))
            );
            assert_eq!(rows.len(), suggestions.get());
            for choice in previews {
                let expected =
                    TailSearch::new(&d, Mode::Normal, effort).start(&legal, &answers, choice.guess);
                assert_eq!(choice.counts, expected.counts);
            }
        }
    }

    #[test]
    fn opening_progress_reports_root_and_first_continuation() {
        let d = Dictionary::new(words("batch\ncatch\nhatch\nmatch\npatch"));
        d.prepare();
        let legal = [0, 1, 2, 3, 4];
        let count = NonZeroUsize::new(3).unwrap();
        let roots = d.ranked(&legal, &legal, count.get());
        let mut events = Vec::new();
        let rows = TailSearch::new(&d, Mode::Normal, count).opening_suggestions(
            &legal,
            &legal,
            count,
            |root_index, root, group_index, group_count, child_index, child| {
                events.push((
                    root_index,
                    root,
                    group_index,
                    group_count,
                    child_index,
                    child,
                ));
            },
        );
        assert_eq!(rows.len(), 3);
        assert!(!events.is_empty());
        for (root_index, root, group_index, group_count, child_index, child) in events {
            assert_eq!(root, roots[root_index].guess);
            let groups: std::collections::HashSet<_> = legal
                .iter()
                .map(|&answer| d.pattern(root, answer))
                .filter(|&pattern| pattern != GREEN)
                .collect();
            assert_eq!(group_count, groups.len());
            assert!((1..=group_count).contains(&group_index));
            assert!(child_index < count.get());
            assert!(legal.contains(&child));
        }
    }

    #[test]
    fn one_candidate_uses_the_baseline_choice() {
        // An answer guess can only peel one word off the family. CHAMP distinguishes
        // three remaining initials at once and has no direct hit.
        let d = Dictionary::new(words("batch\ncatch\nhatch\nmatch\npatch\nchamp"));
        d.prepare();
        let answers = [0, 1, 2, 3, 4];
        let legal = [0, 1, 2, 3, 4, 5];
        let baseline = d.ranked(&legal, &answers, 1)[0].guess;
        let choice = TailSearch::new(&d, Mode::Hard, NonZeroUsize::MIN)
            .suggestions(&legal, &answers)
            .remove(0);
        assert_eq!(choice.guess, baseline);
        assert_eq!(choice.guess, 5);
        assert_eq!(choice.counts.iter().sum::<usize>(), answers.len());
        assert!(choice.counts.len() < answers.len());
    }

    #[test]
    fn strict_search_excludes_probes_at_the_root_and_in_feedback_groups() {
        let d = Dictionary::new(words("batch\ncatch\nchamp\nhatch\nmatch\npatch\nreeds"));
        d.prepare();
        let answers = [0, 1, 3, 4, 5, 6];
        let mut search = TailSearch::new(&d, Mode::Strict, NonZeroUsize::MIN);
        let mut guesses: Vec<_> = search
            .suggestions(&answers, &answers)
            .into_iter()
            .map(|choice| choice.guess)
            .collect();
        guesses.sort_unstable();
        assert_eq!(guesses, answers);

        // REEDS leaves a family of five answers. CHAMP would split that family,
        // but Strict must solve it by trying the remaining answers one at a time.
        assert_eq!(search.start(&answers, &answers, 6).counts, [1; 6]);

        // A separate guess pool can include CHAMP in Mixed. The probe fits the
        // feedback from REEDS and can split the family on the next turn.
        let mixed = [0, 1, 2, 3, 4, 5, 6];
        let choice = search.start(&mixed, &answers, 6);
        assert_eq!(choice.counts.iter().sum::<usize>(), answers.len());
        assert!(choice.counts.len() < answers.len());
    }
}
