use crate::tail::Mode;
use crate::{Dictionary, GREEN, Pool};
use std::num::NonZeroUsize;

const WIDTHS: [usize; 7] = [1, 2, 4, 8, 16, 32, 64];
const EARLY_WEIGHTS: [f64; 3] = [4.0, 3.0, 2.0];

// Chrome fits use log2(seconds) and separate coefficients for each rule mode.
const NORMAL: [f64; 13] = [
    -29.794228149,
    0.369671767,
    0.912197078,
    0.570527903,
    0.180822125,
    -0.002599528,
    0.826534489,
    0.318512100,
    0.026656410,
    0.912197078,
    0.348168269,
    0.020123420,
    0.774348706,
];
const HARD: [f64; 13] = [
    -8.086966403,
    -0.818115954,
    0.237966633,
    0.400486938,
    0.767430015,
    -0.010988320,
    1.669807034,
    0.862250304,
    1.043028993,
    -0.510743031,
    0.255006441,
    0.188040311,
    0.793745710,
];
const STRICT: [f64; 13] = [
    -12.361230163,
    0.333670690,
    -0.136134102,
    1.244693125,
    -0.281157222,
    -0.099471949,
    1.467184823,
    0.502283148,
    0.907470573,
    -0.180064739,
    -0.489586665,
    0.381171701,
    0.071082180,
];

// Each row fits single-guess timings for one pool in Short, Mixed, Long order.
const OPENING_NORMAL: [[f64; 5]; 3] = [
    [
        4.172570224,
        0.420135220,
        0.757388850,
        -1.114537395,
        -0.187437019,
    ],
    [
        3.675335924,
        0.499476771,
        0.283297942,
        -0.551641779,
        -0.095194283,
    ],
    [
        4.503223659,
        1.005379094,
        0.000000000,
        -0.248206504,
        -0.036189787,
    ],
];
const OPENING_HARD: [[f64; 5]; 3] = [
    [
        11.299132403,
        0.589197851,
        1.811934665,
        -2.039936928,
        -0.715479844,
    ],
    [
        10.856409261,
        0.338673437,
        1.177261983,
        -1.727852082,
        -0.482483659,
    ],
    [
        0.868162794,
        1.061326102,
        2.101826724,
        -0.510393651,
        0.099031317,
    ],
];
const OPENING_STRICT: [[f64; 5]; 3] = [
    [
        2.735536278,
        0.690858597,
        0.671844332,
        -1.442252601,
        -0.199404254,
    ],
    [
        35.787320129,
        0.280089082,
        2.040383598,
        -4.281175076,
        -2.009155504,
    ],
    [
        10.547194200,
        1.275494539,
        1.954837170,
        -1.553394485,
        -0.404775949,
    ],
];

#[derive(Clone, Copy)]
pub(crate) struct RootTiming {
    patterns: usize,
    squares: u64,
}

impl RootTiming {
    pub(crate) fn for_guess(dictionary: &Dictionary, guess: usize, answers: &[usize]) -> Self {
        // Estimate scoring from the actual root's partition. Solved answers
        // count as a pattern but contribute no continuation work.
        let mut buckets = [0u64; GREEN as usize + 1];
        let row = dictionary.row(guess);
        for &answer in answers {
            buckets[usize::from(row[answer])] += 1;
        }
        Self {
            patterns: buckets.iter().filter(|&&size| size != 0).count(),
            squares: buckets[..usize::from(GREEN)]
                .iter()
                .map(|size| size * size)
                .sum(),
        }
    }

    pub(crate) fn patterns(self) -> usize {
        self.patterns
    }

    fn shape(self, answers: usize) -> f64 {
        (self.squares as f64 / answers as f64).max(1.0).log2()
    }
}

fn budget_weights(rows: usize) -> impl Iterator<Item = f64> {
    let early = &EARLY_WEIGHTS[..rows.min(EARLY_WEIGHTS.len())];
    let early_total: f64 = early.iter().sum();
    (0..rows).map(move |index| {
        let early_weight = early.get(index).copied().unwrap_or(0.0) / early_total;
        (2.0 * early_weight + 1.0 / rows as f64) / 3.0
    })
}

