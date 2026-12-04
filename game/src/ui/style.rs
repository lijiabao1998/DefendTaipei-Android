//! One look for the menus and the loading screen.
//!
//! Real game pictures under a dark wash, plain type, and a single signal red for
//! the thing to press or the thing that is happening — the red of the public
//! alert and of the street's own signs. No gold, no outlined cards, no English
//! labels over Chinese text. Buttons are flat and nearly square.
//!
//! The surfaces are opaque greys picked in sRGB. Bevy blends UI in linear
//! light, where a translucent white lifts a dark panel far more than its
//! alpha suggests (7.5 % white reads as a mid grey), and grey text on it
//! disappears.

use bevy::prelude::*;

/// The darkest surface: behind every page and under the pictures.
pub const INK: Color = Color::srgb(0.047, 0.051, 0.059);
/// A raised panel over a picture.
pub const SHEET: Color = Color::srgba(0.035, 0.039, 0.047, 0.93);
/// An unselected card or row.
pub const QUIET: Color = Color::srgb(0.105, 0.11, 0.12);
/// A quiet button: a step lighter than the card it may sit on.
pub const RAISED: Color = Color::srgb(0.165, 0.17, 0.18);
/// The chosen card or option.
pub const CHOSEN: Color = Color::srgb(0.25, 0.255, 0.265);
/// A control that cannot be used now: a step darker than a card.
pub const SUNK: Color = Color::srgb(0.07, 0.075, 0.082);
/// Body text.
pub const TEXT: Color = Color::srgb(0.93, 0.93, 0.91);
/// Secondary text.
pub const DIM: Color = Color::srgb(0.62, 0.65, 0.67);
/// Text on a control that cannot be used.
pub const OFF: Color = Color::srgb(0.38, 0.40, 0.42);
/// The one accent: primary buttons, the chosen survivor, the loading bar.
pub const SIGNAL: Color = Color::srgb(0.80, 0.20, 0.16);
/// A hairline between groups.
pub const RULE: Color = Color::srgba(1.0, 1.0, 1.0, 0.12);

/// Corner radius of buttons and cards.
pub const RADIUS: f32 = 3.0;

/// The fixed size picked for a button of this height.
pub fn button_font(height: f32) -> f32 {
    if height <= 36.0 {
        13.0
    } else if height <= 48.0 {
        15.0
    } else {
        18.0
    }
}

/// The part of a `size` picture that covers a `viewport` without stretching,
/// centred on `focus` (fractions of the picture) as far as the picture allows.
pub fn cover_rect(size: Vec2, viewport: Vec2, focus: Vec2) -> Rect {
    if size.x <= 0.0 || size.y <= 0.0 || viewport.x <= 0.0 || viewport.y <= 0.0 {
        return Rect::from_corners(Vec2::ZERO, size.max(Vec2::ONE));
    }
    let scale = (viewport.x / size.x).max(viewport.y / size.y);
    let crop = viewport / scale;
    let centre = (size * focus).clamp(crop * 0.5, size - crop * 0.5);
    Rect::from_center_size(centre, crop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cover_crop_keeps_the_picture_shape_and_stays_inside_it() {
        let size = Vec2::new(1600.0, 1600.0);
        for viewport in [
            Vec2::new(390.0, 844.0),
            Vec2::new(1280.0, 720.0),
            Vec2::new(800.0, 360.0),
        ] {
            for focus in [Vec2::splat(0.5), Vec2::new(0.0, 1.0), Vec2::new(0.9, 0.1)] {
                let r = cover_rect(size, viewport, focus);
                assert!(r.min.x >= -0.01 && r.min.y >= -0.01, "{r:?}");
                assert!(
                    r.max.x <= size.x + 0.01 && r.max.y <= size.y + 0.01,
                    "{r:?}"
                );
                let ratio = r.width() / r.height();
                assert!((ratio - viewport.x / viewport.y).abs() < 1e-3);
            }
        }
    }
}
