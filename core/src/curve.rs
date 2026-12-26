// SPDX-License-Identifier: GPL-2.0-only
//! Custom acceleration curves of the pointer.
use crate::setting::number;
use alloc::string::String;

pub const NAMES: [&str; 3] = ["motionCurve", "scrollCurve", "fallbackCurve"];
/// The element that contains the curves.
pub(crate) const DEVICE: &str = "libinput/device";

const MIN_POINTS: usize = 2;
const MAX_POINTS: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Curve {
    /// The distance between two points.
    pub step: String,
    pub points: String,
}

impl Default for Curve {
    fn default() -> Self {
        Self {
            step: "1".into(),
            points: "0 1".into(),
        }
    }
}

impl Curve {
    pub fn is_valid(&self) -> bool {
        // Some locales write numbers with a comma.
        let number = |text: &str| number(&text.trim().replace(',', "."));
        let mut points = self.points.split_whitespace();
        number(&self.step).is_some_and(|step| step > 0.0)
            && (MIN_POINTS..=MAX_POINTS).contains(&points.clone().count())
            && points.all(|point| number(point).is_some_and(|point| point >= 0.0))
    }
}
