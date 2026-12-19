//! Per-switch debouncing: a switch changes state only after it has read the
//! same new value for [`DEBOUNCE_SCANS`] scans in a row (5 ms at the
//! firmware's 1 kHz scan rate).

use crate::layout::{COLS, Matrix, ROWS};

pub const DEBOUNCE_SCANS: u8 = 5;

pub struct Debouncer {
    stable: Matrix,
    counts: [[u8; COLS]; ROWS],
}

impl Default for Debouncer {
    fn default() -> Self {
        Self::new()
    }
}

impl Debouncer {
    pub const fn new() -> Self {
        Self { stable: [0; ROWS], counts: [[0; COLS]; ROWS] }
    }

    /// Feeds one raw scan and returns the debounced matrix.
    pub fn update(&mut self, raw: &Matrix) -> &Matrix {
        for ((&raw_row, stable_row), counts) in raw.iter().zip(&mut self.stable).zip(&mut self.counts) {
            for (c, count) in counts.iter_mut().enumerate() {
                let bit = 1 << c;
                if raw_row & bit == *stable_row & bit {
                    *count = 0;
                    continue;
                }
                *count += 1;
                if *count == DEBOUNCE_SCANS {
                    *stable_row ^= bit;
                    *count = 0;
                }
            }
        }
        &self.stable
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(d: &mut Debouncer, raw: Matrix, scans: u8) -> Matrix {
        let mut out = [0; ROWS];
        for _ in 0..scans {
            out = *d.update(&raw);
        }
        out
    }

    const A: Matrix = [0, 0, 1 << 2, 0, 0];
    const NONE: Matrix = [0; ROWS];

    #[test]
    fn a_press_counts_after_enough_steady_scans() {
        let mut d = Debouncer::new();
        assert_eq!(feed(&mut d, A, DEBOUNCE_SCANS - 1), NONE);
        assert_eq!(feed(&mut d, A, 1), A);
        assert_eq!(feed(&mut d, A, 3), A);
    }

    #[test]
    fn a_release_counts_after_enough_steady_scans() {
        let mut d = Debouncer::new();
        feed(&mut d, A, DEBOUNCE_SCANS);
        assert_eq!(feed(&mut d, NONE, DEBOUNCE_SCANS - 1), A);
        assert_eq!(feed(&mut d, NONE, 1), NONE);
    }

    #[test]
    fn bounce_restarts_the_count() {
        let mut d = Debouncer::new();
        feed(&mut d, A, DEBOUNCE_SCANS - 1);
        feed(&mut d, NONE, 1);
        assert_eq!(feed(&mut d, A, DEBOUNCE_SCANS - 1), NONE);
        assert_eq!(feed(&mut d, A, 1), A);
    }

    #[test]
    fn switches_debounce_independently() {
        let mut d = Debouncer::new();
        let b: Matrix = [0, 0, 0, 0, 1 << 7];
        let a_last: Matrix = [1 << 16, 0, 0, 0, 0];
        feed(&mut d, b, 2);
        let both = [a_last[0], 0, 0, 0, b[4]];
        assert_eq!(feed(&mut d, both, DEBOUNCE_SCANS - 2), b);
        assert_eq!(feed(&mut d, both, 2), both);
    }
}
