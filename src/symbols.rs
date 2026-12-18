//! Small antialiased line icons shared by the GDI and X11 editors.
use super::Canvas;
use std::cell::RefCell;
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Icon {
    Ridge,
    Cube,
    Diamond,
    Lock,
    Hidden,
    Search,
    Move,
    Rotate,
    Scale,
    Light,
    Planet,
    Play,
    Save,
    Folder,
    Undo,
    Redo,
    Plus,
    Stats,
    Layers,
    Star,
    Spin,
    Build,
    Hover,
}
use Icon::*;
type Cache = std::collections::HashMap<(Icon, u32, u32), Vec<u32>>;
thread_local! { static ICONS:RefCell<Cache>=RefCell::new(Cache::default()); }
impl Canvas {
    pub(super) fn icon(&self, x: i32, y: i32, id: Icon, ink: u32, bg: u32) {
        let size = if id == Ridge { 32 } else { 16 };
        ICONS.with_borrow_mut(|icons| {
            let pixels = icons
                .entry((id, ink, bg))
                .or_insert_with(|| raster(id, size, ink, bg));
            self.image(x, y, size, size, pixels);
        });
    }
}
fn raster(id: Icon, size: usize, ink: u32, bg: u32) -> Vec<u32> {
    let mut coverage = vec![0f32; size * size];
    let mut path = |points: &[(i32, i32)], width: f32| {
        for seg in points.windows(2) {
            let [(a, b), (c, d)] = [seg[0], seg[1]];
            let (dx, dy) = ((c - a) as f32, (d - b) as f32);
            for (i, p) in coverage.iter_mut().enumerate() {
                let x = (i % size) as f32 + 0.5 - a as f32;
                let y = (i / size) as f32 + 0.5 - b as f32;
                let t = ((dx * x + dy * y) / (dx * dx + dy * dy).max(1.)).clamp(0., 1.);
                let distance = (x - dx * t).hypot(y - dy * t);
                *p = p.max((0.5 + width * 0.5 - distance).min(1.));
            }
        }
    };
    match id {
        Ridge => {
            path(&[(2, 25), (13, 6), (19, 16)], 3.3);
            path(&[(11, 25), (21, 10), (30, 25), (21, 25)], 3.3);
            path(&[(25, 5), (25, 5)], 4.);
        }
        Play => {
            for x in 3..=13 {
                let n = (14 - x) / 2;
                path(&[(x, 8 - n), (x, 8 + n)], 1.9)
            }
        }
        Move => {
            path(&[(1, 8), (15, 8)], 1.5);
            path(&[(8, 1), (8, 15)], 1.5);
            for line in [
                [(3, 6), (1, 8), (3, 10)],
                [(13, 6), (15, 8), (13, 10)],
                [(6, 3), (8, 1), (10, 3)],
                [(6, 13), (8, 15), (10, 13)],
            ] {
                path(&line, 1.4)
            }
        }
        Rotate | Spin => {
            path(
                &[
                    (13, 6),
                    (11, 3),
                    (8, 2),
                    (5, 3),
                    (2, 6),
                    (2, 10),
                    (5, 13),
                    (8, 14),
                    (11, 13),
                    (14, 10),
                ],
                1.5,
            );
            path(&[(9, 6), (14, 6), (14, 1)], 1.5)
        }
        Scale => {
            path(&[(5, 3), (2, 3), (2, 14), (13, 14), (13, 11)], 1.5);
            path(&[(8, 2), (14, 2), (14, 8)], 1.5);
            path(&[(6, 10), (14, 2)], 1.5)
        }
        Cube => {
            path(
                &[(8, 1), (14, 4), (14, 12), (8, 15), (2, 12), (2, 4), (8, 1)],
                1.35,
            );
            path(&[(2, 4), (8, 7), (14, 4)], 1.25);
            path(&[(8, 7), (8, 15)], 1.25)
        }
        Layers => {
            path(&[(8, 1), (15, 5), (8, 9), (1, 5), (8, 1)], 1.5);
            for k in [8, 11] {
                path(&[(1, k), (8, k + 4), (15, k)], 1.3)
            }
        }
        Diamond => path(&[(8, 1), (14, 8), (8, 15), (2, 8), (8, 1), (8, 15)], 1.45),
        Lock => {
            path(&[(3, 7), (13, 7), (13, 14), (3, 14), (3, 7)], 1.4);
            path(&[(5, 7), (5, 4), (7, 2), (9, 2), (11, 4), (11, 7)], 1.5)
        }
        Hidden => {
            path(&[(1, 7), (4, 10), (8, 11), (12, 10), (15, 7)], 1.5);
            path(&[(2, 2), (14, 14)], 1.4)
        }
        Search => {
            path(
                &[
                    (7, 2),
                    (10, 3),
                    (12, 6),
                    (11, 10),
                    (8, 12),
                    (4, 11),
                    (2, 8),
                    (3, 4),
                    (7, 2),
                ],
                1.5,
            );
            path(&[(11, 11), (15, 15)], 1.8)
        }
        Save => {
            path(&[(2, 2), (11, 2), (14, 5), (14, 14), (2, 14), (2, 2)], 1.4);
            path(&[(5, 14), (5, 9), (11, 9), (11, 14)], 1.3);
            path(&[(6, 3), (6, 5), (10, 5)], 1.4)
        }
        Folder => path(
            &[(1, 13), (1, 3), (6, 3), (8, 5), (15, 5), (15, 13), (1, 13)],
            1.4,
        ),
        Undo | Redo => {
            let k = |x| if id == Redo { 16 - x } else { x };
            path(&[(k(6), 2), (k(2), 6), (k(6), 10)], 1.5);
            path(&[(k(2), 6), (k(10), 6), (k(13), 8), (k(14), 13)], 1.5)
        }
        Plus => {
            path(&[(8, 2), (8, 14)], 1.7);
            path(&[(2, 8), (14, 8)], 1.7)
        }
        Stats => {
            for (x, y) in [(3, 9), (8, 3), (13, 6)] {
                path(&[(x, 14), (x, y)], 2.3)
            }
        }
        Build => {
            path(&[(7, 3), (2, 3), (2, 14), (13, 14), (13, 9)], 1.5);
            path(&[(9, 2), (14, 2), (14, 7)], 1.5);
            path(&[(6, 10), (14, 2)], 1.5)
        }
        Planet => {
            path(
                &[
                    (8, 2),
                    (11, 3),
                    (13, 5),
                    (14, 8),
                    (13, 11),
                    (11, 13),
                    (8, 14),
                    (5, 13),
                    (3, 11),
                    (2, 8),
                    (3, 5),
                    (5, 3),
                    (8, 2),
                ],
                1.35,
            );
            path(&[(1, 8), (15, 8)], 1.3);
            path(
                &[(8, 2), (6, 6), (6, 10), (8, 14), (10, 10), (10, 6), (8, 2)],
                1.1,
            )
        }
        Light => {
            path(&[(8, 6), (10, 8), (8, 10), (6, 8), (8, 6)], 2.5);
            for (a, b) in [
                (-1, -1),
                (0, -1),
                (1, -1),
                (-1, 0),
                (1, 0),
                (-1, 1),
                (0, 1),
                (1, 1),
            ] {
                let n = if a * b == 0 { 7 } else { 5 };
                path(
                    &[(8 + a * n, 8 + b * n), (8 + a * (n - 1), 8 + b * (n - 1))],
                    1.6,
                )
            }
        }
        Star => path(
            &[
                (8, 1),
                (10, 6),
                (15, 6),
                (11, 9),
                (12, 14),
                (8, 11),
                (4, 14),
                (5, 9),
                (1, 6),
                (6, 6),
                (8, 1),
            ],
            1.5,
        ),
        Hover => {
            path(&[(3, 7), (8, 2), (13, 7)], 1.5);
            path(&[(3, 14), (8, 9), (13, 14)], 1.5)
        }
    }
    coverage
        .into_iter()
        .map(|t| {
            let mix = |n: u32| {
                ((((bg >> n) & 255) as f32 * (1. - t) + ((ink >> n) & 255) as f32 * t).round()
                    as u32)
                    << n
            };
            mix(16) | mix(8) | mix(0)
        })
        .collect()
}
