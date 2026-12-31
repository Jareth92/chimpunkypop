pub const SCALE: i32 = 4;
pub const WIDTH: i32 = 80;
pub const HEIGHT: i32 = 80;

pub const MONKEY: [&str; 20] = [
    "....................",
    "......BBBBBBBB......",
    "....BBBBBBBBBBBB....",
    "...BBBBDDDDBBBBBB...",
    "..BBBDDDDDDDDBBBBB..",
    ".BBBDDDDDDDDDDBBBBB.",
    "BBDDDDKDDKDDDDDDBBBB",
    "BBDDDDKDDKDDDDDDBBBB",
    "BBDDDDDDDDDDDDDDBBBB",
    ".BBDDDMMMMMDDDDBBBB.",
    "..BBDDDDDDDDDDBBBB..",
    "....BBBBBBBBBBBB....",
    ".....BPPPPPPPPB.....",
    "....BBPPPPPPPPBB....",
    "...BBBPPWWPPPPBBB...",
    "...BBBPPPPPPPPBBB...",
    ".....BPPPPPPPPB.....",
    ".....BBBBBBBBBB.....",
    ".....BBB....BBB.....",
    "....................",
];

pub fn color(pixel: char) -> Option<(u8, u8, u8)> {
    match pixel {
        'B' => Some((128, 81, 62)),
        'D' => Some((242, 197, 156)),
        'K' => Some((37, 28, 40)),
        'M' => Some((179, 105, 112)),
        'P' => Some((223, 146, 181)),
        'W' => Some((248, 228, 236)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprite_dimensions_are_valid() {
        assert_eq!(MONKEY.len(), 20);
        assert!(MONKEY.iter().all(|row| row.len() == 20));
    }

    #[test]
    fn transparent_pixel_has_no_color() {
        assert_eq!(color('.'), None);
    }

    #[test]
    fn visible_pixel_has_color() {
        assert!(color('B').is_some());
    }

    #[test]
    fn scaled_dimensions_are_valid() {
        assert_eq!(WIDTH, 20 * SCALE);
        assert_eq!(HEIGHT, 20 * SCALE);
    }
}
