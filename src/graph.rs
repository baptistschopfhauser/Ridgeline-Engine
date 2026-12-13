//! A small typed material graph. Inputs reference earlier nodes only.
//! The CPU and D3D11 renderer share the same bounded texture bake.
use crate::assets::Texture;
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum Node {
    UV(u8),
    // Source, rotation in degrees, offsets in hundredths of a tile.
    Transform(u8, i16, i16, i16),
    Waves(u8),
    Noise(u8),
    Bands(u8),
    Checker(u8),
    Color(u32),
    Mix(u8, u8, u8),
    Output(u8),
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct Graph {
    pub version: u8,
    pub nodes: Vec<Node>,
    pub preset: u8,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Port {
    Uv,
    Scalar,
    Color,
    Surface,
}
pub const NAMES: [&str; 4] = ["Wet asphalt", "Painted metal", "Frosted glass", "Foliage"];
impl Graph {
    pub fn wiring(&self) -> String {
        use Node::*;
        self.nodes
            .iter()
            .map(|n| match n {
                UV(s) => format!("u{s}"),
                Transform(k, a, x, y) => format!("t{k},{a},{x},{y}"),
                Waves(k) => format!("w{k}"),
                Noise(k) => format!("n{k}"),
                Bands(k) => format!("b{k}"),
                Checker(k) => format!("c{k}"),
                Color(c) => format!("#{c:06x}"),
                Mix(a, b, k) => format!("m{a},{b},{k}"),
                Output(k) => format!("o{k}"),
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
    pub fn parse_wiring(line: &str) -> Result<Self, String> {
        use Node::*;
        let mut nodes = Vec::new();
        for word in line.split_ascii_whitespace() {
            let err = || format!("Node {} invalid token {word}", nodes.len() + 1);
            if nodes.len() >= 32 || !word.is_ascii() {
                return Err(err());
            }
            let (op, body) = word.split_at(1);
            let num = |s: &str| s.parse::<u8>().map_err(|_| err());
            let node = match op {
                "u" => UV(num(body)?),
                "w" => Waves(num(body)?),
                "t" => {
                    let args: Vec<_> = body.split(',').collect();
                    let [k, a, x, y] = args[..] else {
                        return Err(err());
                    };
                    let signed = |s: &str| s.parse::<i16>().map_err(|_| err());
                    Transform(num(k)?, signed(a)?, signed(x)?, signed(y)?)
                }
                "n" => Noise(num(body)?),
                "b" => Bands(num(body)?),
                "c" => Checker(num(body)?),
                "o" => Output(num(body)?),
                "#" if body.len() == 6 => Color(u32::from_str_radix(body, 16).map_err(|_| err())?),
                "m" => {
                    let v = body.split(',').map(num).collect::<Result<Vec<_>, _>>()?;
                    let [a, b, k] = v[..] else { return Err(err()) };
                    Mix(a, b, k)
                }
                _ => return Err(err()),
            };
            nodes.push(node);
        }
        let g = Self {
            nodes,
            version: 2,
            preset: 0,
        };
        g.validate()?;
        Ok(g)
    }
    pub fn preset(i: u8) -> Self {
        use Node::*;
        let (a, b, f, p) = match i % 4 {
            0 => (0x151d29, 0x596374, 12, Noise(0)),
            1 => (0x962418, 0xff842f, 4, Bands(0)),
            2 => (0x297490, 0xbce8ea, 6, Checker(0)),
            _ => (0x114436, 0x9aca58, 8, Noise(0)),
        };
        Self {
            version: 1,
            preset: i % 4,
            nodes: vec![UV(f), p, Color(a), Color(b), Mix(2, 3, 1), Output(4)],
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        use Node::*;
        if !(1..=2).contains(&self.version)
            || (self.version == 1 && self.nodes.len() != 6)
            || !(2..=32).contains(&self.nodes.len())
            || self.preset >= 4
        {
            return Err("Unsupported graph version or preset".into());
        }
        let mut types = Vec::new();
        for (i, node) in self.nodes.iter().copied().enumerate() {
            let check = |port: u8, t| {
                if types.get(port as usize) == Some(&t) {
                    Ok(())
                } else {
                    Err(format!(
                        "Node {} has a missing, cyclic or incompatible input",
                        i + 1
                    ))
                }
            };
            let ty = match node {
                Transform(k, _, _, _) if self.version == 2 => {
                    check(k, Port::Uv)?;
                    Port::Uv
                }
                UV(s) if (1..=64).contains(&s) => Port::Uv,
                Waves(k) | Noise(k) | Bands(k) | Checker(k) => {
                    check(k, Port::Uv)?;
                    Port::Scalar
                }
                Color(c) if c <= 0xffffff => Port::Color,
                Mix(a, b, k) => {
                    check(a, Port::Color)?;
                    check(b, Port::Color)?;
                    check(k, Port::Scalar)?;
                    Port::Color
                }
                Output(k) if i + 1 == self.nodes.len() => {
                    check(k, Port::Color)?;
                    Port::Surface
                }
                _ => return Err(format!("Node {} invalid value", i + 1)),
            };
            types.push(ty);
        }
        if types.last() != Some(&Port::Surface) {
            return Err("Last node must be output".into());
        }
        Ok(())
    }
    pub fn wgsl(&self) -> Result<String, String> {
        self.validate()?;
        use Node::*;
        let mut src = String::from("fn material(uv: vec2<f32>) -> vec3<f32> {\n");
        for (i, n) in self.nodes.iter().copied().enumerate() {
            let expr = match n {
                UV(s) => format!("uv * {s}.0"),
                Transform(k, a, x, y) => {
                    let (s, c) = (a as f32).to_radians().sin_cos();
                    format!(
                        "mat2x2<f32>({c:?}, {s:?}, {:?}, {c:?}) * n{k} + vec2<f32>({x}.0, {y}.0) / 100.0",
                        -s
                    )
                }
                Waves(k) => {
                    format!("0.5 + 0.5 * sin(n{k}.x * 6.2831855 + sin(n{k}.y * 6.2831855))")
                }
                Noise(k) => format!(
                    "fract(sin(dot(floor(n{k} * 8.0), vec2<f32>(12.9898,78.233))) * 43758.547)"
                ),
                Bands(k) => format!("step(0.5,fract(n{k}.x + n{k}.y))"),
                Checker(k) => format!("fract((floor(n{k}.x)+floor(n{k}.y))*0.5)*2.0"),
                Color(c) => format!(
                    "vec3<f32>({}.0,{}.0,{}.0)/255.0",
                    c >> 16,
                    (c >> 8) & 255,
                    c & 255
                ),
                Mix(a, b, k) => format!("mix(n{a},n{b},n{k})"),
                Output(k) => format!("n{k}"),
            };
            src.push_str(&format!("  let n{i} = {expr};\n"));
        }
        src.push_str(&format!("  return n{};\n}}\n", self.nodes.len() - 1));
        Ok(src)
    }
    pub fn bake(&self) -> Result<Texture, String> {
        self.validate()?;
        use Node::*;
        let rotations: Vec<_> = self
            .nodes
            .iter()
            .map(|n| match n {
                Transform(_, a, _, _) => (*a as f32).to_radians().sin_cos(),
                _ => (0., 1.),
            })
            .collect();
        let mut rgb = Vec::with_capacity(128 * 128);
        for y in 0..128 {
            for x in 0..128 {
                let mut v = [[0f32; 3]; 32];
                for (i, n) in self.nodes.iter().copied().enumerate() {
                    v[i] = match n {
                        UV(s) => [
                            (x as f32 + 0.5) * s as f32 / 128.,
                            (127.5 - y as f32) * s as f32 / 128.,
                            0.,
                        ],
                        Transform(k, _, x, y) => {
                            let [u, w, _] = v[k as usize];
                            let (s, c) = rotations[i];
                            [
                                u * c - w * s + x as f32 / 100.,
                                u * s + w * c + y as f32 / 100.,
                                0.,
                            ]
                        }
                        Waves(k) | Noise(k) | Bands(k) | Checker(k) => {
                            let [u, w, _] = v[k as usize];
                            let f = match n {
                                Waves(_) => {
                                    let tau = std::f32::consts::TAU;
                                    0.5 + 0.5 * (u * tau + (w * tau).sin()).sin()
                                }
                                Noise(_) => {
                                    (((u * 8.).floor() * 12.9898 + (w * 8.).floor() * 78.233).sin()
                                        * 43758.547)
                                        .rem_euclid(1.)
                                }
                                Bands(_) => {
                                    if (u + w).rem_euclid(1.) < 0.5 {
                                        0.
                                    } else {
                                        1.
                                    }
                                }
                                _ => (u.floor() + w.floor()).rem_euclid(2.),
                            };
                            [f; 3]
                        }
                        Color(c) => [16, 8, 0].map(|s| ((c >> s) & 255) as f32),
                        Mix(a, b, k) => std::array::from_fn(|j| {
                            v[a as usize][j] * (1. - v[k as usize][0])
                                + v[b as usize][j] * v[k as usize][0]
                        }),
                        Output(k) => v[k as usize],
                    };
                }
                let [r, g, b] = v[self.nodes.len() - 1].map(|c| c.round() as u32);
                rgb.push(0xff000000 | (r << 16) | (g << 8) | b);
            }
        }
        Ok(Texture {
            rgb,
            w: 128,
            h: 128,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validate_ports_and_presets() {
        for i in 0..4 {
            let mut graph = Graph::preset(i);
            let first = graph.bake().unwrap();
            assert!(first.rgb.iter().any(|&v| v != first.rgb[0]));
            assert!(graph.wgsl().unwrap().contains("return n5"));
            graph.nodes[4] = Node::Mix(0, 2, 1);
            assert!(graph.validate().is_err());
            graph.nodes[4] = Node::Mix(5, 2, 1);
            assert!(graph.bake().is_err());
        }
    }
}

#[test]
fn layered_graph_roundtrip() {
    let line = "u4 c0 #ff0000 #00ff00 m2,3,1 b0 #0000ff m4,6,5 o7";
    let g = Graph::parse_wiring(line).unwrap();
    assert_eq!(g.wiring(), line);
    assert_eq!(
        g,
        serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap()
    );
    assert!(g.wgsl().unwrap().contains("return n8"));
    assert!(g.bake().unwrap().rgb.contains(&0xff0000ff));
    for bad in [
        "",
        "u2 o0",
        "u4 c0 #ffeeaa m2,2,3 o3",
        "u3 n0",
        "u4 #112233 o7",
    ] {
        assert!(Graph::parse_wiring(bad).is_err());
    }
}

#[test]
fn transformed_tiles() {
    let line = "u1 t0,90,-100,0 c1 #ffffff #000000 m3,4,2 o5";
    let g = Graph::parse_wiring(line).unwrap();
    assert_eq!(g.wiring(), line);
    assert!(g.wgsl().unwrap().contains("mat2x2"));
    assert!(g.bake().unwrap().rgb.iter().all(|v| *v == 0xffffffff));
    let waves = Graph::parse_wiring(&line.replace("c1", "w1")).unwrap();
    let tex = waves.bake().unwrap();
    assert_ne!(tex.rgb[0], tex.rgb[64]);
    assert!(waves.wgsl().unwrap().contains("sin("));
    assert!(Graph::parse_wiring(&line.replace("t0", "t1")).is_err());
}
