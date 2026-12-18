use crate::timeline::{Take, TakePayload, Timeline, TrackKind};

impl Timeline {
    /// Trim the start of `take_id` to `frame` (preserving at least 1 frame duration).
    pub fn trim_in(&mut self, take_id: &str, frame: u64) -> bool {
        let Some(take) = self.takes.iter_mut().find(|t| t.id == take_id && !t.locked) else {
            return false;
        };
        if frame >= take.end_frame {
            return false;
        }
        take.start_frame = frame;
        true
    }

    /// Trim the end of `take_id` to `frame` (preserving at least 1 frame duration).
    pub fn trim_out(&mut self, take_id: &str, frame: u64) -> bool {
        let Some(take) = self.takes.iter_mut().find(|t| t.id == take_id && !t.locked) else {
            return false;
        };
        if frame <= take.start_frame {
            return false;
        }
        take.end_frame = frame;
        true
    }

    /// Set blend-in and blend-out frames on `take_id`.
    pub fn set_take_blend(&mut self, take_id: &str, blend_in: u64, blend_out: u64) -> bool {
        let Some(take) = self.takes.iter_mut().find(|t| t.id == take_id && !t.locked) else {
            return false;
        };
        let len = take.end_frame.saturating_sub(take.start_frame);
        take.blend_in_frames = blend_in.min(len);
        take.blend_out_frames = blend_out.min(len);
        true
    }

    /// Shift a take by `delta_frames` (clamped at 0).
    pub fn nudge_take(&mut self, take_id: &str, delta_frames: i64) -> bool {
        let Some(take) = self.takes.iter_mut().find(|t| t.id == take_id && !t.locked) else {
            return false;
        };
        let len = take.end_frame.saturating_sub(take.start_frame);
        let new_start = if delta_frames >= 0 {
            take.start_frame.saturating_add(delta_frames as u64)
        } else {
            take.start_frame.saturating_sub(delta_frames.unsigned_abs())
        };
        take.start_frame = new_start;
        take.end_frame = new_start.saturating_add(len);
        true
    }

    /// Duplicate `take_id` right after its end frame and return the new take ID.
    pub fn duplicate_take(&mut self, take_id: &str) -> Option<String> {
        let orig = self.takes.iter().find(|t| t.id == take_id)?.clone();
        let len = orig.end_frame.saturating_sub(orig.start_frame);
        let new_id = format!("{}-copy-{}", orig.id, self.takes.len() + 1);
        let dup = Take {
            id: new_id.clone(),
            start_frame: orig.end_frame,
            end_frame: orig.end_frame.saturating_add(len),
            locked: false,
            ..orig
        };
        self.takes.push(dup);
        Some(new_id)
    }

    /// Remove `[start_frame, end_frame)` and shift all later takes and markers left.
    pub fn ripple_delete(&mut self, start_frame: u64, end_frame: u64) -> u64 {
        if end_frame <= start_frame {
            return 0;
        }
        let span = end_frame - start_frame;
        self.takes.retain_mut(|take| {
            if take.locked {
                return true;
            }
            if take.end_frame <= start_frame {
                true
            } else if take.start_frame >= end_frame {
                take.start_frame = take.start_frame.saturating_sub(span);
                take.end_frame = take.end_frame.saturating_sub(span);
                true
            } else if take.start_frame >= start_frame && take.end_frame <= end_frame {
                false
            } else {
                let before = start_frame.saturating_sub(take.start_frame);
                let after = take.end_frame.saturating_sub(end_frame);
                take.start_frame = take.start_frame.min(start_frame);
                take.end_frame = take.start_frame.saturating_add(before + after).max(take.start_frame + 1);
                true
            }
        });
        self.markers.retain_mut(|m| {
            if m.frame >= start_frame && m.frame < end_frame {
                false
            } else {
                if m.frame >= end_frame {
                    m.frame = m.frame.saturating_sub(span);
                }
                true
            }
        });
        self.duration_frames = self.duration_frames.saturating_sub(span).max(1);
        span
    }

