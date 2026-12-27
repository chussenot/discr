//! Shows a [`Frame`] in the window: enlarged by a whole factor, without
//! smoothing, centred, the rest left black.

use macroquad::prelude::*;

use crate::frame::{Frame, HEIGHT, WIDTH};

/// Where the picture goes in a window: the factor and the top left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub scale: f32,
    pub x: f32,
    pub y: f32,
}

/// The largest whole factor that fits, at least 1 (a window smaller than the
/// picture cuts it off), centred on whole pixels.
pub fn placement(window_width: f32, window_height: f32) -> Placement {
    let scale = (window_width / WIDTH as f32)
        .min(window_height / HEIGHT as f32)
        .floor()
        .max(1.0);
    Placement {
        scale,
        x: ((window_width - WIDTH as f32 * scale) / 2.0).floor(),
        y: ((window_height - HEIGHT as f32 * scale) / 2.0).floor(),
    }
}

/// The texture the frames are uploaded to. Needs a graphics context.
pub struct Canvas {
    texture: Texture2D,
}

impl Canvas {
    pub fn new() -> Self {
        let texture =
            Texture2D::from_image(&Image::gen_image_color(WIDTH as u16, HEIGHT as u16, BLACK));
        texture.set_filter(FilterMode::Nearest);
        Self { texture }
    }

    /// Clears the window and draws `frame` in it.
    pub fn show(&self, frame: &Frame) -> Placement {
        self.texture.update(&Image {
            bytes: frame.rgba(),
            width: WIDTH as u16,
            height: HEIGHT as u16,
        });
        let at = placement(screen_width(), screen_height());
        clear_background(BLACK);
        draw_texture_ex(
            &self.texture,
            at.x,
            at.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(WIDTH as f32 * at.scale, HEIGHT as f32 * at.scale)),
                ..Default::default()
            },
        );
        at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_is_enlarged_by_whole_factors_and_centred() {
        // rendering / "Large window": 1100x700 gives three times.
        let at = |scale, x, y| Placement { scale, x, y };
        assert_eq!(placement(1100.0, 700.0), at(3.0, 70.0, 50.0));
        assert_eq!(placement(960.0, 600.0), at(3.0, 0.0, 0.0));
        assert_eq!(placement(959.0, 600.0), at(2.0, 159.0, 100.0));
        assert_eq!(placement(300.0, 190.0), at(1.0, -10.0, -5.0));
    }
}
