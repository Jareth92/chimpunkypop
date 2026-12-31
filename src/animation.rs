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
