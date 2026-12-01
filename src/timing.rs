use crate::tail::Mode;
use std::num::NonZeroUsize;

const WIDTHS: [usize; 7] = [1, 2, 4, 8, 16, 32, 64];

// The one-second-weighted log2(seconds) fit, with a Chrome intercept for
// each mode. The three experimental variable-width terms are zero here.
const NORMAL: [f64; 11] = [
    -0.929209224,
    2.187259849,
    -2.945245864,
    0.462962468,
    0.017706984,
    -0.148098340,
    0.550039493,
    -0.938347387,
    4.620856957,
    -0.416000694,
    0.415428347,
];
const HARD: [f64; 11] = [
    -19.727138626,
    2.727931626,
    -0.912065528,
    0.638133894,
    0.282921781,
    -0.305088518,
    1.010606082,
    -1.873160913,
    1.680842338,
    -0.506245831,
    0.556001506,
];
const STRICT: [f64; 11] = [
    -16.655730020,
    3.278173982,
    -1.150258189,
    -0.628159740,
    0.348556775,
    -0.022565863,
    1.102295228,
    -1.543406819,
    1.040369196,
    -1.650475979,
    0.091695792,
];

pub(crate) fn effort_for(
    mode: Mode,
    guesses: usize,
    answers: usize,
    patterns: &[usize],
    seconds: usize,
) -> NonZeroUsize {
    if answers <= 2 || patterns.is_empty() {
        return NonZeroUsize::MIN;
    }
    let coefficients = match mode {
        Mode::Normal => NORMAL,
        Mode::Hard => HARD,
        Mode::Strict => STRICT,
    };
    let a = (answers as f64).log2();
    let g = (guesses as f64).log2();

    // Average the estimated scoring times of the actual ranked roots.
    // A search uses the chosen width for its entire memo lifetime.
    let width = WIDTHS.into_iter().rev().find(|&width| {
        let w = (width as f64).log2();
        let total: f64 = patterns
            .iter()
            .enumerate()
            .map(|(index, &patterns)| {
                let p = (patterns as f64).log2();
                let features = [
                    1.0,
                    a,
                    g,
                    w,
                    w * w,
                    a * w,
                    f64::from(index == 0),
                    (a - 8.0).max(0.0),
                    (g - 9.0).max(0.0),
                    p,
                    (a - p) * w,
                ];
                features
                    .into_iter()
                    .zip(coefficients)
                    .map(|(value, coefficient)| value * coefficient)
                    .sum::<f64>()
                    .exp2()
            })
            .sum();
        total <= seconds as f64 * patterns.len() as f64
    });
    NonZeroUsize::new(width.unwrap_or(1)).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chrome_budget_selects_width() {
        let patterns = [150, 148, 148, 147, 147, 147, 145, 145, 145, 145];
        assert_eq!(effort_for(Mode::Hard, 14855, 2315, &patterns, 2).get(), 16);
        assert_eq!(effort_for(Mode::Hard, 14855, 2315, &patterns, 4).get(), 32);
        assert_eq!(effort_for(Mode::Normal, 14855, 14855, &[214], 1).get(), 1);
        assert_eq!(effort_for(Mode::Strict, 2, 2, &[2], 16).get(), 1);
        assert_eq!(effort_for(Mode::Strict, 10, 10, &[5], 16).get(), 64);
    }
}
