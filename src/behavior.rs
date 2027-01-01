const SLEEP_AFTER_MS: u32 = 15_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SleepCause {
    Inactivity,
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Idle,
    Walking,
    Sleeping(SleepCause),
}

pub struct Behavior {
    state: State,
    walking_paused: bool,
    direction: i32,
    ticks: u32,
}

impl Behavior {
    pub const fn new() -> Self {
        Self {
            state: State::Idle,
            walking_paused: false,
            direction: -1,
            ticks: 0,
        }
    }

    pub fn restore(paused: bool, napping: bool) -> Self {
        let mut brain = Self::new();
        brain.walking_paused = paused;
        if napping {
            brain.toggle_sleep();
        }
        brain
    }

    pub fn is_sleeping(&self) -> bool {
        matches!(self.state, State::Sleeping(_))
    }

    pub fn walking_paused(&self) -> bool {
        self.walking_paused
    }

    pub fn toggle_sleep(&mut self) {
        self.state = if self.is_sleeping() {
            State::Idle
        } else {
            State::Sleeping(SleepCause::Manual)
        };
        self.ticks = 0;
    }

    pub fn toggle_walking(&mut self) {
        self.walking_paused = !self.walking_paused;
        self.rest();
    }

    pub fn rest(&mut self) {
        if !self.is_sleeping() {
            self.state = State::Idle;
        }
        self.ticks = 0;
    }

    pub fn tick_with_idle(&mut self, dragging: bool, idle_ms: u32) -> i32 {
        // Pointer movement (including opening the menu) must not end a manual nap.
        if self.state == State::Sleeping(SleepCause::Manual) {
            return 0;
        }
        if !dragging && idle_ms >= SLEEP_AFTER_MS {
            self.state = State::Sleeping(SleepCause::Inactivity);
            self.ticks = 0;
            return 0;
        }
        if self.is_sleeping() || dragging || self.walking_paused {
            self.state = State::Idle;
            self.ticks = 0;
            return 0;
        }

        self.ticks += 1;
        match self.state {
            State::Sleeping(_) => 0,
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
            b.tick_with_idle(false, 0);
        }

        assert_eq!(b.state, State::Walking);
        assert_eq!(b.tick_with_idle(false, 0), -4);
    }

    #[test]
    fn dragging_stops_movement() {
        let mut b = Behavior::new();
        b.state = State::Walking;

        assert_eq!(b.tick_with_idle(true, 0), 0);
        assert_eq!(b.state, State::Idle);
    }

    #[test]
    fn reverses_direction() {
        let mut b = Behavior::new();
        b.state = State::Walking;

        b.reverse();

        assert_eq!(b.tick_with_idle(false, 0), 4);
    }

    #[test]
    fn returns_to_idle() {
        let mut b = Behavior::new();
        b.state = State::Walking;

        for _ in 0..60 {
            b.tick_with_idle(false, 0);
        }

        assert_eq!(b.state, State::Idle);
    }
}

#[cfg(test)]
mod sleep_tests {
    use super::*;

    #[test]
    fn sleeps_after_inactivity() {
        let mut b = Behavior::new();
        assert_eq!(b.tick_with_idle(false, 15_000), 0);
        assert_eq!(b.state, State::Sleeping(SleepCause::Inactivity));
    }

    #[test]
    fn wakes_after_input() {
        let mut b = Behavior::new();
        b.tick_with_idle(false, 15_000);
        b.tick_with_idle(false, 0);
        assert_eq!(b.state, State::Idle);
    }

    #[test]
    fn sleeping_stops_movement() {
        let mut b = Behavior::new();
        b.state = State::Walking;
        assert_eq!(b.tick_with_idle(false, 20_000), 0);
        assert_eq!(b.state, State::Sleeping(SleepCause::Inactivity));
    }

