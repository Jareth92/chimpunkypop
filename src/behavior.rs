#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Idle,
    Walking,
}

pub struct Behavior {
    pub state: State,
    direction: i32,
    ticks: u32,
}

impl Behavior {
    pub const fn new() -> Self {
        Self {
            state: State::Idle,
            direction: -1,
            ticks: 0,
        }
    }

    pub fn tick(&mut self, dragging: bool) -> i32 {
        if dragging {
            self.state = State::Idle;
            self.ticks = 0;
            return 0;
        }

        self.ticks += 1;

        match self.state {
            State::Idle => {
                if self.ticks >= 40 {
                    self.state = State::Walking;
                    self.ticks = 0;
                }
                0
            }
            State::Walking => {
                if self.ticks >= 60 {
                    self.state = State::Idle;
                    self.ticks = 0;
                    return 0;
                }

                self.direction * 4
            }
        }
    }

    pub fn reverse(&mut self) {
        self.direction = -self.direction;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_idle() {
        assert_eq!(Behavior::new().state, State::Idle);
    }

    #[test]
    fn starts_walking_after_rest() {
        let mut b = Behavior::new();

        for _ in 0..40 {
            b.tick(false);
        }

        assert_eq!(b.state, State::Walking);
        assert_eq!(b.tick(false), -4);
    }

    #[test]
    fn dragging_stops_movement() {
        let mut b = Behavior::new();
        b.state = State::Walking;

        assert_eq!(b.tick(true), 0);
        assert_eq!(b.state, State::Idle);
    }

    #[test]
    fn reverses_direction() {
        let mut b = Behavior::new();
        b.state = State::Walking;

        b.reverse();

        assert_eq!(b.tick(false), 4);
    }

    #[test]
    fn returns_to_idle() {
        let mut b = Behavior::new();
        b.state = State::Walking;

        for _ in 0..60 {
            b.tick(false);
        }

        assert_eq!(b.state, State::Idle);
    }
}
