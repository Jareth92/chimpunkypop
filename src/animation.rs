#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frame {
    Idle,
    Blink,
}

impl Frame {
    pub fn next(self) -> Self {
        match self {
            Self::Idle => Self::Blink,
            Self::Blink => Self::Idle,
        }
    }

    pub fn duration_ms(self) -> u32 {
        match self {
            Self::Idle => 4000,
            Self::Blink => 150,
        }
    }

    pub fn pixel(self, pixel: char, row: usize) -> char {
        if self == Self::Blink && pixel == 'K' && row == 6 {
            'D'
        } else {
            pixel
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_transitions_to_blink() {
        assert_eq!(Frame::Idle.next(), Frame::Blink);
    }

    #[test]
    fn blink_returns_to_idle() {
        assert_eq!(Frame::Blink.next(), Frame::Idle);
    }

    #[test]
    fn frame_durations_are_valid() {
        assert_eq!(Frame::Idle.duration_ms(), 4000);
        assert_eq!(Frame::Blink.duration_ms(), 150);
    }

    #[test]
    fn blink_closes_eyes() {
        assert_eq!(Frame::Blink.pixel('K', 6), 'D');
        assert_eq!(Frame::Blink.pixel('K', 7), 'K');
    }

    #[test]
    fn idle_preserves_pixels() {
        assert_eq!(Frame::Idle.pixel('K', 6), 'K');
    }

    #[test]
    fn blink_preserves_other_colors() {
        assert_eq!(Frame::Blink.pixel('P', 6), 'P');
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WalkCycle {
    tick: u8,
}

impl WalkCycle {
    pub const fn new() -> Self {
        Self { tick: 0 }
    }

    pub fn advance(&mut self, moving: bool) -> bool {
        let previous = self.tick / 2;

        self.tick = if moving { (self.tick + 1) % 4 } else { 0 };

        previous != self.tick / 2
    }

    pub fn pixel(self, pixel: char, x: usize, y: usize) -> char {
        let phase = self.tick / 2;

        match y {
            14 if x == 17 && phase == 1 => 'B',
            15 if x == 17 || x == 18 => 'B',
            16 if x == 15 || x == 16 || x == 17 => 'B',

            18 if phase == 1 => {
                if (6..9).contains(&x) || (11..14).contains(&x) {
                    'B'
                } else {
                    '.'
                }
            }

            19 if phase == 1 => {
                if (7..9).contains(&x) {
                    'B'
                } else {
                    '.'
                }
            }

            _ => pixel,
        }
    }
}

#[cfg(test)]
mod walk_tests {
    use super::*;

    #[test]
    fn starts_in_neutral_pose() {
        let cycle = WalkCycle::new();
        assert_eq!(cycle.pixel('B', 5, 18), 'B');
    }

    #[test]
    fn changes_pose_after_two_ticks() {
        let mut cycle = WalkCycle::new();
        assert!(!cycle.advance(true));
        assert!(cycle.advance(true));
        assert_eq!(cycle.pixel('B', 5, 18), '.');
    }

    #[test]
    fn stopping_resets_pose() {
        let mut cycle = WalkCycle::new();
        cycle.advance(true);
        cycle.advance(true);
        assert!(cycle.advance(false));
        assert_eq!(cycle.pixel('B', 5, 18), 'B');
    }

    #[test]
    fn preserves_face() {
        let cycle = WalkCycle::new();
        assert_eq!(cycle.pixel('K', 6, 7), 'K');
    }

    #[test]
    fn tail_is_visible() {
        let cycle = WalkCycle::new();
        assert_eq!(cycle.pixel('.', 18, 15), 'B');
    }
}
