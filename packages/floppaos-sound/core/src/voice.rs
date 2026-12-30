// SPDX-License-Identifier: GPL-3.0-or-later
//! From the loudest moment of the microphone to what the sign in the taskbar shows: how far it is filled, and in words

use std::time::{Duration, Instant};

/// Too loud from here on: the top of the wave is cut off
const CUT: f32 = 0.985;
/// So long the word stays, so that it can be read
const HOLD: Duration = Duration::from_millis(1500);

#[derive(Default)]
pub struct Voice {
    level: f32,
    /// the loudest moment of the last while
    top: Option<(f32, Instant)>,
    said: (i64, u8),
}

/// 0 to 100 in decibels, like ears and like the page Microphone: half the bar is a tenth as loud
fn filled(level: f32) -> i64 {
    ((1.0 + level.max(1e-4).log10() / 2.2).clamp(0.0, 1.0) * 100.0).round() as i64
}

/// 0 nothing, 1 very quiet, 2 good, 3 loud, 4 too loud
fn word(top: f32) -> u8 {
    [0.0005, 0.02, 0.7, CUT].iter().filter(|x| top >= **x).count() as u8
}

impl Voice {
    /// "PERCENT WORD", when it is something else than before
    pub fn hear(&mut self, top: f32, now: Instant) -> Option<String> {
        let top = if top.is_finite() { top } else { 0.0 };
        // up at once, down slowly, so the eye can follow
        self.level = top.min(1.0).max(self.level * 0.8);
        if self.top.is_none_or(|(t, at)| top >= t || now.duration_since(at) > HOLD) {
            self.top = Some((top, now));
        }
        let new = (filled(self.level), word(self.top.map_or(0.0, |t| t.0)));
        (std::mem::replace(&mut self.said, new) != new).then(|| format!("{} {}", new.0, new.1))
    }

    /// Nobody listens any more. True when something was shown until now
    pub fn end(&mut self) -> bool {
        std::mem::take(self).said != (0, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn levels_and_words() {
        let (mut v, t) = (Voice::default(), Instant::now());
        let at = |ms| t + Duration::from_millis(ms);
        assert_eq!(v.hear(0.0, at(0)), None);
        assert_eq!(v.hear(0.1, at(50)).as_deref(), Some("55 2"));
        let l: i64 = v.hear(0.0, at(100)).unwrap().split(' ').next().unwrap().parse().unwrap();
        assert!(l < 55 && l > 40, "falls slowly: {l}");
        assert_eq!(v.hear(1.7, at(150)).as_deref(), Some("100 4"));
        assert!(v.hear(0.1, at(1000)).unwrap().ends_with(" 4"), "stays for a moment");
        assert!(v.hear(0.1, at(1700)).unwrap().ends_with(" 2"));
        for i in 0..100 { v.hear(0.0, at(1750 + i * 50)); }
        assert_eq!(v.said, (0, 0));
        assert_eq!(v.hear(0.0, at(9000)), None, "says nothing while nothing changes");
        assert!(v.hear(f32::NAN, at(9050)).is_none());
        assert!(!v.end());
        v.hear(0.5, at(9100));
        assert!(v.end() && !v.end());
        assert_eq!([0.0, 0.001, 0.1, 0.8, 1.0].map(word), [0, 1, 2, 3, 4]);
        assert_eq!((filled(0.0), filled(1.0), filled(9.0)), (0, 100, 100));
    }
}
