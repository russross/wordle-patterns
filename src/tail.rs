use super::{Dictionary, GREEN, Hints, Memo, Search};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::num::NonZeroUsize;

#[derive(Clone)]
pub(super) struct Choice {
    pub(super) guess: usize,
    pub(super) counts: Vec<usize>,
}

type Board = (Vec<usize>, Vec<usize>);

pub(super) struct TailSearch<'a> {
    ranker: Search<'a>,
    shortlist: NonZeroUsize,
    memo: HashMap<Board, Choice>,
}

impl<'a> TailSearch<'a> {
    pub(super) fn new(dictionary: &'a Dictionary, hard: bool, shortlist: NonZeroUsize) -> Self {
        Self {
            ranker: Search {
                dictionary,
                hard,
                memo: Memo::new(),
            },
            shortlist,
            memo: HashMap::new(),
        }
    }

    pub(super) fn start(&mut self, legal: &[usize], answers: &[usize], guess: usize) -> Choice {
        // A specified opener is scored even if it creates only one feedback bucket.
        let counts = self.evaluate(legal, answers, guess, None).unwrap();
        Choice { guess, counts }
    }

    pub(super) fn choose(&mut self, legal: &[usize], answers: &[usize]) -> Choice {
        if let [guess] = *answers {
            return Choice {
                guess,
                counts: vec![1],
            };
        }
        let key = (legal.to_vec(), answers.to_vec());
        if let Some(choice) = self.memo.get(&key) {
            return choice.clone();
        }

        // The baseline supplies the same fixed-width shortlist at every board.
        let guesses = self.ranker.ranked(legal, answers, self.shortlist.get());

        let mut best: Option<Choice> = None;
        for candidate in guesses {
            // A non-splitting guess would add a turn with no progress.
            if candidate.patterns == 1 {
                continue;
            }
            let guess = candidate.guess;
            let Some(counts) = self.evaluate(legal, answers, guess, best.as_ref()) else {
                continue;
            };
            let better = best.as_ref().is_none_or(|old| {
                compare(&counts, &old.counts)
                    .then(guess.cmp(&old.guess))
                    .is_lt()
            });
            if better {
                best = Some(Choice { guess, counts });
            }
        }
        let best = best.expect("a possible answer makes progress");
        self.memo.insert(key, best.clone());
        best
    }

    fn evaluate(
        &mut self,
        legal: &[usize],
        answers: &[usize],
        guess: usize,
        best: Option<&Choice>,
    ) -> Option<Vec<usize>> {
        let d = self.ranker.dictionary;
        let mut groups = HashMap::<u8, Vec<usize>>::new();
        for &answer in answers {
            groups
                .entry(d.pattern(guess, answer))
                .or_default()
                .push(answer);
        }
        let mut counts = vec![groups.remove(&GREEN).map_or(0, |group| group.len())];
        let mut groups: Vec<_> = groups.into_iter().collect();
        groups.sort_unstable_by_key(|(pattern, group)| (std::cmp::Reverse(group.len()), *pattern));
        for (pattern, group) in groups {
            if group.len() == 1 {
                add(&mut counts, &[1]);
            } else {
                let next;
                let legal = if self.ranker.hard {
                    let hints = Hints::new(d.words[guess], pattern);
                    next = legal
                        .iter()
                        .copied()
                        .filter(|&word| hints.allows(d.words[word]))
                        .collect::<Vec<_>>();
                    &next
                } else {
                    legal
                };
                add(&mut counts, &self.choose(legal, &group).counts);
            }
            // The remaining groups can only add solves to the histogram.
            if best.is_some_and(|old| compare(&counts, &old.counts).is_gt()) {
                return None;
            }
        }
        Some(counts)
    }
}

fn compare(left: &[usize], right: &[usize]) -> Ordering {
    left.len()
        .cmp(&right.len())
        .then_with(|| left.iter().rev().cmp(right.iter().rev()))
}

fn add(counts: &mut Vec<usize>, continuation: &[usize]) {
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
        let d = Dictionary {
            words: words("batch\ncatch\nchamp\nhatch\nmatch\npatch"),
            short: vec![true, true, false, true, true, true],
        };
        let answers = [0, 1, 3, 4, 5];
        let legal = [0, 1, 2, 3, 4, 5];
        let mut ranker = Search {
            dictionary: &d,
            hard: true,
            memo: Memo::new(),
        };
        let baseline = ranker.ranked(&legal, &answers, 1)[0].guess;
        let choice = TailSearch::new(&d, true, NonZeroUsize::MIN).choose(&legal, &answers);
        assert_eq!(choice.guess, baseline);
        assert_eq!(choice.guess, 2);
        assert_eq!(choice.counts.iter().sum::<usize>(), answers.len());
        assert!(choice.counts.len() < answers.len());
    }
}
