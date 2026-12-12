//! A small typed material graph. Inputs reference earlier nodes only.
//! The CPU and D3D11 renderer share the same bounded texture bake.
use crate::assets::Texture;
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum Node {
    UV(u8),
    Noise(u8),
    Bands(u8),
    Checker(u8),
    Color(u32),
    Mix(u8, u8, u8),
    Output(u8),
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct Graph {
    pub version: u8,
    pub nodes: [Node; 6],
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
            nodes: [UV(f), p, Color(a), Color(b), Mix(2, 3, 1), Output(4)],
        }
    }
    pub fn validate(self) -> Result<(), String> {
        use Node::*;
        if self.version != 1 || self.preset >= 4 {
            return Err("Unsupported graph version or preset".into());
        }
        let mut types = Vec::new();
        for (i, node) in self.nodes.into_iter().enumerate() {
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
                UV(s) if (1..=64).contains(&s) => Port::Uv,
                Noise(k) | Bands(k) | Checker(k) => {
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
                Output(k) if i == 5 => {
                    check(k, Port::Color)?;
                    Port::Surface
                }
                _ => return Err(format!("Node {} invalid value", i + 1)),
            };
            types.push(ty);
        }
        if types[5] != Port::Surface {
            return Err("Node 6 must be output".into());
        }
        Ok(())
    }
    pub fn wgsl(self) -> Result<String, String> {
        self.validate()?;
        use Node::*;
        let mut src = String::from("fn material(uv: vec2<f32>) -> vec3<f32> {\n");
        for (i, n) in self.nodes.into_iter().enumerate() {
            let expr = match n {
                UV(s) => format!("uv * {s}.0"),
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
        src.push_str("  return n5;\n}\n");
        Ok(src)
    }
    pub fn bake(self) -> Result<Texture, String> {
        self.validate()?;
        use Node::*;
        let mut rgb = Vec::with_capacity(128 * 128);
        for y in 0..128 {
            for x in 0..128 {
                let mut v = [[0f32; 3]; 6];
                for (i, n) in self.nodes.into_iter().enumerate() {
                    v[i] = match n {
                        UV(s) => [
                            (x as f32 + 0.5) * s as f32 / 128.,
                            (127.5 - y as f32) * s as f32 / 128.,
                            0.,
                        ],
                        Noise(k) | Bands(k) | Checker(k) => {
                            let [u, w, _] = v[k as usize];
                            let f = match n {
                                Noise(_) => {
                                    (((u * 8.).floor() * 12.9898 + (w * 8.).floor() * 78.233).sin()
                                        * 43758.547)
                                        .rem_euclid(1.)
                                }
                                Bands(_) => {
                                    if (u + w).fract() < 0.5 {
                                        0.
                                    } else {
                                        1.
                                    }
                                }
                                _ => (u.floor() + w.floor()) % 2.,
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
                let [r, g, b] = v[5].map(|c| c.round() as u32);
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
