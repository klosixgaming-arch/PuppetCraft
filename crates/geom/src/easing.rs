use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub enum Easing {
    #[default]
    Linear,
    Hold,
    EaseIn,
    EaseOut,
    EaseInOut,
    CubicBezier(f32, f32, f32, f32),
}

impl Easing {
    #[must_use]
    pub fn sample(self, t: f32) -> f32 {
        if !t.is_finite() {
            return 0.0;
        }
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::Hold => {
                if t >= 1.0 {
                    1.0
                } else {
                    0.0
                }
            }
            Self::EaseIn => t * t * t,
            Self::EaseOut => {
                let u = 1.0 - t;
                1.0 - u * u * u
            }
            Self::EaseInOut => {
                if t < 0.5 {
                    4.0 * t * t * t
                } else {
                    let u = -2.0 * t + 2.0;
                    1.0 - (u * u * u) * 0.5
                }
            }
            Self::CubicBezier(x1, y1, x2, y2) => eval_cubic_bezier(t, x1.clamp(0.0, 1.0), y1, x2.clamp(0.0, 1.0), y2),
        }
    }
}

fn eval_cubic_bezier(x: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    let mut lo = 0.0_f32;
    let mut hi = 1.0_f32;
    let mut u = x;
    for _ in 0..16 {
        let inv = 1.0 - u;
        let bx = 3.0 * inv * inv * u * x1 + 3.0 * inv * u * u * x2 + u * u * u;
        if (bx - x).abs() < 1e-5 {
            break;
        }
        if bx < x {
            lo = u;
        } else {
            hi = u;
        }
        u = 0.5 * (lo + hi);
    }
    let inv = 1.0 - u;
    3.0 * inv * inv * u * y1 + 3.0 * inv * u * u * y2 + u * u * u
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Keyframe {
    pub frame: f32,
    pub value: f32,
    pub easing: Easing,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CurveTrack {
    pub keys: Vec<Keyframe>,
}

impl CurveTrack {
    pub fn insert(&mut self, key: Keyframe) {
        if !key.frame.is_finite() || !key.value.is_finite() {
            return;
        }
        if let Some(existing) = self.keys.iter_mut().find(|k| (k.frame - key.frame).abs() < 1e-4) {
            *existing = key;
        } else {
            self.keys.push(key);
            self.keys.sort_by(|a, b| a.frame.total_cmp(&b.frame));
        }
    }

    #[must_use]
    pub fn evaluate(&self, frame: f32) -> Option<f32> {
        if self.keys.is_empty() || !frame.is_finite() {
            return None;
        }
        if frame <= self.keys[0].frame {
            return Some(self.keys[0].value);
        }
        let last = self.keys.last()?;
        if frame >= last.frame {
            return Some(last.value);
        }
        let idx = self.keys.partition_point(|k| k.frame <= frame);
        let a = self.keys[idx.saturating_sub(1)];
        let b = self.keys[idx];
        let span = b.frame - a.frame;
        if span <= f32::EPSILON {
            return Some(b.value);
        }
        let t = ((frame - a.frame) / span).clamp(0.0, 1.0);
        let w = a.easing.sample(t);
        Some(a.value + (b.value - a.value) * w)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curve_track_evaluates_all_easings_and_bounds() {
        let mut track = CurveTrack::default();
        assert_eq!(track.evaluate(0.0), None);

        track.insert(Keyframe { frame: 0.0, value: 0.0, easing: Easing::Linear });
        track.insert(Keyframe { frame: 10.0, value: 100.0, easing: Easing::Hold });
        track.insert(Keyframe { frame: 20.0, value: 200.0, easing: Easing::EaseInOut });

        assert_eq!(track.evaluate(-5.0), Some(0.0));
        assert!((track.evaluate(5.0).unwrap() - 50.0).abs() < 1e-4);
        assert_eq!(track.evaluate(15.0), Some(100.0));
        assert_eq!(track.evaluate(25.0), Some(200.0));

        let bz = Easing::CubicBezier(0.25, 0.1, 0.25, 1.0);
        assert!(bz.sample(0.5) > 0.5);
        assert_eq!(bz.sample(f32::NAN), 0.0);
    }
}
