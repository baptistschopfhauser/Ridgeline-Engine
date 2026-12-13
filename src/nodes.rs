//! Modal material workspace. Node numbers remain stable when moving cards.
use super::*;
use openworld_engine::graph::{Graph, Node, Node::*};
type P = [i32; 2];
fn inputs(n: Node) -> Vec<u8> {
    match n {
        Transform(i, ..) | Waves(i) | Noise(i) | Checker(i) | Bands(i) | Output(i) => vec![i],
        Mix(a, b, t) => vec![a, b, t],
        _ => vec![],
    }
}
pub fn connect(graph: &Graph, src: u8, dst: usize, port: usize) -> Result<Graph, String> {
    let mut next = graph.clone();
    let input = match (next.nodes.get_mut(dst), port) {
        (
            Some(
                Transform(k, ..)
                | Waves(k)
                | Noise(k)
                | Checker(k)
                | Bands(k)
                | Output(k)
                | Mix(k, _, _),
            ),
            0,
        ) => k,
        (Some(Mix(_, k, _)), 1) => k,
        (Some(Mix(_, _, k)), 2) => k,
        _ => return Err("Choose an input socket".into()),
    };
    *input = src;
    next.validate()?;
    Ok(next)
}
#[derive(Clone, Copy)]
enum Drag {
    Node(usize, P),
    Wire(usize),
    Pan(P),
}
pub struct Board {
    pub open: bool,
    coords: [P; 32],
    pan: P,
    selected: Option<usize>,
    drag: Option<Drag>,
    scale: f64,
    cache: Option<(Graph, Vec<u32>)>,
}
impl Default for Board {
    fn default() -> Self {
        let mut coords =
            std::array::from_fn(|i| [45 + ((i % 5) * 177) as i32, 500 + ((i / 5) * 135) as i32]);
        coords[..6].copy_from_slice(&[
            [34, 265],
            [218, 265],
            [218, 110],
            [218, 420],
            [430, 265],
            [632, 265],
        ]);
        Self {
            open: false,
            coords,
            pan: [0; 2],
            selected: None,
            drag: None,
            scale: 1.,
            cache: None,
        }
    }
}
fn near(a: P, b: P) -> bool {
    (a[0] - b[0]).abs() < 11 && (a[1] - b[1]).abs() < 11
}
fn wire(g: &Canvas, [x, y]: P, [a, b]: P, col: u32) {
    let len = ((a - x).abs() + (b - y).abs()).clamp(2, 700);
    for i in 0..=len {
        let t = i as f64 / len as f64;
        let u = t * t * (3. - 2. * t);
        g.fill(
            rect(
                x + ((a - x) as f64 * t) as i32,
                y + ((b - y) as f64 * u) as i32,
                3,
                3,
            ),
            col,
        );
    }
}
impl Board {
    fn pos(&self, i: usize) -> P {
        std::array::from_fn(|k| (self.coords[i][k] as f64 * self.scale) as i32 + self.pan[k])
    }
    fn width(&self) -> i32 {
        (145. * self.scale) as i32
    }
    fn output(&self, i: usize) -> P {
        let [x, y] = self.pos(i);
        [x + self.width(), y + 47]
    }
    fn input(&self, i: usize, j: usize) -> P {
        let [x, y] = self.pos(i);
        [x, y + 40 + j as i32 * 21]
    }
    pub fn zoom(&mut self, up: bool) {
        self.scale = (self.scale + if up { 0.1 } else { -0.1 }).clamp(0.8, 1.6);
    }
    pub fn cancel(&mut self) {
        self.drag = None;
    }
    pub fn motion(&mut self, x: i32, y: i32) {
        match self.drag {
            Some(Drag::Node(i, [a, b])) => {
                self.coords[i] = [
                    ((x - a - self.pan[0]) as f64 / self.scale) as i32,
                    ((y - b - self.pan[1]) as f64 / self.scale) as i32,
                ]
            }
            Some(Drag::Pan([a, b])) => self.pan = [x - a, y - b],
            _ => (),
        }
    }
}
impl Studio {
    fn active_graph(&self) -> Option<Graph> {
        self.scene.objects.get(self.sel)?.surface.graph.clone()
    }
    pub fn board_down(&mut self, x: i32, y: i32) {
        let Some(graph) = self.active_graph() else {
            self.board.open = false;
            return;
        };
        let b = &mut self.board;
        b.drag = None;
        if y < 65 {
            match x {
                0..=99 => b.open = false,
                110..=190 => self.act(Action::Undo),
                200..=280 => self.act(Action::Redo),
                290..=385 => {
                    *b = Default::default();
                    b.open = true;
                }
                390..=480 => self.act(Action::GraphExport),
                _ => (),
            }
            return;
        }
        for i in (0..graph.nodes.len()).rev() {
            let [u, v] = b.pos(i);
            if near([x, y], b.output(i)) && !matches!(graph.nodes[i], Output(_)) {
                b.drag = Some(Drag::Wire(i));
                b.selected = Some(i);
                return;
            }
            if (u..u + b.width()).contains(&x) && (v..v + 103).contains(&y) {
                b.selected = Some(i);
                b.drag = Some(Drag::Node(i, [x - u, y - v]));
                return;
            }
        }
        b.selected = None;
        b.drag = Some(Drag::Pan([x - b.pan[0], y - b.pan[1]]));
    }
    pub fn board_up(&mut self, x: i32, y: i32) {
        if let Some(Drag::Wire(src)) = self.board.drag.take()
            && let Some(graph) = self.active_graph()
        {
            if src >= graph.nodes.len() {
                return;
            }
            for (i, n) in graph.nodes.iter().enumerate() {
                for j in 0..inputs(*n).len() {
                    if near([x, y], self.board.input(i, j)) {
                        self.act(Action::Wire(src as u8, i, j));
                        return;
                    }
                }
            }
            self.status = "Drag to a left input socket".into();
        }
    }
    pub fn draw_board(&mut self, g: &Canvas, w: i32, h: i32) {
        let Some(graph) = self.active_graph() else {
            self.board.open = false;
            self.repaint = true;
            return;
        };
        let b = &mut self.board;
        let mint = 0x65efcf;
        let gold = 0xffbd62;
        let pale = 0xdce9f7;
        let text = |x, y, c, t: &str| {
            g.ink(c);
            g.label(x, y, t)
        };
        for x in (b.pan[0].rem_euclid(28)..w).step_by(28) {
            for y in (b.pan[1].rem_euclid(28)..h).step_by(28) {
                g.fill(rect(x, y, 2, 2), 0x293345);
            }
        }
        for (i, n) in graph.nodes.iter().enumerate() {
            for (j, src) in inputs(*n).iter().enumerate() {
                wire(g, b.output(*src as usize), b.input(i, j), 0x479c99);
            }
        }
        for (i, &n) in graph.nodes.iter().enumerate() {
            let [x, y] = b.pos(i);
            let width = b.width();
            let name = match n {
                UV(_) => "UV",
                Transform(..) => "Transform",
                Waves(_) => "Waves",
                Noise(_) => "Noise",
                Checker(_) => "Checker",
                Bands(_) => "Bands",
                Color(_) => "Color",
                Mix(..) => "Mix",
                Output(_) => "Surface",
            };
            let accent = if b.selected == Some(i) { gold } else { mint };
            g.fill(
                rect(x - 1, y - 1, width + 2, 105),
                if b.selected == Some(i) {
                    gold
                } else {
                    0x3c4658
                },
            );
            g.fill(rect(x, y, width, 103), 0x192132);
            g.fill(rect(x, y, width, 28), 0x263346);
            text(x + 10, y + 5, accent, &format!("{i}   {name}"));
            if let Color(c) = n {
                g.fill(rect(x + 10, y + 40, width - 25, 24), c);
                text(x + 10, y + 72, pale, &format!("#{c:06X}"));
            }
            if let UV(k) = n {
                text(x + 10, y + 45, pale, &format!("Scale  {k}"));
            }
            for j in 0..inputs(n).len() {
                let [u, v] = b.input(i, j);
                g.fill(rect(u - 5, v - 5, 11, 11), gold);
                text(
                    u + 12,
                    v - 8,
                    pale,
                    match n {
                        Mix(..) => ["A", "B", "Mask"][j],
                        Output(_) => "Base color",
                        _ => "UV",
                    },
                );
            }
            if !matches!(n, Output(_)) {
                let [u, v] = b.output(i);
                g.fill(rect(u - 5, v - 5, 11, 11), mint);
            }
        }
        if let Some(Drag::Wire(i)) = b.drag {
            wire(g, b.output(i), [self.pointer.0, self.pointer.1], gold);
        }
        if b.cache.as_ref().is_none_or(|(old, _)| old != &graph)
            && let Ok(t) = graph.bake()
        {
            b.cache = Some((graph, t.rgb));
        }
        if let Some((_, rgb)) = &b.cache {
            g.fill(rect(w - 166, 82, 150, 188), 0x1b2535);
            text(w - 154, 94, mint, "LIVE PREVIEW");
            g.image(w - 155, 126, 128, 128, rgb);
        }
        g.fill(rect(0, 0, w, 64), 0x131b29);
        for (x, t) in [
            (12, "Back"),
            (110, "Undo"),
            (200, "Redo"),
            (290, "Reset"),
            (390, "WGSL"),
        ] {
            g.fill(rect(x, 16, 80, 32), 0x273446);
            text(x + 12, 23, pale, t);
        }
        text(
            498,
            23,
            mint,
            "MATERIAL   /   Drag mint output to gold input",
        );
        g.fill(rect(0, h - 45, w, 45), 0x131b29);
        text(16, h - 32, gold, &self.status);
        text(
            w - 350,
            h - 32,
            pale,
            "Wheel zoom    Drag canvas to pan    Esc close",
        );
    }
}
#[test]
fn canvas_rewire_undo_reject() {
    let mut a = Studio::new(Scene::default());
    a.act(Action::GraphEdit(1));
    a.act(Action::Board);
    let before = a.scene.clone();
    for i in [0, 2] {
        let [x, y] = a.board.output(i);
        a.board_down(x, y);
        let [x, y] = a.board.input(5, 0);
        a.board_up(x, y);
        if i == 0 {
            assert_eq!(a.scene, before);
        } else {
            assert_eq!(a.active_graph().unwrap().nodes[5], Output(2));
        }
    }
    a.act(Action::Undo);
    assert_eq!(a.scene, before);
    let old = a.board.pos(1);
    a.board_down(old[0] + 10, old[1] + 10);
    a.board.motion(330, 310);
    a.board_up(330, 310);
    assert_eq!(a.board.pos(1), [320, 300]);
    assert_eq!(a.scene, before);
}
