//! Static glTF 2.0 binary geometry. No external files or URI resolution.
use super::assets::{MAX, Mesh, Res, Tri, le, mesh, take};
use serde_json::Value;
fn num(v: &Value) -> Res<usize> {
    v.as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .ok_or("GLB integer expected")
}
fn offset(v: &Value) -> Res<usize> {
    if v.is_null() { Ok(0) } else { num(v) }
}
struct Access<'a> {
    bytes: &'a [u8],
    stride: usize,
    count: usize,
    kind: usize,
}
impl<'a> Access<'a> {
    fn open(json: &Value, bin: &'a [u8], id: &Value, ty: &str) -> Res<Self> {
        let a = &json["accessors"][num(id)?];
        if a["type"] != ty || !a["sparse"].is_null() {
            return Err("Unsupported GLB accessor");
        }
        let kind = num(&a["componentType"])?;
        let width = match kind {
            5121 => 1,
            5123 => 2,
            5125 | 5126 => 4,
            _ => return Err("GLB component type"),
        };
        let dim = match ty {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            _ => return Err("GLB dimensions"),
        };
        if (dim > 1 && kind != 5126) || (dim == 1 && kind == 5126) {
            return Err("GLB needs float vertices and integer indices");
        }
        let view = &json["bufferViews"][num(&a["bufferView"])?];
        if num(&view["buffer"])? != 0 {
            return Err("External GLB buffer");
        }
        let count = num(&a["count"])?;
        if count == 0 || count > 3 * MAX {
            return Err("GLB accessor count");
        }
        let stride = if view["byteStride"].is_null() {
            dim * width
        } else {
            num(&view["byteStride"])?
        };
        if stride < width * dim || stride > 252 {
            return Err("GLB stride");
        }
        let bytes = bin
            .get(offset(&view["byteOffset"])?..)
            .and_then(|b| b.get(..num(&view["byteLength"]).ok()?))
            .and_then(|b| b.get(offset(&a["byteOffset"]).ok()?..))
            .ok_or("Short GLB view")?;
        if (count - 1) * stride + width * dim > bytes.len() {
            return Err("Short GLB buffer");
        }
        Ok(Self {
            bytes,
            stride,
            count,
            kind,
        })
    }
    fn row(&self, i: usize) -> Res<&[u8]> {
        if i >= self.count {
            return Err("GLB index out of bounds");
        }
        Ok(&self.bytes[i * self.stride..])
    }
    fn index(&self, i: usize) -> Res<usize> {
        let mut b = self.row(i)?;
        Ok(match self.kind {
            5121 => b[0] as usize,
            5123 => u16::from_le_bytes(b[..2].try_into().unwrap()) as usize,
            _ => le(&mut b)? as usize,
        })
    }
}
pub fn parse(mut b: &[u8]) -> Res<Mesh> {
    let n = b.len();
    if take(&mut b, 4)? != b"glTF" || le(&mut b)? != 2 || le(&mut b)? as usize != n {
        return Err("Expected GLB 2.0");
    }
    let len = le(&mut b)? as usize;
    if take(&mut b, 4)? != b"JSON" {
        return Err("GLB JSON missing");
    }
    let json: Value = serde_json::from_slice(take(&mut b, len)?).map_err(|_| "Invalid GLB JSON")?;
    let len = le(&mut b)? as usize;
    if take(&mut b, 4)? != b"BIN\0" {
        return Err("GLB binary missing");
    }
    let bin = take(&mut b, len)?;
    let mut tris: Vec<Tri> = Vec::new();
    let mut mapped = false;
    let parts = json["meshes"][0]["primitives"]
        .as_array()
        .ok_or("GLB mesh missing")?;
    for p in parts {
        if !p["mode"].is_null() && p["mode"] != 4 {
            return Err("GLB triangles required");
        }
        let attrs = &p["attributes"];
        let pos = Access::open(&json, bin, &attrs["POSITION"], "VEC3")?;
        let uv = if attrs["TEXCOORD_0"].is_null() {
            None
        } else {
            mapped = true;
            Some(Access::open(&json, bin, &attrs["TEXCOORD_0"], "VEC2")?)
        };
        let ix = if p["indices"].is_null() {
            None
        } else {
            Some(Access::open(&json, bin, &p["indices"], "SCALAR")?)
        };
        let count = ix.as_ref().map_or(pos.count, |a| a.count);
        if count % 3 != 0 || tris.len() + count / 3 > MAX {
            return Err("GLB triangle count");
        }
        for base in (0..count).step_by(3) {
            let mut t = [[0.; 5]; 3];
            for (j, v) in t.iter_mut().enumerate() {
                let i = if let Some(ix) = &ix {
                    ix.index(base + j)?
                } else {
                    base + j
                };
                let mut r = pos.row(i)?;
                for x in &mut v[..3] {
                    *x = f32::from_bits(le(&mut r)?)
                }
                if let Some(uv) = &uv {
                    let mut r = uv.row(i)?;
                    v[3] = f32::from_bits(le(&mut r)?);
                    v[4] = 1. - f32::from_bits(le(&mut r)?)
                }
            }
            tris.push(t)
        }
    }
    let mut m = mesh(tris, mapped)?;
    if let Some(part) = parts.first()
        && let Some(material) = part["material"].as_u64()
    {
        let base =
            &json["materials"][material as usize]["pbrMetallicRoughness"]["baseColorTexture"];
        if !base["index"].is_null() {
            let texture = &json["textures"][num(&base["index"])?];
            if let Some(source) = texture["source"].as_u64() {
                let image = &json["images"][source as usize];
                if !image["bufferView"].is_null() {
                    let view = &json["bufferViews"][num(&image["bufferView"])?];
                    if num(&view["buffer"])? != 0 {
                        return Err("External GLB image");
                    }
                    let data = bin
                        .get(offset(&view["byteOffset"])?..)
                        .and_then(|b| b.get(..num(&view["byteLength"]).ok()?))
                        .ok_or("Invalid GLB texture")?;
                    m.embedded = match image["mimeType"].as_str() {
                        Some("image/png") => Some(crate::assets::png(data)?),
                        Some("image/jpeg") => Some(crate::jpeg::parse(data)?),
                        _ => None,
                    };
                }
            }
        }
    }
    Ok(m)
}
#[test]
fn indexed_glb_uv() {
    let mut json=br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":66}],"bufferViews":[{"buffer":0,"byteLength":60,"byteStride":20},{"buffer":0,"byteOffset":60,"byteLength":6}],"accessors":[{"bufferView":0,"type":"VEC3","componentType":5126,"count":3},{"bufferView":0,"byteOffset":12,"type":"VEC2","componentType":5126,"count":3},{"bufferView":1,"type":"SCALAR","componentType":5123,"count":3}],"meshes":[{"primitives":[{"attributes":{"POSITION":0,"TEXCOORD_0":1},"indices":2}]}]}"#.to_vec();
    while !json.len().is_multiple_of(4) {
        json.push(b' ')
    }
    let mut b = b"glTF".to_vec();
    b.extend(2u32.to_le_bytes());
    b.extend(((28 + json.len() + 68) as u32).to_le_bytes());
    b.extend((json.len() as u32).to_le_bytes());
    b.extend(b"JSON");
    b.extend(json);
    b.extend(68u32.to_le_bytes());
    b.extend(b"BIN\0");
    for f in [0f32, 0., 0., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1.] {
        b.extend(f.to_le_bytes())
    }
    b.extend([0, 0, 1, 0, 2, 0, 0, 0]);
    let m = parse(&b).unwrap();
    assert_eq!(m.tris.len(), 1);
    assert_eq!(&m.tris[0][1][3..], &[1., 1.]);
    let n = b.len();
    b[n - 4] = 80;
    assert!(parse(&b).is_err());
}
