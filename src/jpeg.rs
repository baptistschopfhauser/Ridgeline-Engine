//! Baseline JPEG, one interleaved scan, grayscale or YCbCr. Tables and samples
//! are bounded before allocation. No metadata or external profiles are loaded.
use super::assets::{Res, Texture, dimensions, take};
use std::sync::LazyLock;
const ZIG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];
fn byte(b: &mut &[u8]) -> Res<u8> {
    Ok(take(b, 1)?[0])
}
fn word(b: &mut &[u8]) -> Res<usize> {
    Ok(u16::from_be_bytes(take(b, 2)?.try_into().unwrap()) as usize)
}
struct Bits<'a> {
    bytes: &'a [u8],
    bits: u8,
    left: u8,
}
impl Bits<'_> {
    fn bit(&mut self) -> Res<usize> {
        if self.left == 0 {
            self.bits = byte(&mut self.bytes)?;
            if self.bits == 255 && byte(&mut self.bytes)? != 0 {
                return Err("Unexpected JPEG marker");
            }
            self.left = 8;
        }
        self.left -= 1;
        Ok(((self.bits >> self.left) & 1) as usize)
    }
    fn signed(&mut self, count: u8) -> Res<i32> {
        if count == 0 {
            return Ok(0);
        }
        if count > 11 {
            return Err("Invalid JPEG amplitude");
        }
        let mut x = 0i32;
        for _ in 0..count {
            x = x * 2 + self.bit()? as i32
        }
        if x < (1 << (count - 1)) {
            x -= (1 << count) - 1
        }
        Ok(x)
    }
}
#[derive(Default)]
struct Table {
    rows: [Vec<u8>; 16],
}
impl Table {
    fn read(b: &mut &[u8]) -> Res<Self> {
        let counts = take(b, 16)?;
        let mut table = Self::default();
        let mut room = 1usize;
        for (&n, row) in counts.iter().zip(&mut table.rows) {
            room = (room * 2)
                .checked_sub(n as usize)
                .ok_or("Oversubscribed JPEG table")?;
            *row = take(b, n as usize)?.to_vec();
        }
        Ok(table)
    }
    fn symbol(&self, bits: &mut Bits) -> Res<u8> {
        let mut code = 0;
        for row in &self.rows {
            code = code * 2 + bits.bit()?;
            if let Some(&v) = row.get(code) {
                return Ok(v);
            }
            code -= row.len();
        }
        Err("Bad JPEG symbol")
    }
}
static BASIS: LazyLock<[[f32; 8]; 8]> = LazyLock::new(|| {
    std::array::from_fn(|x| {
        std::array::from_fn(|u| {
            let scale = if u == 0 {
                std::f32::consts::FRAC_1_SQRT_2
            } else {
                1.
            };
            0.5 * scale * ((2 * x + 1) as f32 * u as f32 * std::f32::consts::PI / 16.).cos()
        })
    })
});
fn idct(freq: [f32; 64]) -> [u8; 64] {
    let mut temp = [[0.; 8]; 8];
    for (j, row) in temp.iter_mut().enumerate() {
        for (x, v) in row.iter_mut().enumerate() {
            *v = (0..8).map(|k| BASIS[x][k] * freq[j * 8 + k]).sum::<f32>();
        }
    }
    std::array::from_fn(|i| {
        ((0..8)
            .map(|k| BASIS[i / 8][k] * temp[k][i % 8])
            .sum::<f32>()
            + 128.5) as u8
    })
}
#[derive(Default)]
struct Component {
    id: u8,
    sx: usize,
    sy: usize,
    quant: usize,
    dc: usize,
    ac: usize,
    prev: i32,
    blocks: Vec<[u8; 64]>,
}
impl Component {
    fn decode(&mut self, b: &mut Bits, tables: &[Table; 8], q: &[u8; 64]) -> Res<()> {
        self.blocks.clear();
        for _ in 0..self.sx * self.sy {
            let bits = tables[self.dc].symbol(b)?;
            self.prev = self
                .prev
                .checked_add(b.signed(bits)?)
                .filter(|x| (-32768..32768).contains(x))
                .ok_or("JPEG DC overflow")?;
            let mut freq = [0.; 64];
            freq[0] = self.prev as f32 * q[0] as f32;
            let mut i = 1;
            while i < 64 {
                let code = tables[self.ac + 4].symbol(b)?;
                if code == 0 {
                    break;
                }
                if code == 240 {
                    i += 16;
                    if i > 64 {
                        return Err("Bad JPEG run");
                    }
                    continue;
                }
                i += (code >> 4) as usize;
                let n = code & 15;
                if i >= 64 || n == 0 || n > 10 {
                    return Err("Bad JPEG AC");
                }
                freq[ZIG[i]] = b.signed(n)? as f32 * q[i] as f32;
                i += 1;
            }
            let block = if i == 1 {
                [(freq[0] * 0.125 + 128.5) as u8; 64]
            } else {
                idct(freq)
            };
            self.blocks.push(block)
        }
        Ok(())
    }
    fn sample(&self, x: usize, y: usize, mx: usize, my: usize) -> f32 {
        let x = x * self.sx / mx;
        let y = y * self.sy / my;
        self.blocks[y / 8 * self.sx + x / 8][y % 8 * 8 + x % 8] as f32
    }
}
pub fn parse(mut b: &[u8]) -> Res<Texture> {
    if word(&mut b)? != 0xffd8 {
        return Err("Bad JPEG signature");
    }
    let mut quant = [None; 4];
    let mut tables: [Table; 8] = Default::default();
    let (mut w, mut h, mut interval) = (0, 0, 0);
    let mut components = vec![];
    loop {
        if byte(&mut b)? != 255 {
            return Err("Expected JPEG marker");
        }
        let mut mark = byte(&mut b)?;
        while mark == 255 {
            mark = byte(&mut b)?
        }
        let n = word(&mut b)?.checked_sub(2).ok_or("JPEG section length")?;
        let mut p = take(&mut b, n)?;
        match mark {
            0xc0 => {
                if !components.is_empty() || byte(&mut p)? != 8 {
                    return Err("Use baseline JPEG");
                }
                h = word(&mut p)?;
                w = word(&mut p)?;
                dimensions(w, h)?;
                let n = byte(&mut p)?;
                if n != 1 && n != 3 {
                    return Err("Use grayscale or YCbCr JPEG");
                }
                for _ in 0..n {
                    let id = byte(&mut p)?;
                    let hv = byte(&mut p)?;
                    let q = byte(&mut p)? as usize;
                    let (sx, sy) = ((hv >> 4) as usize, (hv & 15) as usize);
                    if q > 3 || !(1..=4).contains(&sx) || !(1..=4).contains(&sy) {
                        return Err("Bad JPEG sampling");
                    }
                    components.push(Component {
                        id,
                        sx,
                        sy,
                        quant: q,
                        ..Default::default()
                    });
                }
            }
            0xdb => {
                while !p.is_empty() {
                    let i = byte(&mut p)? as usize;
                    if i > 3 {
                        return Err("Invalid JPEG quantization");
                    }
                    quant[i] = Some(<[u8; 64]>::try_from(take(&mut p, 64)?).unwrap())
                }
            }
            0xc4 => {
                while !p.is_empty() {
                    let spec = byte(&mut p)?;
                    if spec & 0xec != 0 {
                        return Err("Unsupported JPEG table");
                    }
                    tables[(spec >> 4) as usize * 4 + (spec & 15) as usize] = Table::read(&mut p)?
                }
            }
            0xdd => interval = word(&mut p)?,
            0xda => {
                if components.is_empty() || byte(&mut p)? as usize != components.len() {
                    return Err("JPEG single scan required");
                }
                for c in &mut components {
                    if byte(&mut p)? != c.id {
                        return Err("JPEG scan order");
                    }
                    let t = byte(&mut p)?;
                    c.dc = (t >> 4) as usize;
                    c.ac = (t & 15) as usize;
                    if c.dc > 3 || c.ac > 3 {
                        return Err("Bad JPEG scan tables");
                    }
                }
                if p != [0, 63, 0] {
                    return Err("Unsupported JPEG scan");
                }
                break;
            }
            0xe0..=0xef | 0xfe => (),
            _ => return Err("Use baseline JPEG, not progressive"),
        }
    }
    let mx = components.iter().map(|c| c.sx).max().unwrap();
    let my = components.iter().map(|c| c.sy).max().unwrap();
    let mut rgb = vec![0; w * h];
    let mut bits = Bits {
        bytes: b,
        bits: 0,
        left: 0,
    };
    let mut counter = 0;
    for top in (0..h).step_by(my * 8) {
        for left in (0..w).step_by(mx * 8) {
            if interval != 0 && counter > 0 && counter % interval == 0 {
                bits.left = 0;
                if word(&mut bits.bytes)? != 0xffd0 + ((counter / interval - 1) % 8) {
                    return Err("JPEG restart marker");
                }
                for c in &mut components {
                    c.prev = 0
                }
            }
            counter += 1;
            for c in &mut components {
                c.decode(
                    &mut bits,
                    &tables,
                    quant[c.quant].as_ref().ok_or("Missing JPEG table")?,
                )?
            }
            for y in 0..(h - top).min(my * 8) {
                for x in 0..(w - left).min(mx * 8) {
                    let l = components[0].sample(x, y, mx, my);
                    let (u, v) = if components.len() == 3 {
                        (
                            components[1].sample(x, y, mx, my) - 128.,
                            components[2].sample(x, y, mx, my) - 128.,
                        )
                    } else {
                        (0., 0.)
                    };
                    rgb[(top + y) * w + left + x] = u32::from_le_bytes([
                        (l + 1.772 * u + 0.5) as u8,
                        (l - 0.344136 * u - 0.714136 * v + 0.5) as u8,
                        (l + 1.402 * v + 0.5) as u8,
                        255,
                    ]);
                }
            }
        }
    }
    if !bits.bytes.starts_with(&[255, 217]) {
        return Err("Missing JPEG end");
    }
    Ok(Texture { w, h, rgb })
}
#[test]
fn baseline_jpeg_subsampled() {
    let b = include_bytes!("../tests/data/gradient.jpg");
    let tex = parse(b).unwrap();
    assert_eq!((tex.w, tex.h), (33, 19));
    let mut error = 0;
    for (i, &c) in tex.rgb.iter().enumerate() {
        let [b, g, r, a] = c.to_le_bytes();
        assert_eq!(a, 255);
        error += r.abs_diff((i % 33 * 7) as u8) as usize
            + g.abs_diff((i / 33 * 12) as u8) as usize
            + b.abs_diff(100) as usize;
    }
    assert!(error < tex.rgb.len() * 3 * 9, "total error {error}");
    for i in 0..b.len() {
        assert!(parse(&b[..i]).is_err(), "truncated JPEG at {i}")
    }
}
