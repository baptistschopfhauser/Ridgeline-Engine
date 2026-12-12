use super::render::Frame;
use std::collections::VecDeque;
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Full,
    Medium,
    Half,
    Auto,
}
pub struct Performance {
    mode: Mode,
    percent: usize,
    pressure: i32,
    pub samples: VecDeque<f32>,
    pub output: (usize, usize),
    pub pixels: Vec<u32>,
    pub expanded: bool,
}
impl Default for Performance {
    fn default() -> Self {
        Self {
            mode: Mode::Auto,
            percent: 100,
            pressure: 0,
            samples: VecDeque::with_capacity(90),
            output: (0, 0),
            pixels: vec![],
            expanded: false,
        }
    }
}
impl Performance {
    pub fn cycle(&mut self) {
        (self.mode, self.percent) = match self.mode {
            Mode::Full => (Mode::Medium, 75),
            Mode::Medium => (Mode::Half, 50),
            Mode::Half => (Mode::Auto, 100),
            Mode::Auto => (Mode::Full, 100),
        };
        self.pressure = 0;
    }
    pub fn adaptive(&mut self) {
        self.mode = Mode::Auto
    }
    pub fn label(&self) -> String {
        if self.mode == Mode::Auto {
            format!("Auto {}%", self.percent)
        } else {
            format!("Scale {}%", self.percent)
        }
    }
    pub fn record(&mut self, ms: f32) {
        if self.samples.len() >= 90 {
            self.samples.pop_front();
        }
        self.samples.push_back(ms);
        if self.mode == Mode::Auto {
            self.pressure = if ms > 12. {
                self.pressure.max(0) + 1
            } else if ms < 7. {
                self.pressure.min(0) - 1
            } else {
                0
            };
            if self.pressure >= 6 {
                self.percent = (self.percent - 10).max(50);
                self.pressure = 0
            } else if self.pressure <= -45 {
                self.percent = (self.percent + 10).min(100);
                self.pressure = 0
            }
        }
    }
    pub fn percentile(&self) -> f32 {
        let mut times: Vec<_> = self.samples.iter().copied().collect();
        if times.is_empty() {
            return 0.;
        }
        times.sort_by(f32::total_cmp);
        times[(times.len() * 95).div_ceil(100) - 1]
    }
    pub fn size(&self, (w, h): (usize, usize)) -> (usize, usize) {
        (
            (w * self.percent / 100).max(1),
            (h * self.percent / 100).max(1),
        )
    }
    pub fn update(&mut self, f: &Frame, dim: (usize, usize)) {
        self.output = dim;
        if (f.w, f.h) == dim {
            return;
        }
        let (w, h) = dim;
        self.pixels.resize(w * h, 0);
        let cols: Vec<_> = (0..w).map(|i| i * f.w / w).collect();
        for (y, row) in self.pixels.chunks_exact_mut(w).enumerate() {
            let base = y * f.h / h * f.w;
            for (p, &x) in row.iter_mut().zip(&cols) {
                *p = f.rgb[base + x]
            }
        }
    }
    pub fn pick(&self, f: &Frame, x: usize, y: usize) -> Option<usize> {
        let (w, h) = if self.output == (0, 0) {
            (f.w, f.h)
        } else {
            self.output
        };
        if x >= w || y >= h {
            return None;
        }
        let id = f.ids[(y * f.h / h) * f.w + x * f.w / w];
        id.checked_sub(1).map(|i| i as usize)
    }
}
#[test]
fn adaptive_limits_and_hysteresis() {
    let mut p = Performance::default();
    p.adaptive();
    for _ in 0..5 {
        p.record(24.)
    }
    assert_eq!(p.percent, 100);
    for _ in 0..70 {
        p.record(24.)
    }
    assert_eq!(p.percent, 50);
    assert_eq!(p.percentile(), 24.);
    for _ in 0..250 {
        p.record(4.)
    }
    assert_eq!(p.percent, 100);
    assert_eq!(p.percentile(), 4.);
    assert_eq!(p.samples.len(), 90);
}
