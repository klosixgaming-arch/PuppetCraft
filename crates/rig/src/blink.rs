//! Procedural auto-blinking for puppets: a deterministic openness envelope the stage multiplies
//! onto tracked or manual eye values, so a face is never frozen-staring between inputs.

/// Deterministic pseudo-random value in `[0, 1)` from an integer index, using only integer
/// arithmetic so blink timing is identical on every platform and run.
fn jitter(index: u32) -> f32 {
    let mut x = index.wrapping_mul(2654435761);
    x ^= x >> 13;
    x = x.wrapping_mul(1597334677);
    x ^= x >> 16;
    (x % 1000) as f32 / 1000.0
}

/// Eye-openness multiplier at `time_seconds` for an automatic blinker.
///
/// Returns `1.0` almost always and dips toward `0.0` once per blink period: a triangle envelope
/// across each `length_seconds`-long closure window, so eyes open and close smoothly instead of
/// popping shut.
/// - `blinks_per_minute <= 0` disables blinking (always `1.0`).
/// - `randomness` in `0.0..=1.0` jitters when each blink starts; `0.0` keeps them on a strict
///   metronome at exact multiples of the period.
#[must_use]
pub fn blink_coverage(time_seconds: f32, blinks_per_minute: f32, length_seconds: f32, randomness: f32) -> f32 {
    if !time_seconds.is_finite() || blinks_per_minute <= 0.0 || length_seconds <= 0.0 {
        return 1.0;
    }
    let period = 60.0 / blinks_per_minute;
    let spread = period * randomness.clamp(0.0, 1.0) * 0.5;
    let approx_index = (time_seconds / period).floor().max(0.0);
    // Float-to-int casts saturate; keep the index away from u32::MAX so the +1 sweep cannot overflow.
    let centre = (approx_index as u64).min(u32::MAX as u64 - 2) as u32;
    let mut coverage = 1.0_f32;
    for index in centre.saturating_sub(1)..=centre + 1 {
        let start = index as f32 * period + (jitter(index) - 0.5) * 2.0 * spread;
        if time_seconds >= start && time_seconds < start + length_seconds {
            let into = (time_seconds - start) / length_seconds; // 0..1 across the closure
            coverage = coverage.min(((into - 0.5) * 2.0).abs().clamp(0.0, 1.0));
        }
    }
    coverage
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_disabled_or_empty_blinker_never_closes() {
        for t in [0.0_f32, 0.7, 2.04, 61.0] {
            assert_eq!(blink_coverage(t, 0.0, 0.08, 1.0), 1.0, "rate 0 disables blinking");
            assert_eq!(blink_coverage(t, 30.0, 0.0, 0.5), 1.0, "zero length never closes");
        }
    }

    #[test]
    fn a_metronome_blinker_closes_at_exact_multiples_of_its_period() {
        // 30 blinks per minute → one closure window every 2 s, each 80 ms long.
        assert!(blink_coverage(1.04, 30.0, 0.08, 0.0) > 0.9, "between blinks the eyes stay open");
        let mid = blink_coverage(2.04, 30.0, 0.08, 0.0);
        assert!(mid < 0.1, "the middle of a closure window is nearly shut: {mid}");
    }

    #[test]
    fn randomised_blinkers_still_close_sometimes_and_stay_mostly_open() {
        let mut closed = 0;
        let mut samples = 0;
        let mut t = 0.0_f32;
        while t < 60.0 {
            if blink_coverage(t, 15.0, 0.1, 1.0) < 0.5 {
                closed += 1;
            }
            samples += 1;
            t += 0.005;
        }
        assert!(closed > 0, "a randomised blinker does close its eyes");
        let open_fraction = (samples - closed) as f32 / samples as f32;
        assert!(open_fraction > 0.95, "yet most of the time the eyes are open: {open_fraction}");
    }

    #[test]
    fn coverage_is_deterministic_for_repeated_calls() {
        for t in [0.3_f32, 1.7, 4.02] {
            assert_eq!(blink_coverage(t, 20.0, 0.1, 0.7), blink_coverage(t, 20.0, 0.1, 0.7));
        }
    }

    #[test]
    fn overlapping_windows_at_full_randomness_use_deepest_closure() {
        // When randomness is 100%, adjacent windows can overlap. Coverage should always match
        // the deepest active closure window rather than whichever index is visited first.
        let bpm = 60.0_f32; // period = 1.0 s
        let period = 60.0 / bpm;
        let len = 0.45_f32;
        let mut checked_overlap = false;
        for index in 0..200_u32 {
            let s0 = index as f32 * period + (jitter(index) - 0.5) * period;
            let s1 = (index + 1) as f32 * period + (jitter(index + 1) - 0.5) * period;
            if s1 < s0 + len && s1 >= s0 {
                // Near s1 + len * 0.5, window (index + 1) is shut while window index is opening.
                let t = s1 + len * 0.5;
                let expected_min = [s0, s1]
                    .into_iter()
                    .filter(|&s| t >= s && t < s + len)
                    .map(|s| (((t - s) / len - 0.5) * 2.0).abs().clamp(0.0, 1.0))
                    .fold(1.0_f32, f32::min);
                assert!((blink_coverage(t, bpm, len, 1.0) - expected_min).abs() < 1e-5);
                checked_overlap = true;
            }
        }
        assert!(checked_overlap, "expected at least one overlapping window pair at randomness 1.0");
    }
}
