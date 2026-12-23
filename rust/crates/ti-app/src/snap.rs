//! `--snap`: the window's picture on the blue gradient of `SnapAndExit`, as a PNG.

use std::path::Path;

/// `LinearGradientBrush(rgb(70,110,200), rgb(30,55,140), 60)`: WPF puts the start at the top left and the end at
/// (cos 60, sin 60) of the box, in pixels; the colour follows the projection on that line.
fn background(x: f32, y: f32, width: f32, height: f32) -> [f32; 3] {
    let (ex, ey) = (width * 0.5, height * 0.866_025_4);
    let t = ((x * ex + y * ey) / (ex * ex + ey * ey)).clamp(0.0, 1.0);
    let mix = |a: f32, b: f32| a + (b - a) * t;
    // Blue, green, red.
    [mix(200.0, 140.0), mix(110.0, 55.0), mix(70.0, 30.0)]
}

/// Puts premultiplied BGRA pixels over the gradient; the result is opaque.
pub fn compose(width: u32, height: u32, pixels: &mut [u8]) {
    let (w, h) = (width.max(1) as f32, height.max(1) as f32);
    for (i, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let x = (i as u32 % width.max(1)) as f32 + 0.5;
        let y = (i as u32 / width.max(1)) as f32 + 0.5;
        let under = background(x, y, w, h);
        let through = 1.0 - f32::from(pixel[3]) / 255.0;
        for c in 0..3 {
            pixel[c] = (f32::from(pixel[c]) + under[c] * through)
                .round()
                .min(255.0) as u8;
        }
        pixel[3] = 255;
    }
}

pub fn save(
    path: &Path,
    width: u32,
    height: u32,
    mut pixels: Vec<u8>,
) -> windows::core::Result<()> {
    compose(width, height, &mut pixels);
    ti_win::wic::encode_png_pbgra(path, &pixels, width, height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_pixels_show_the_gradient_and_solid_ones_stay() {
        let mut pixels = vec![0, 0, 0, 0, 10, 20, 30, 255];
        compose(2, 1, &mut pixels);
        assert_eq!(&pixels[4..], [10, 20, 30, 255]);
        assert!(pixels[0] > 150 && pixels[2] < 70 && pixels[3] == 255);
    }
}
