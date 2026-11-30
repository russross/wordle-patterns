use super::Suggestion;
use super::{Dictionary, GREEN, Hints, Memo, Search, four_greens};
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

type Board = (Vec<usize>, Vec<usize>);
const DISPLAY_LIMIT: usize = 20;

pub struct TailSearch<'a> {
    ranker: Search<'a>,
    shortlist: NonZeroUsize,
    memo: HashMap<Board, Choice>,
}

impl<'a> TailSearch<'a> {
    pub fn new(dictionary: &'a Dictionary, hard: bool, shortlist: NonZeroUsize) -> Self {
        Self {
            ranker: Search {
                dictionary,
                hard,
                memo: Memo::new(),
                direct_splits: HashMap::new(),
            },
            shortlist,
            memo: HashMap::new(),
        }
    }

    pub fn start(&mut self, legal: &[usize], answers: &[usize], guess: usize) -> Choice {
        let mut walk = Walk::default();
        walk.evaluate(self, legal.into(), answers, guess, None, None);
        while walk.step(self) {}
        Choice {
            guess,
            counts: walk.result.unwrap(),
        }
    }

    pub fn suggestions(&mut self, legal: &[usize], answers: &[usize]) -> Vec<Choice> {
        self.suggestions_with_progress(legal, answers, |_| {})
    }

    pub fn suggestions_with_progress(
        &mut self,
        legal: &[usize],
        answers: &[usize],
        mut preview: impl FnMut(&Choice),
    ) -> Vec<Choice> {
        let mut job = self.plan(legal.into(), answers.to_vec(), false);
        while job.advance(self, &mut preview, |_| {}).is_some() {}
        job.rows
    }

