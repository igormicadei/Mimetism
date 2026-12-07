use crate::model::{Point, Rect};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Collect,
    Train,
    Inference,
}

impl Page {
    pub fn label(self) -> &'static str {
        match self {
            Self::Collect => tr!("Collect data", "Coletar dados"),
            Self::Train => tr!("Train model", "Treinar modelo"),
            Self::Inference => tr!("Inference tests", "Testar inferência"),
        }
    }
}

pub const MIN_WIDTH_DIP: i32 = 836;
const WIDTH_DIP: i32 = 1016;
const HEIGHT_DIP: i32 = 656;
pub const RAIL: i32 = 174;
pub const BODY_LEFT: i32 = 199;
pub const TRAINING_STATS_TOP: i32 = 155;
const PROFILE_ACTIONS_WIDTH: i32 = 714;

#[derive(Clone, Copy)]
pub struct Frame {
    pub bounds: Rect,
    dpi: i32,
    pub right: i32,
    pub split: i32,
}

impl Frame {
    pub fn new(width: i32, height: i32, dpi: u32) -> Self {
        let dpi = dpi as i32;
        let bounds = Rect::centered(
            Point {
                x: width / 2,
                y: height / 2,
            },
            width.min((WIDTH_DIP * dpi + 48) / 96),
            height.min((HEIGHT_DIP * dpi + 48) / 96),
        );
        let right = bounds.width() * 96 / dpi - 25;
        let split = BODY_LEFT + (right - BODY_LEFT) * 53 / 100;
        Self {
            bounds,
            dpi,
            right,
            split,
        }
    }

    pub fn px(self, value: i32) -> i32 {
        (value * self.dpi + 48) / 96
    }

    pub fn area(self, left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect {
            left: self.bounds.left + self.px(left),
            top: self.bounds.top + self.px(top),
            right: self.bounds.left + self.px(right),
            bottom: self.bounds.top + self.px(bottom),
        }
    }

    pub fn nav(self, index: usize) -> Rect {
        let y = 118 + index as i32 * 55;
        self.area(14, y, RAIL - 14, y + 46)
    }

    pub fn collection(self) -> Rect {
        self.area(self.right - 373, 59, self.right - 164, 290)
    }
    pub fn profile_device(self) -> Rect {
        self.area(BODY_LEFT + 77, 113, BODY_LEFT + 266, 250)
    }

    pub fn full_screen(self) -> Rect {
        self.area(self.right - 149, 54, self.right, 91)
    }
    pub fn exit(self) -> Rect {
        self.area(14, 586, RAIL - 14, 632)
    }
    pub fn language(self) -> Rect {
        self.area(14, 465, RAIL - 8, 533)
    }
    pub fn setup(self) -> Rect {
        self.area(self.split + 30, 156, self.right - 17, 299)
    }
    pub fn tasks(self) -> Rect {
        self.area(BODY_LEFT + 16, 211, self.split - 16, 426)
    }
    pub fn displays(self) -> Rect {
        self.area(self.split + 30, 250, self.right - 17, 367)
    }

    pub fn filter(self, index: usize) -> Rect {
        let first = BODY_LEFT + 16;
        let size = (self.split - first - 10) / 5;
        let x = first + index as i32 * size;
        self.area(x, 166, x + size - 5, 199)
    }

    pub fn compact_profile_actions(self) -> bool {
        self.right - BODY_LEFT < PROFILE_ACTIONS_WIDTH
    }

    pub fn profile_actions(self) -> [Rect; 4] {
        if self.compact_profile_actions() {
            let middle = (BODY_LEFT + self.right) / 2;
            return [
                self.area(BODY_LEFT, 551, middle - 5, 590),
                self.area(middle + 5, 551, self.right, 590),
                self.area(BODY_LEFT, 597, middle - 5, 635),
                self.area(middle + 5, 597, self.right, 635),
            ];
        }
        [
            self.action(0, 124),
            self.action(134, 114),
            self.area(self.right - 294, 591, self.right - 152, 635),
            self.area(self.right - 142, 591, self.right, 635),
        ]
    }

    pub fn action(self, offset: i32, width: i32) -> Rect {
        self.area(BODY_LEFT + offset, 591, BODY_LEFT + offset + width, 635)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_actions_and_closed_picker_do_not_overlap_the_cards() {
        for (width, height, dpi) in [
            (700, 656, 96),
            (836, 656, 96),
            (1016, 656, 96),
            (1254, 984, 144),
            (1672, 1312, 192),
        ] {
            let frame = Frame::new(width, height, dpi);
            let picker = frame.profile_device();
            // The native dropdown rectangle includes its popup. Test the collapsed control.
            let closed_picker = Rect {
                bottom: picker.top + frame.px(36),
                ..picker
            };
            let cards = frame.area(BODY_LEFT, TRAINING_STATS_TOP, frame.right, 242);
            assert!(closed_picker.intersect(cards).is_none());
            let actions = frame.profile_actions();
            for (i, rect) in actions.into_iter().enumerate() {
                assert_eq!(frame.bounds.intersect(rect), Some(rect));
                assert!(rect.width() >= frame.px(110));
                assert!(rect.top >= frame.area(BODY_LEFT, 549, frame.right, 550).bottom);
                assert!(
                    actions[..i]
                        .iter()
                        .all(|previous| previous.intersect(rect).is_none())
                );
            }
            assert_eq!(actions[3].right, cards.right);
        }
    }

    #[test]
    fn the_shared_controls_and_actions_fit_the_workspace_at_high_dpi() {
        for (w, h, dpi) in [(836, 656, 96), (1254, 984, 144), (3200, 2000, 144)] {
            let frame = Frame::new(w, h, dpi);
            for rect in [
                frame.nav(0),
                frame.nav(2),
                frame.collection(),
                frame.full_screen(),
                frame.language(),
                frame.exit(),
                frame.tasks(),
                frame.displays(),
                frame.filter(4),
                frame.action(333, 115),
                frame.profile_device(),
            ] {
                assert_eq!(frame.bounds.intersect(rect), Some(rect));
            }
            assert!(frame.collection().intersect(frame.full_screen()).is_none());
            assert!(frame.tasks().intersect(frame.displays()).is_none());
            assert!(frame.nav(2).intersect(frame.exit()).is_none());
            assert!(frame.nav(2).intersect(frame.language()).is_none());
            assert!(frame.language().intersect(frame.exit()).is_none());
        }
    }
}
