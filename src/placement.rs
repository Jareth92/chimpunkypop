use crate::sprite;

pub struct WorkArea {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl WorkArea {
    // A missing anchor is an explicit request to bring the monkey back to the center.
    pub fn position(&self, anchor: Option<(i32, i32)>) -> (i32, i32) {
        let max_x = (self.right - sprite::WIDTH).max(self.left);
        let max_y = (self.bottom - sprite::HEIGHT).max(self.top);
        match anchor {
            Some((x, y)) => (x.clamp(self.left, max_x), y.clamp(self.top, max_y)),
            None => (
                self.left + (max_x - self.left) / 2,
                self.top + (max_y - self.top) / 2,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: WorkArea = WorkArea {
        left: 0,
        top: 60,
        right: 1920,
        bottom: 1010,
    };

    #[test]
    fn closing_profile_keeps_the_original_position() {
        assert_eq!(AREA.position(Some((400, 300))), (400, 300));
    }

    #[test]
    fn entire_sprite_stays_in_the_work_area() {
        assert_eq!(AREA.position(Some((-50, 0))), (0, 60));
        assert_eq!(AREA.position(Some((1920, 1080))), (1840, 930));
    }

    #[test]
    fn rescue_centers_on_the_selected_monitor() {
        let left_display = WorkArea {
            left: -1920,
            right: 0,
            ..AREA
        };
        assert_eq!(left_display.position(None), (-1000, 495));
        assert_eq!(left_display.position(Some((-600, 95))), (-600, 95));
    }

    #[test]
    fn tiny_work_area_keeps_top_left_reachable() {
        let small = WorkArea {
            right: 60,
            bottom: 110,
            ..AREA
        };
        assert_eq!(small.position(None), (0, 60));
        assert_eq!(small.position(Some((320, 350))), (0, 60));
    }
}
