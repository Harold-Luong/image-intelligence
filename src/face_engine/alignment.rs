use anyhow::{Result, ensure};
use image::{Rgb, RgbImage};

pub const FACE_SIZE: u32 = 112;

const TEMPLATE: [[f64; 2]; 5] = [
    [38.2946, 51.6963],
    [73.5318, 51.5014],
    [56.0252, 71.7366],
    [41.5493, 92.3655],
    [70.7299, 92.2041],
];

pub fn align_face(
    image: &RgbImage,
    landmarks: &[[f32; 2]; 5],
) -> Result<RgbImage> {
    ensure!(
        landmarks.iter().flatten().all(|v| v.is_finite()),
        "Invalid face landmarks"
    );

    let mut src_mean = [0.0_f64; 2];
    let mut dst_mean = [0.0_f64; 2];

    for i in 0..5 {
        for j in 0..2 {
            src_mean[j] += landmarks[i][j] as f64 / 5.0;
            dst_mean[j] += TEMPLATE[i][j] / 5.0;
        }
    }

    let mut denominator = 0.0_f64;
    let mut a = 0.0_f64;
    let mut b = 0.0_f64;

    for i in 0..5 {
        let x = landmarks[i][0] as f64 - src_mean[0];
        let y = landmarks[i][1] as f64 - src_mean[1];

        let u = TEMPLATE[i][0] - dst_mean[0];
        let v = TEMPLATE[i][1] - dst_mean[1];

        denominator += x * x + y * y;

        a += x * u + y * v;
        b += x * v - y * u;
    }

    ensure!(
        denominator > 1e-8,
        "Degenerate face landmarks"
    );

    a /= denominator;
    b /= denominator;

    let tx = dst_mean[0]
        - a * src_mean[0]
        + b * src_mean[1];

    let ty = dst_mean[1]
        - b * src_mean[0]
        - a * src_mean[1];

    let determinant = a * a + b * b;

    ensure!(
        determinant.is_finite() && determinant > 1e-12,
        "Invalid alignment transform"
    );

    let mut output = RgbImage::new(
        FACE_SIZE,
        FACE_SIZE,
    );

    // Inverse mapping from aligned image to source image.
    for y in 0..FACE_SIZE {
        for x in 0..FACE_SIZE {
            let dx = x as f64 - tx;
            let dy = y as f64 - ty;

            let sx = (a * dx + b * dy) / determinant;
            let sy = (-b * dx + a * dy) / determinant;

            output.put_pixel(
                x,
                y,
                sample_bilinear(image, sx, sy),
            );
        }
    }

    Ok(output)
}

fn sample_bilinear(
    image: &RgbImage,
    x: f64,
    y: f64,
) -> Rgb<u8> {
    let x0 = x.floor() as i64;
    let y0 = y.floor() as i64;

    let fx = x - x.floor();
    let fy = y - y.floor();

    let mut result = [0_u8; 3];

    for c in 0..3 {
        let p00 = get_channel(image, x0, y0, c);
        let p10 = get_channel(image, x0 + 1, y0, c);
        let p01 = get_channel(image, x0, y0 + 1, c);
        let p11 = get_channel(image, x0 + 1, y0 + 1, c);

        let value =
            p00 * (1.0 - fx) * (1.0 - fy)
            + p10 * fx * (1.0 - fy)
            + p01 * (1.0 - fx) * fy
            + p11 * fx * fy;

        result[c] = value.round().clamp(0.0, 255.0) as u8;
    }

    Rgb(result)
}

fn get_channel(
    image: &RgbImage,
    x: i64,
    y: i64,
    channel: usize,
) -> f64 {
    if x < 0 || y < 0
        || x >= image.width() as i64
        || y >= image.height() as i64
    {
        return 0.0;
    }

    image.get_pixel(x as u32, y as u32)[channel] as f64
}