pub(crate) fn effort_for(
    mode: Mode,
    guesses: usize,
    answers: usize,
    roots: &[RootTiming],
    seconds: usize,
) -> NonZeroUsize {
    if answers <= 2 || roots.is_empty() {
        return NonZeroUsize::MIN;
    }
    let coefficients = match mode {
        Mode::Normal => NORMAL,
        Mode::Hard => HARD,
        Mode::Strict => STRICT,
    };
    let a = (answers as f64).log2();
    let g = (guesses as f64).log2();

    // Early suggestions start with a cold or partially populated memo. Two
    // thirds of the budget estimate comes from the first three suggestions.
    let width = WIDTHS.into_iter().rev().find(|&width| {
        let w = (width as f64).log2();
        let total: f64 = roots
            .iter()
            .zip(budget_weights(roots.len()))
            .enumerate()
            .map(|(index, (root, weight))| {
                let p = (root.patterns as f64).log2();
                let features = [
                    1.0,
                    a,
                    g,
                    w,
                    (w - 4.0).max(0.0),
                    a * w,
                    f64::from(index == 0),
                    f64::from((1..3).contains(&index)),
                    (a - 8.0).max(0.0),
                    (g - 9.0).max(0.0),
                    p,
                    (a - p) * w,
                    root.shape(answers),
                ];
                let estimate = features
                    .into_iter()
                    .zip(coefficients)
                    .map(|(value, coefficient)| value * coefficient)
                    .sum::<f64>()
                    .exp2();
                weight * estimate
            })
            .sum();
        total <= seconds as f64
    });
    NonZeroUsize::new(width.unwrap_or(1)).unwrap()
}

pub(crate) fn opening_effort_for(
    pool: Pool,
    mode: Mode,
    answers: usize,
    root: RootTiming,
    seconds: usize,
) -> NonZeroUsize {
    let coefficients = match mode {
        Mode::Normal => OPENING_NORMAL,
        Mode::Hard => OPENING_HARD,
        Mode::Strict => OPENING_STRICT,
    };
    let pool = match pool {
        Pool::Short => 0,
        Pool::Mixed => 1,
        Pool::Long => 2,
    };
    let p = (root.patterns as f64).log2();
    let shape = root.shape(answers);

    // Every typed opening starts with an empty memo. Use its actual partition
    // and the single-guess fit, including the measured slope at high effort.
    let width = WIDTHS.into_iter().rev().find(|&width| {
        let w = (width as f64).log2();
        let estimate = [1.0, w, (w - 3.0).max(0.0), p, shape]
            .into_iter()
            .zip(coefficients[pool])
            .map(|(value, coefficient)| value * coefficient)
            .sum::<f64>()
            .exp2();
        estimate <= seconds as f64
    });
    NonZeroUsize::new(width.unwrap_or(1)).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn early_suggestions_carry_more_weight() {
        let weights: Vec<_> = budget_weights(32).collect();
        assert!(weights[..3].iter().sum::<f64>() > 2.0 / 3.0);
        assert!(weights.windows(2).all(|pair| pair[0] >= pair[1]));
        assert!((weights.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        assert_eq!(budget_weights(1).next(), Some(1.0));
    }

    #[test]
    fn partition_excludes_solves_from_continuation_work() {
        let dictionary = Dictionary::new(vec![*b"abcde", *b"abcdf", *b"abcdg", *b"xxxxx"]);
        dictionary.prepare();
        let root = RootTiming::for_guess(&dictionary, 0, &[0, 1, 2, 3]);
        assert_eq!(root.patterns(), 3);
        assert_eq!(root.squares, 5);
    }

    #[test]
    fn chrome_budget_keeps_the_effort_endpoints() {
        let root = RootTiming {
            patterns: 5,
            squares: 20,
        };
        assert_eq!(effort_for(Mode::Strict, 2, 2, &[root], 16).get(), 1);
        assert_eq!(effort_for(Mode::Strict, 10, 10, &[root], 16).get(), 64);
        assert_eq!(
            opening_effort_for(Pool::Long, Mode::Normal, 14855, root, 1).get(),
            1
        );
    }
}