    #[test]
    fn dragging_prevents_sleep() {
        let mut b = Behavior::new();
        b.tick_with_idle(true, 20_000);
        assert_eq!(b.state, State::Idle);
    }

    #[test]
    fn remains_awake_before_threshold() {
        let mut b = Behavior::new();
        b.tick_with_idle(false, 14_999);
        assert_eq!(b.state, State::Idle);
    }

    #[test]
    fn manual_nap_survives_inactivity_input_and_dragging() {
        let mut b = Behavior::new();
        b.state = State::Walking;
        b.toggle_sleep();
        for (dragging, idle_ms) in [(false, 0), (false, 20_000), (true, 0), (false, 0)] {
            assert_eq!(b.tick_with_idle(dragging, idle_ms), 0);
            assert_eq!(b.state, State::Sleeping(SleepCause::Manual));
        }
    }

    #[test]
    fn manual_wake_restarts_the_rest_period() {
        let mut b = Behavior::new();
        for _ in 0..39 {
            b.tick_with_idle(false, 0);
        }
        b.toggle_sleep();
        b.toggle_sleep();
        assert_eq!(b.state, State::Idle);
        for _ in 0..40 {
            assert_eq!(b.tick_with_idle(false, 0), 0);
        }
        assert_eq!(b.tick_with_idle(false, 0), -4);
    }

    #[test]
    fn pausing_stops_walking_and_resuming_keeps_direction() {
        let mut b = Behavior::new();
        b.reverse();
        b.state = State::Walking;
        b.toggle_walking();
        assert!(b.walking_paused());
        for _ in 0..120 {
            assert_eq!(b.tick_with_idle(false, 0), 0);
        }
        assert_eq!(b.state, State::Idle);
        b.toggle_walking();
        assert!(!b.walking_paused());
        for _ in 0..40 {
            assert_eq!(b.tick_with_idle(false, 0), 0);
        }
        assert_eq!(b.tick_with_idle(false, 0), 4);
    }

    #[test]
    fn automatic_sleep_and_wake_still_work_while_paused() {
        let mut b = Behavior::new();
        b.toggle_walking();
        b.tick_with_idle(false, SLEEP_AFTER_MS);
        assert!(b.is_sleeping());
        b.tick_with_idle(false, 0);
        assert_eq!(b.state, State::Idle);
        assert!(b.walking_paused());
    }

    #[test]
    fn changing_walk_setting_does_not_wake_the_monkey() {
        let mut b = Behavior::new();
        b.toggle_sleep();
        b.toggle_walking();
        assert!(b.is_sleeping());
        b.toggle_sleep();
        assert!(!b.is_sleeping());
        assert!(b.walking_paused());
    }
}

#[cfg(test)]
mod restore_tests {
    use super::*;

    #[test]
    fn returning_from_the_editor_rests_without_changing_preferences() {
        let mut b = Behavior::new();
        b.state = State::Walking;
        b.rest();
        for _ in 0..40 {
            assert_eq!(b.tick_with_idle(false, 0), 0);
        }
        assert_eq!(b.tick_with_idle(false, 0), -4);
        let mut b = Behavior::restore(true, true);
        b.rest();
        assert!(b.is_sleeping() && b.walking_paused());
    }

    #[test]
    fn restored_manual_nap_survives_input_and_remembers_pause() {
        let mut b = Behavior::restore(true, true);
        assert_eq!(b.tick_with_idle(false, 0), 0);
        assert!(b.is_sleeping());
        b.toggle_sleep();
        assert!(!b.is_sleeping() && b.walking_paused());
    }

    #[test]
    fn restored_pause_allows_normal_sleep_and_wake() {
        let mut b = Behavior::restore(true, false);
        assert!(!b.is_sleeping());
        b.tick_with_idle(false, SLEEP_AFTER_MS);
        assert!(b.is_sleeping());
        b.tick_with_idle(false, 0);
        assert!(!b.is_sleeping() && b.walking_paused());
    }
}
