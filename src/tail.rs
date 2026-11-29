use super::{Dictionary, GREEN, Hints, Memo, Search};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::num::NonZeroUsize;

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
    baseline_memo: HashMap<Board, Choice>,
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
            baseline_memo: HashMap::new(),
        }
    }

    pub fn start(&mut self, legal: &[usize], answers: &[usize], guess: usize) -> Choice {
        // A specified opener is scored even if it creates only one feedback bucket.
        let counts = self.evaluate(legal, answers, guess, None, false).unwrap();
        Choice { guess, counts }
    }

    pub fn suggestions(&mut self, legal: &[usize], answers: &[usize]) -> Vec<Choice> {
        self.suggestions_with_progress(legal, answers, |_| {})
    }

    pub fn suggestions_with_progress(
        &mut self,
        legal: &[usize],
        answers: &[usize],
        mut progress: impl FnMut(&Choice),
    ) -> Vec<Choice> {
        if answers.is_empty() {
            return Vec::new();
        }
        if let [guess] = *answers {
            return vec![Choice {
                guess,
                counts: vec![1],
            }];
        }

        // Rerank the tail shortlist, then fill the display in baseline order.
        let limit = DISPLAY_LIMIT.min(answers.len());
        let width = self.shortlist.get();
        // When every legal word shares four positions, those greens consume
        // their letters first. Only a direct hit can distinguish one answer.
        let words = self.ranker.dictionary.words();
        let first = words[answers[0]];
        if let Some(slot) = first
            .iter()
            .zip(words[answers[1]])
            .position(|(&a, b)| a != b)
            && legal.iter().all(|&id| {
                let mut word = words[id];
                word[slot] = first[slot];
                word == first
            })
        {
            // Every answer has one solve on each turn. Dictionary order breaks the tie.
            let mut rows = Vec::new();
            for (index, &guess) in answers.iter().take(width.max(limit)).enumerate() {
                let choice = Choice {
                    guess,
                    counts: vec![1; answers.len()],
                };
                if index < width {
                    progress(&choice);
                }
                if index < limit {
                    rows.push(choice);
                }
            }
            return rows;
        }

        let candidates = self.ranker.ranked(legal, answers, width.max(limit));
        let mut choices: Vec<_> = candidates
            .iter()
            .take(width)
            .filter(|row| row.patterns > 1)
            .map(|row| self.start(legal, answers, row.guess))
            .inspect(|choice| progress(choice))
            .collect();
        choices.sort_by(|a, b| compare(&a.counts, &b.counts).then(a.guess.cmp(&b.guess)));
        for row in candidates.iter().skip(width).filter(|row| row.patterns > 1) {
            if choices.len() == limit {
                break;
            }
            let counts = self
                .evaluate(legal, answers, row.guess, None, true)
                .unwrap();
            choices.push(Choice {
                guess: row.guess,
                counts,
            });
        }
        choices.truncate(limit);
        choices
    }

    fn choose(&mut self, legal: &[usize], answers: &[usize], baseline: bool) -> Choice {
        if let [guess] = *answers {
            return Choice {
                guess,
                counts: vec![1],
            };
        }
        let key = (
            if self.ranker.hard {
                legal.to_vec()
            } else {
                Vec::new()
            },
            answers.to_vec(),
        );
        if let Some(choice) = self.memo(baseline).get(&key) {
            return choice.clone();
        }

        // The caller already checked answer probes. A perfect split by any other
        // legal guess solves every answer on the following turn.
        let d = self.ranker.dictionary;
        let perfect = (answers.len() <= 12)
            .then(|| {
                legal
                    .iter()
                    .copied()
                    .find(|&word| d.pattern_count(word, answers) == answers.len())
            })
            .flatten();
        if let Some(guess) = perfect {
            let choice = Choice {
                guess,
                counts: vec![0, answers.len()],
            };
            self.memo(baseline).insert(key, choice.clone());
            return choice;
        }

        let width = if baseline { 1 } else { self.shortlist.get() };
        let guesses = self.ranker.ranked(legal, answers, width);
        let mut best: Option<Choice> = None;
        for candidate in guesses {
            // A non-splitting guess would add a turn with no progress.
            if candidate.patterns == 1 {
                continue;
            }
            let guess = candidate.guess;
            if let Some(old) = &best {
                // At most one answer per feedback bucket can be solved on the next turn.
                let hit = usize::from(answers.binary_search(&guess).is_ok());
                let bound = [
                    hit,
                    candidate.patterns - hit,
                    answers.len() - candidate.patterns,
                ];
                let bound = if bound[2] == 0 {
                    &bound[..2]
                } else {
                    &bound[..]
                };
                if !compare(bound, &old.counts)
                    .then(guess.cmp(&old.guess))
                    .is_lt()
                {
                    continue;
                }
            }
            let Some(counts) = self.evaluate(legal, answers, guess, best.as_ref(), baseline) else {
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
        self.memo(baseline).insert(key, best.clone());
        best
    }

    fn memo(&mut self, baseline: bool) -> &mut HashMap<Board, Choice> {
        if baseline {
            &mut self.baseline_memo
        } else {
            &mut self.memo
        }
    }

    fn evaluate(
        &mut self,
        legal: &[usize],
        answers: &[usize],
        guess: usize,
        best: Option<&Choice>,
        baseline: bool,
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
            } else if group.len() == 2 || self.ranker.has_direct_split(&group) {
                // A perfect answer probe fixes the histogram before hard-mode filtering.
                add(&mut counts, &[1, group.len() - 1]);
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
                add(&mut counts, &self.choose(legal, &group, baseline).counts);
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
        let choice = TailSearch::new(&d, true, NonZeroUsize::MIN).choose(&legal, &answers, false);
        assert_eq!(choice.guess, baseline);
        assert_eq!(choice.guess, 2);
        assert_eq!(choice.counts.iter().sum::<usize>(), answers.len());
        assert!(choice.counts.len() < answers.len());
    }
}
