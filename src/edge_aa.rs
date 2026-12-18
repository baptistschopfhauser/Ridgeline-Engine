//! Spatial edge anti-aliasing for the final 3D colour buffer.
//! Use display-referred luma to find high-contrast edges, walk in both
//! tangent directions and blend across the shorter end of a staircase.
//! Retain only one original colour row in addition to the luma buffer.
#[derive(Default)]
pub(super) struct Filter {
    luma: Vec<u8>,
    previous: Vec<u32>,
}
#[inline]
fn luma(c: u32) -> u8 {
    (((c >> 16 & 255) * 77 + (c >> 8 & 255) * 150 + (c & 255) * 29) >> 8) as u8
}
#[inline]
fn mix(a: u32, b: u32, t: u32) -> u32 {
    let channel = |mask| (((a & mask) * (256 - t) + (b & mask) * t) >> 8) & mask;
    channel(0xff00ff) | channel(0xff00)
}
impl Filter {
    pub fn bytes(&self) -> usize {
        self.luma.capacity() + 4 * self.previous.capacity()
    }
    pub fn run(&mut self, colors: &mut [u32], w: usize, h: usize) {
        if w < 3 || h < 3 {
            return;
        }
        self.luma.clear();
        self.luma.extend(colors.iter().copied().map(luma));
        let y = &self.luma;
        self.previous.clear();
        self.previous.extend_from_slice(&colors[..w]);
        for row in 1..h - 1 {
            let begin = row * w;
            for x in 1..w - 1 {
                let i = begin + x;
                let c = colors[i];
                let north = std::mem::replace(&mut self.previous[x], c);
                let m = y[i];
                let [n, s, e, b] = [y[i - w], y[i + w], y[i + 1], y[i - 1]];
                let high = m.max(n).max(s).max(e).max(b);
                let low = m.min(n).min(s).min(e).min(b);
                if high - low < 16.max(high / 8) {
                    continue;
                }
                // Compare curvature over the whole 3x3 neighbourhood. The
                // centre gradients alone tie precisely at staircase corners.
                let second = |at: usize, step: usize| {
                    (y[at - step] as i32 + y[at + step] as i32 - 2 * y[at] as i32).abs()
                };
                let along_x = second(i - 1, w) + 2 * second(i, w) + second(i + 1, w);
                let along_y = second(i - w, 1) + 2 * second(i, 1) + second(i + w, 1);
                let horizontal = along_x >= along_y;
                let (across, adjacent) = if horizontal {
                    if m.abs_diff(n) > m.abs_diff(s) {
                        (i - w, north)
                    } else {
                        (i + w, colors[i + w])
                    }
                } else if m.abs_diff(b) > m.abs_diff(e) {
                    (
                        i - 1,
                        if x == 1 {
                            colors[i - 1]
                        } else {
                            self.previous[x - 1]
                        },
                    )
                } else {
                    (i + 1, colors[i + 1])
                };
                let other = y[across];
                let mid = m as i32 + other as i32;
                let threshold = i32::from(m.abs_diff(other)) / 2;
                let (stride, left, right) = if horizontal {
                    (1, x, w - x - 1)
                } else {
                    (w, row, h - row - 1)
                };
                // Most edge pixels belong to straight spans. Do not blur
                // straight edges or walk past the image boundaries.
                let search = |reverse: bool, limit: usize| {
                    for d in 1..=limit.min(8) {
                        let step = d * stride;
                        let at = |j| if reverse { j - step } else { j + step };
                        let diff = y[at(i)] as i32 + y[at(across)] as i32 - mid;
                        if diff.abs() > threshold {
                            return (d, (diff > 0) == (m < other));
                        }
                    }
                    (9, false)
                };
                let (a, valid_a) = search(true, left);
                let (b, valid_b) = search(false, right);
                if a == 1 && b == 1 && along_x == along_y {
                    colors[i] = mix(c, adjacent, 40);
                    continue;
                }
                if a == b || !(if a < b { valid_a } else { valid_b }) {
                    continue;
                }
                let amount = (128 - 256 * a.min(b) / (a + b)) as u32;
                colors[i] = mix(c, adjacent, amount);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn straight_lines_survive_and_stair_steps_soften() {
        let mut f = Filter::default();
        for (w, h) in [(0, 0), (2, 2), (3, 3), (37, 23)] {
            let mut plane = vec![0x415369; w * h];
            f.run(&mut plane, w, h);
            assert_eq!(plane, vec![0x415369; w * h]);
        }
        let mut stripe: Vec<_> = (0..400)
            .map(|p| if p % 20 < 10 { 0xffffff } else { 0 })
            .collect();
        let original = stripe.clone();
        f.run(&mut stripe, 20, 20);
        assert_eq!(stripe, original);
        let mut edge: Vec<_> = (0..400)
            .map(|p| if p % 20 < p / 60 + 4 { 0xffffff } else { 0 })
            .collect();
        let original = edge.clone();
        f.run(&mut edge, 20, 20);
        assert!(edge.iter().filter(|&&c| c != 0 && c != 0xffffff).count() > 4);
        for i in 0usize..400 {
            if (i % 20).abs_diff(i / 60 + 4) > 1 {
                assert_eq!(original[i], edge[i]);
            }
        }
    }
}
