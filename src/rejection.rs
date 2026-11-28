use super::{Dictionary, GREEN, Hints, Memo, Search};
use std::collections::HashMap;
use std::num::NonZeroUsize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Score {
    pub(super) missed: usize,
    pub(super) total: usize,
}

#[derive(Clone, Copy)]
pub(super) struct Choice {
    pub(super) guess: usize,
    pub(super) score: Score,
}

// The same board can be reached with different numbers of guesses left.
type Board = (Vec<usize>, Vec<usize>, usize);

pub(super) struct Repair<'a> {
    search: Search<'a>,
    limit: NonZeroUsize,
    baseline: HashMap<Board, Choice>,
    repaired: HashMap<Board, Choice>,
}

impl<'a> Repair<'a> {
    pub(super) fn new(dictionary: &'a Dictionary, hard: bool, limit: NonZeroUsize) -> Self {
        Self {
            search: Search {
                dictionary,
                hard,
                memo: Memo::new(),
            },
            limit,
            baseline: HashMap::new(),
            repaired: HashMap::new(),
        }
    }

    pub(super) fn choose(
        &mut self,
        legal: &[usize],
        answers: &[usize],
        remaining: usize,
    ) -> Choice {
        let baseline = self.baseline(legal, answers, remaining);
        if baseline.score.missed == 0 || remaining == 0 || answers.len() == 1 {
            return baseline;
        }
        let key = (legal.to_vec(), answers.to_vec(), remaining);
        if let Some(&choice) = self.repaired.get(&key) {
            return choice;
        }

        // Repair the original guess's children before replacing any guess at this board.
        let mut best = Choice {
            guess: baseline.guess,
            score: self.evaluate(legal, answers, baseline.guess, remaining, true),
        };
        let candidates = self.search.ranked(legal, answers, self.limit.get());
        for row in candidates {
            if row.guess == baseline.guess || row.patterns == 1 {
                continue;
            }
            let score = self.evaluate(legal, answers, row.guess, remaining, true);
            if score < best.score {
                best = Choice {
                    guess: row.guess,
                    score,
                };
            }
        }
        self.repaired.insert(key, best);
        best
    }

    fn baseline(&mut self, legal: &[usize], answers: &[usize], remaining: usize) -> Choice {
        if let [answer] = *answers {
            return Choice {
                guess: answer,
                score: Score {
                    missed: usize::from(remaining == 0),
                    total: 1,
                },
            };
        }
        let key = (legal.to_vec(), answers.to_vec(), remaining);
        if let Some(&choice) = self.baseline.get(&key) {
            return choice;
        }

        // Materialize the baseline policy through every feedback branch, including late solves.
        let guess = self.search.ranked(legal, answers, 1)[0].guess;
        let score = self.evaluate(legal, answers, guess, remaining, false);
        let choice = Choice { guess, score };
        self.baseline.insert(key, choice);
        choice
    }

    fn evaluate(
        &mut self,
        legal: &[usize],
        answers: &[usize],
        guess: usize,
        remaining: usize,
        repair: bool,
    ) -> Score {
        let d = self.search.dictionary;
        let mut score = Score {
            missed: 0,
            total: answers.len(),
        };
        let mut groups = HashMap::<u8, Vec<usize>>::new();
        for &answer in answers {
            let pattern = d.pattern(guess, answer);
            if pattern != GREEN {
                groups.entry(pattern).or_default().push(answer);
            } else if remaining == 0 {
                score.missed += 1;
            }
        }

        for (pattern, group) in groups {
            let next = if self.search.hard && group.len() > 1 {
                let hints = Hints::new(d.words[guess], pattern);
                legal
                    .iter()
                    .copied()
                    .filter(|&word| hints.allows(d.words[word]))
                    .collect()
            } else {
                legal.to_vec()
            };
            let left = remaining.saturating_sub(1);
            let child = if repair {
                self.choose(&next, &group, left)
            } else {
                self.baseline(&next, &group, left)
            };
            score.missed += child.score.missed;
            score.total += child.score.total;
        }
        score
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words;

    #[test]
    fn counts_late_solves_using_the_remaining_turn_budget() {
        // Every guess in this family solves one answer and leaves the other answers tied.
        let d = Dictionary {
            words: words("light\nmight\nnight"),
            short: vec![true; 3],
        };
        let ids = [0, 1, 2];
        let mut repair = Repair::new(&d, true, NonZeroUsize::new(10).unwrap());
        assert_eq!(
            repair.choose(&ids, &ids, 3).score,
            Score {
                missed: 0,
                total: 6
            }
        );
        assert_eq!(
            repair.choose(&ids, &ids, 2).score,
            Score {
                missed: 1,
                total: 6
            }
        );
        assert_eq!(
            repair.choose(&ids, &ids, 0).score,
            Score {
                missed: 3,
                total: 6
            }
        );
    }
}