    pub(crate) fn plan(&mut self, legal: Rc<[usize]>, answers: Vec<usize>, watch: bool) -> Job {
        let limit = self.shortlist.get().max(DISPLAY_LIMIT.min(answers.len()));
        let mut candidates = if answers.len() > 1 {
            self.ranker.candidates(&legal, &answers, limit)
        } else {
            Vec::new()
        };
        candidates.retain(|r| r.patterns > 1);
        candidates.sort_unstable_by_key(|r| {
            (
                std::cmp::Reverse(r.patterns),
                self.ranker.dictionary.word_order(r.guess),
            )
        });

        // Pattern counts already determine the total weights of the selected
        // slots, even when histogram tie-breaks will change their occupants.
        let width = self.shortlist.get();
        let baseline_weight = candidates.iter().map(|r| r.patterns as f64).sum::<f64>();
        let refine_weight = if width == 1 {
            0.0
        } else {
            candidates
                .iter()
                .take(width)
                .map(|r| r.patterns as f64)
                .sum::<f64>()
                * (width as f64).powi(2)
        };
        let unit = if watch && baseline_weight > 0.0 {
            100.0 / (baseline_weight + refine_weight)
        } else {
            0.0
        };
        let rows = if let [guess] = answers[..] {
            vec![Choice {
                guess,
                counts: vec![1],
            }]
        } else {
            Vec::new()
        };
        Job {
            legal,
            answers,
            candidates,
            scored: 0,
            selected: false,
            unit,
            position: 0.0,
            guesses: Vec::new().into_iter(),
            rows,
            walk: Walk::default(),
            current: None,
            percent: 0.0,
        }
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
type PlannedGuess = (usize, Option<Share>);
pub(crate) struct Job {
    legal: Legal,
    answers: Vec<usize>,
    candidates: Vec<Suggestion>,
    scored: usize,
    selected: bool,
    unit: f64,
    position: f64,
    guesses: IntoIter<PlannedGuess>,
    pub(crate) rows: Vec<Choice>,
    walk: Walk,
    current: Option<PlannedGuess>,
    percent: f64,
}

impl Job {
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn candidates(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.candidates.iter().map(|r| (r.guess, r.patterns))
    }

    pub(crate) fn advance(
        &mut self,
        search: &mut TailSearch,
        mut preview: impl FnMut(&Choice),
        mut selection: impl FnMut(&Self),
    ) -> Option<f64> {
        // Each baseline histogram is usable immediately. Yield after it even
        // when its estimated work does not cross a percentage boundary.
        if let Some(r) = self.candidates.get_mut(self.scored) {
            r.counts = search
                .ranker
                .baseline(&self.legal, &self.answers, r.guess, r.patterns);
            preview(&Choice {
                guess: r.guess,
                counts: r.counts.clone(),
            });
            self.scored += 1;
            self.position += self.unit * r.patterns as f64;
            self.percent = if self.scored == self.candidates.len()
                && search.shortlist.get() == 1
                && self.unit > 0.0
            {
                100.0
            } else {
                self.position
            };
            return Some(self.percent);
        }
        if !self.selected {
            let width = search.shortlist.get();
            super::select(
                search.ranker.dictionary,
                &mut self.candidates,
                width.max(DISPLAY_LIMIT.min(self.answers.len())),
            );
            self.selected = true;
            selection(self);
            let mut guesses = Vec::new();
            for (i, r) in self.candidates.drain(..).enumerate() {
                if i < width && width > 1 {
                    let start = self.position;
                    self.position += self.unit * (width as f64).powi(2) * r.patterns as f64;
                    let end = if i + 1 == width.min(self.scored) {
                        100.0
                    } else {
                        self.position
                    };
                    guesses.push((r.guess, (self.unit > 0.0).then_some(Share(start, end))));
                } else {
                    self.rows.push(Choice {
                        guess: r.guess,
                        counts: r.counts,
                    });
                }
            }
            self.guesses = guesses.into_iter();
            return Some(self.percent);
        }

        loop {
            if !self.walk.step(search) {
                if let Some((guess, share)) = self.current.take() {
                    let choice = Choice {
                        guess,
                        counts: self.walk.result.take().unwrap(),
                    };
                    preview(&choice);
                    self.rows.push(choice);
                    if let Some(share) = share {
                        self.percent = share.1;
                    }
                    return Some(self.percent);
                } else if let Some((guess, share)) = self.guesses.next() {
                    self.current = Some((guess, share));
                    self.walk.evaluate(
                        search,
                        self.legal.clone(),
                        &self.answers,
                        guess,
                        None,
                        share.filter(|s| s.watched()),
                    );
                } else {
                    let dictionary = search.ranker.dictionary;
                    self.rows.sort_by(|a, b| {
                        compare(&a.counts, &b.counts).then_with(|| {
                            dictionary
                                .word_order(a.guess)
                                .cmp(&dictionary.word_order(b.guess))
                        })
                    });
                    self.rows.truncate(DISPLAY_LIMIT.min(self.answers.len()));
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
        let d = search.ranker.dictionary;
        let mut groups = HashMap::<u8, Vec<usize>>::new();
        for &answer in answers {
            groups
                .entry(d.pattern(guess, answer))
                .or_default()
                .push(answer);
        }
        let mut counts = vec![groups.remove(&GREEN).map_or(0, |group| group.len())];
        // One answer from each bucket is solved next turn. Pairs contribute one later solve.
        if groups.values().all(|group| group.len() <= 2) {
            let pairs = answers.len() - counts[0] - groups.len();
            if !groups.is_empty() {
                counts.push(groups.len());
            }
            if pairs > 0 {
                counts.push(pairs);
            }
            self.result = Some(counts);
            return;
        }
        let mut groups: Vec<_> = groups.into_iter().collect();
        groups.sort_unstable_by_key(|(pattern, group)| (std::cmp::Reverse(group.len()), *pattern));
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
        let key = (
            if search.ranker.hard {
                legal.to_vec()
            } else {
                Vec::new()
            },
            answers,
        );
        if let Some(choice) = search.memo.get(&key) {
            self.result = Some(choice.counts.clone());
            return;
        }
        let width = search.shortlist.get();
        let guesses = search.ranker.ranked(&legal, &key.1, width);
        self.stack.push(Frame::Guesses {
            legal,
            key,
            n: guesses.len(),
            guesses: guesses.into_iter(),
            best: None,
            share,
        });
    }

    fn step(&mut self, search: &mut TailSearch) -> bool {
        // Consume a returned histogram before moving the parent iterator.
        let dictionary = search.ranker.dictionary;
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
                let Some(Frame::Guesses { best, .. }) = self.stack.last_mut() else {
                    unreachable!()
                };
                if let Some(counts) = self.result.take()
                    && best.as_ref().is_none_or(|old| {
                        compare(&counts, &old.counts)
                            .then_with(|| {
                                dictionary
                                    .word_order(guess)
                                    .cmp(&dictionary.word_order(old.guess))
                            })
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
                if best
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
                if group.len() == 1 {
                    add(counts, &[1]);
                } else if search.ranker.hard && four_greens(pattern) {
                    add(counts, &vec![1; group.len()]);
                } else if group.len() == 2 || search.ranker.has_direct_split(&group) {
                    add(counts, &[1, group.len() - 1]);
                } else {
                    let d = search.ranker.dictionary;
                    let next = if search.ranker.hard {
                        let hints = Hints::new(d.words[*guess], pattern);
                        legal
                            .iter()
                            .copied()
                            .filter(|&w| d.allows_guess(&hints, w))
                            .collect()
                    } else {
                        legal.clone()
                    };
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
                    || best.as_ref().is_some_and(|old| {
                        let hit = usize::from(answers.binary_search(&guess).is_ok());
                        let bound = [
                            hit,
                            candidate.patterns - hit,
                            answers.len() - candidate.patterns,
                        ];
                        let len = if bound[2] == 0 { 2 } else { 3 };
                        !compare(&bound[..len], &old.counts)
                            .then_with(|| {
                                dictionary
                                    .word_order(guess)
                                    .cmp(&dictionary.word_order(old.guess))
                            })
                            .is_lt()
                    })
                {
                    self.finish(child);
                    return true;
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
    fn longest_games_dominate_the_histogram_order() {
        assert!(compare(&[0, 0, 3], &[2, 0, 0, 1]).is_lt());
        assert!(compare(&[0, 2, 1], &[1, 0, 2]).is_lt());
    }

    #[test]
    fn one_candidate_uses_the_baseline_choice() {
        // An answer guess can only peel one word off the family. CHAMP distinguishes
        // three remaining initials at once and has no direct hit.
        let d = Dictionary::new(
            words("batch\ncatch\nchamp\nhatch\nmatch\npatch"),
            vec![true, true, false, true, true, true],
        );
        d.prepare();
        let answers = [0, 1, 3, 4, 5];
        let legal = [0, 1, 2, 3, 4, 5];
        let mut ranker = Search {
            dictionary: &d,
            hard: true,
            memo: Memo::new(),
            direct_splits: HashMap::new(),
        };
        let baseline = ranker.ranked(&legal, &answers, 1)[0].guess;
        let choice = TailSearch::new(&d, true, NonZeroUsize::MIN)
            .suggestions(&legal, &answers)
            .remove(0);
        assert_eq!(choice.guess, baseline);
        assert_eq!(choice.guess, 2);
        assert_eq!(choice.counts.iter().sum::<usize>(), answers.len());
        assert!(choice.counts.len() < answers.len());
    }
}