    /// Insert `frames` of empty time at `at_frame`, shifting later takes and markers right.
    pub fn insert_time(&mut self, at_frame: u64, frames: u64) {
        if frames == 0 {
            return;
        }
        for take in &mut self.takes {
            if !take.locked && take.start_frame >= at_frame {
                take.start_frame = take.start_frame.saturating_add(frames);
                take.end_frame = take.end_frame.saturating_add(frames);
            }
        }
        for marker in &mut self.markers {
            if marker.frame >= at_frame {
                marker.frame = marker.frame.saturating_add(frames);
            }
        }
        self.duration_frames = self.duration_frames.saturating_add(frames);
    }

    /// Sequence all unlocked takes on `track` end-to-end with `gap_frames` between them.
    pub fn sequence_takes(&mut self, track: TrackKind, gap_frames: u64) -> usize {
        let mut cursor = 0_u64;
        let mut count = 0_usize;
        for take in &mut self.takes {
            if take.track == track && !take.locked {
                let len = take.end_frame.saturating_sub(take.start_frame).max(1);
                take.start_frame = cursor;
                take.end_frame = cursor.saturating_add(len);
                cursor = take.end_frame.saturating_add(gap_frames);
                count += 1;
            }
        }
        count
    }

    /// Merge all unlocked takes on `track` into a single combined take covering their full span.
    pub fn merge_takes(&mut self, track: TrackKind) -> Option<String> {
        let matching: Vec<Take> = self.takes.iter().filter(|t| t.track == track && !t.locked).cloned().collect();
        if matching.len() < 2 {
            return None;
        }
        let min_start = matching.iter().map(|t| t.start_frame).min()?;
        let max_end = matching.iter().map(|t| t.end_frame).max()?;
        let merged_payload = match track {
            TrackKind::LipSync => {
                let mut keys = Vec::new();
                for t in &matching {
                    if let TakePayload::LipSync(ks) = &t.payload {
                        keys.extend(ks.iter().copied());
                    }
                }
                keys.sort_by_key(|k| k.frame);
                TakePayload::LipSync(keys)
            }
            _ => matching.last()?.payload.clone(),
        };
        self.takes.retain(|t| !(t.track == track && !t.locked));
        let id = format!("take-merged-{}", self.takes.len() + 1);
        self.takes.push(Take {
            id: id.clone(),
            track,
            name: "Merged Take".to_owned(),
            start_frame: min_start,
            end_frame: max_end,
            blend_in_frames: 0,
            blend_out_frames: 0,
            muted: false,
            locked: false,
            payload: merged_payload,
        });
        Some(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_take(id: &str, start: u64, end: u64) -> Take {
        Take {
            id: id.to_owned(),
            track: TrackKind::LipSync,
            name: id.to_owned(),
            start_frame: start,
            end_frame: end,
            blend_in_frames: 0,
            blend_out_frames: 0,
            muted: false,
            locked: false,
            payload: TakePayload::LipSync(Vec::new()),
        }
    }

    #[test]
    fn timeline_ops_trim_ripple_insert_sequence_and_merge() {
        let mut tl = Timeline::default();
        tl.takes.push(dummy_take("a", 0, 20));
        tl.takes.push(dummy_take("b", 30, 50));

        assert!(tl.trim_in("a", 5));
        assert!(tl.trim_out("a", 15));
        assert!(tl.set_take_blend("a", 3, 4));
        assert_eq!(tl.takes[0].start_frame, 5);
        assert_eq!(tl.takes[0].end_frame, 15);

        tl.insert_time(20, 10);
        assert_eq!(tl.takes[1].start_frame, 40);

        assert_eq!(tl.ripple_delete(20, 30), 10);
        assert_eq!(tl.takes[1].start_frame, 30);

        assert_eq!(tl.sequence_takes(TrackKind::LipSync, 2), 2);
        assert_eq!(tl.takes[0].start_frame, 0);
        assert_eq!(tl.takes[1].start_frame, 12);

        let merged = tl.merge_takes(TrackKind::LipSync);
        assert!(merged.is_some());
        assert_eq!(tl.takes.len(), 1);
    }
}
