//! Procedural sample files use the same import path as external content.
use std::{
    fs,
    io::{self, Write},
    path::Path,
};
pub(super) fn png(pixel: impl Fn(usize, usize) -> [u8; 3]) -> io::Result<Vec<u8>> {
    image_png(128, 128, pixel)
}
pub(crate) fn image_png(
    w: usize,
    h: usize,
    pixel: impl Fn(usize, usize) -> [u8; 3],
) -> io::Result<Vec<u8>> {
    use flate2::{Compression, write::ZlibEncoder};
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |tag: &[u8], bytes: &[u8]| {
        png.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
        let p = png.len();
        png.extend_from_slice(tag);
        png.extend_from_slice(bytes);
        png.extend_from_slice(&crc32fast::hash(&png[p..]).to_be_bytes());
    };
    let mut header = vec![];
    header.extend_from_slice(&(w as u32).to_be_bytes());
    header.extend_from_slice(&(h as u32).to_be_bytes());
    header.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(b"IHDR", &header);
    let mut z = ZlibEncoder::new(vec![], Compression::fast());
    for y in 0..h {
        z.write_all(&[0])?;
        for x in 0..w {
            z.write_all(&pixel(x, y))?
        }
    }
    chunk(b"IDAT", &z.finish()?);
    chunk(b"IEND", &[]);
    Ok(png)
}
fn pine() -> String {
    let mut text = String::new();
    for (i, (r, h, y)) in [
        (0.23, 1.9, 0.),
        (1.6, 2.4, 1.),
        (1.22, 2.1, 2.2),
        (0.85, 1.9, 3.35),
    ]
    .into_iter()
    .enumerate()
    {
        let base = i * 9 + 1;
        for j in 0..8 {
            let (s, c) = (j as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
            text += &format!("v {} {y} {}\n", r * s, r * c)
        }
        text += &format!("v 0 {} 0\n", y + h);
        for j in 0..8 {
            text += &format!("f {} {} {}\n", base + j, base + (j + 1) % 8, base + 8)
        }
    }
    text
}
const CABIN: &str = "v -2 0 -2
v 2 0 -2
v 2 2 -2
v -2 2 -2
v -2 0 2
v 2 0 2
v 2 2 2
v -2 2 2
v 0 3.5 -2
v 0 3.5 2
vt 0 0
vt 1 0
vt 1 1
vt 0 1
vt 0.5 1
f 1/1 2/2 3/3 4/4
f 5/1 6/2 7/3 8/4
f 1/1 5/2 8/3 4/4
f 2/1 6/2 7/3 3/4
f 4/1 3/2 9/5
f 8/1 7/2 10/5
f 4/1 8/2 10/3 9/4
f 3/1 7/2 10/3 9/4
f 1/1 2/2 6/3 5/4";
pub fn seed(root: &Path) -> io::Result<()> {
    let dir = root.join("Starter");
    if dir.exists() {
        return Ok(());
    }
    fs::create_dir_all(&dir)?;
    let put = |name: &str, bytes: &[u8]| fs::File::create_new(dir.join(name))?.write_all(bytes);
    put("Cabin.obj", CABIN.as_bytes())?;
    put("Pine.obj", pine().as_bytes())?;
    put(
        "Checker.png",
        &png(|x, y| {
            if (x / 16 + y / 16) % 2 == 0 {
                [236, 237, 228]
            } else {
                [39, 58, 77]
            }
        })?,
    )?;
    put(
        "Brick.png",
        &png(|x, y| {
            let x = (x + y / 16 * 16) % 128;
            if y % 16 < 2 || x % 32 < 2 {
                [225, 198, 168]
            } else {
                [168 + ((x * 13 + y * 7) % 29) as u8, 79, 53]
            }
        })?,
    )?;
    put(
        "Facade.png",
        &png(|x, y| {
            if x % 16 < 3 || y % 16 < 4 {
                [50, 67, 86]
            } else if (x / 16 * 7 + y / 16 * 3) % 5 == 0 {
                [248, 197, 125]
            } else {
                [95, 142, 171]
            }
        })?,
    )?;
    put(
        "Stripes.png",
        &png(|x, y| {
            if (x + y) % 32 < 16 {
                [240, 174, 42]
            } else {
                [36, 41, 52]
            }
        })?,
    )
}
