#[path = "derived.rs"]
mod derived;
pub use derived::restore as restore_sources;
use flate2::read::ZlibDecoder;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};
pub const ROOT: &str = "project-data/assets";
pub type Tri = [[f32; 5]; 3];
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Mesh {
    pub embedded: Option<Texture>,
    pub tris: Vec<Tri>,
    pub size: [f64; 3],
}
#[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Texture {
    pub w: usize,
    pub h: usize,
    pub rgb: Vec<u32>,
}
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Data {
    Model(Mesh),
    Image(Texture),
}
use std::sync::Arc;
#[derive(Clone)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub data: Arc<Data>,
    pub path: PathBuf,
    pub preview: Arc<Vec<u32>>,
}
#[derive(Default, Clone)]
pub struct Library {
    pub disk_hits: usize,
    pub reused: usize,
    pub duplicates: usize,
    pub signature: u64,
    pub bytes: usize,
    pub items: Vec<Item>,
    pub ids: HashMap<String, usize>,
    pub errors: Vec<String>,
}
pub type Res<T> = Result<T, &'static str>;
pub(super) const MAX: usize = 200_000;
pub fn ext(p: &Path) -> String {
    p.extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}
fn supported(p: &Path) -> bool {
    matches!(
        ext(p).as_str(),
        "glb" | "obj" | "fbx" | "png" | "jpg" | "jpeg" | "tga" | "bmp" | "stl"
    )
}
fn read(p: &Path) -> io::Result<Vec<u8>> {
    let mut data = vec![];
    fs::File::open(p)?
        .take(32 * 1024 * 1024 + 1)
        .read_to_end(&mut data)?;
    if data.len() > 32 * 1024 * 1024 {
        return Err(io::Error::other("32 MiB limit"));
    }
    Ok(data)
}
fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))[..32].to_string()
}
impl Library {
    pub fn get(&self, id: &str) -> Option<&Data> {
        Some(&self.items[*self.ids.get(id)?].data)
    }
    pub fn scan(root: &Path) -> Self {
        Self::scan_until(root, || false)
    }
    pub fn scan_until(root: &Path, cancel: impl Fn() -> bool) -> Self {
        Self::rescan(root, cancel, Vec::new())
    }
    pub fn rescan(root: &Path, cancel: impl Fn() -> bool, previous: Vec<Item>) -> Self {
        Self::cached(root, cancel, previous, None)
    }
    pub fn cached(
        root: &Path,
        cancel: impl Fn() -> bool,
        previous: Vec<Item>,
        disk: Option<&Path>,
    ) -> Self {
        let last = disk.map(derived::manifest).unwrap_or_default();
        let mut cache: HashMap<_, _> = previous.into_iter().map(|x| (x.id.clone(), x)).collect();
        let mut lib = Self::default();
        let (files, signature) = inventory(root);
        lib.signature = signature;
        if files.len() >= 1024 {
            lib.errors.push("File scan limit: 1024".into())
        }
        let mut used = 0;
        for path in files {
            if cancel() {
                break;
            }
            let name = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .to_string();
            let bytes = match read(&path) {
                Ok(b) => b,
                Err(e) => {
                    lib.errors.push(format!("{name}: {e}"));
                    continue;
                }
            };
            let mut id = hash(&bytes);
            if lib.ids.contains_key(&id) {
                lib.duplicates += 1;
                continue;
            }
            let original = id.clone();
            let (data, preview) = if let Some(item) =
                cache.remove(&id).filter(|x| ext(&x.path) == ext(&path))
            {
                lib.reused += 1;
                (item.data, item.preview)
            } else {
                let format = ext(&path);
                let data = if let Some(value) =
                    disk.and_then(|dir| derived::load(dir, &id, &format))
                {
                    lib.disk_hits += 1;
                    value
                } else {
                    match parse(&format, &bytes) {
                        Ok(value) => {
                            if let Some(dir) = disk {
                                let _ = derived::store(dir, &id, &format, &value);
                            }
                            value
                        }
                        Err(e) => {
                            lib.errors.push(format!("{name}: {e}"));
                            let Some(old) = last.get(&name) else {
                                continue;
                            };
                            let Some(value) = disk.and_then(|dir| derived::load(dir, old, &format))
                            else {
                                continue;
                            };
                            if lib.ids.contains_key(old) {
                                continue;
                            }
                            id.clone_from(old);
                            lib.disk_hits += 1;
                            value
                        }
                    }
                };
                let preview = crate::render::preview(&data);
                (Arc::new(data), Arc::new(preview))
            };
            used += match &*data {
                Data::Model(m) => {
                    m.tris.len() * 60 + m.embedded.as_ref().map_or(0, |t| t.rgb.len() * 4)
                }
                Data::Image(t) => t.rgb.len() * 4,
            };
            if used > 256 * 1024 * 1024 {
                lib.errors.push("256 MiB cache limit".into());
                break;
            }
            if original == id
                && let Some(dir) = disk
                && let Err(e) = derived::backup(dir, &id, &ext(&path), &bytes)
            {
                lib.errors.push(format!("Source backup {name}: {e}"));
            }
            lib.bytes = used;

            lib.ids.insert(id.clone(), lib.items.len());
            lib.items.push(Item {
                id,
                name,
                data,
                path,
                preview,
            });
        }
        if let Some(dir) = disk
            && lib.errors.is_empty()
            && !cancel()
        {
            let _ = derived::publish(dir, &lib.items);
        }
        lib
    }
}
pub fn import(path: &Path) -> io::Result<()> {
    if !supported(path) {
        return Err(io::Error::other(
            "Use OBJ, GLB, FBX, STL, PNG, JPG, TGA or BMP",
        ));
    }
    let bytes = read(path)?;
    parse(&ext(path), &bytes).map_err(io::Error::other)?;
    fs::create_dir_all(ROOT)?;
    let mut dst = Path::new(ROOT).join(path.file_name().ok_or(io::ErrorKind::InvalidInput)?);
    if dst.exists() {
        if read(&dst)? == bytes {
            return Ok(());
        }
        dst.set_file_name(format!(
            "{}-{}.{}",
            path.file_stem().unwrap().to_string_lossy(),
            &hash(&bytes)[..8],
            ext(path)
        ));
    }
    use std::io::Write;
    fs::File::create_new(dst)?.write_all(&bytes)
}
pub fn parse(ext: &str, b: &[u8]) -> Res<Data> {
    match ext {
        "obj" => obj(std::str::from_utf8(b).map_err(|_| "OBJ encoding")?).map(Data::Model),
        "glb" => crate::glb::parse(b).map(Data::Model),
        "fbx" => fbx(b).map(Data::Model),
        "stl" => stl(b).map(Data::Model),
        "jpg" | "jpeg" => crate::jpeg::parse(b).map(Data::Image),
        "png" => png(b).map(Data::Image),
        "tga" => tga(b).map(Data::Image),
        "bmp" => bmp(b).map(Data::Image),
        _ => Err("Unknown format"),
    }
}
pub(super) fn mesh(mut tris: Vec<Tri>, uv: bool) -> Res<Mesh> {
    if tris.is_empty() || tris.len() > MAX {
        return Err("Expected 1..200000 triangles");
    }
    let mut lo = [f32::MAX; 3];
    let mut hi = [f32::MIN; 3];
    for p in tris.iter().flatten() {
        if p.iter().any(|v| !v.is_finite() || v.abs() > 1e12) {
            return Err("Invalid vertex");
        }
        for i in 0..3 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    let range: [f32; 3] = std::array::from_fn(|i| hi[i] - lo[i]);
    let max = range.into_iter().fold(0., f32::max);
    if max < 1e-8 {
        return Err("Empty geometry");
    }
    for p in tris.iter_mut().flatten() {
        for i in 0..3 {
            p[i] = (p[i] - lo[i] - range[i] * 0.5) / range[i].max(max * 0.001)
        }
        if !uv {
            p[3] = p[0] + 0.5;
            p[4] = if range[1] > 0. { p[1] } else { p[2] } + 0.5;
        }
    }
    Ok(Mesh {
        embedded: None,
        tris,
        size: range.map(|x| (x / max * 5.).max(0.01) as f64),
    })
}
fn number(s: Option<&str>) -> Res<f32> {
    s.and_then(|x| x.parse().ok()).ok_or("Invalid number")
}
fn index(s: &str, n: usize) -> Res<usize> {
    let i = s.parse::<i64>().map_err(|_| "Invalid index")?;
    let j = if i < 0 { n as i64 + i } else { i - 1 };
    if j < 0 || j >= n as i64 {
        Err("Index out of range")
    } else {
        Ok(j as usize)
    }
}
fn fan(face: &[[f32; 5]], out: &mut Vec<Tri>) -> Res<()> {
    if face.len() < 3 || out.len() + face.len() - 2 > MAX {
        return Err("Invalid face or triangle limit");
    }
    for e in face[1..].windows(2) {
        out.push([face[0], e[0], e[1]])
    }
    Ok(())
}
pub fn obj(s: &str) -> Res<Mesh> {
    let (mut v, mut uv, mut tris, mut face) = (Vec::new(), Vec::new(), vec![], vec![]);
    let mut mapped = false;
    for l in s.lines() {
        let mut t = l.split('#').next().unwrap().split_whitespace();
        match t.next() {
            Some("v") => v.push([number(t.next())?, number(t.next())?, number(t.next())?]),
            Some("vt") => uv.push([number(t.next())?, number(t.next())?]),
            Some("f") => {
                face.clear();
                for f in t {
                    let mut it = f.split('/');
                    let [x, y, z] = v[index(it.next().unwrap(), v.len())?];
                    let [u, w] = match it.next() {
                        Some(a) if !a.is_empty() => {
                            mapped = true;
                            uv[index(a, uv.len())?]
                        }
                        _ => [0., 0.],
                    };
                    face.push([x, y, z, u, w]);
                    if face.len() > MAX + 2 {
                        return Err("Face too large");
                    }
                }
                fan(&face, &mut tris)?
            }
            _ => (),
        }
        if v.len() + uv.len() > MAX * 6 {
            return Err("Vertex limit");
        }
    }
    mesh(tris, mapped)
}
pub(super) fn take<'a>(b: &mut &'a [u8], n: usize) -> Res<&'a [u8]> {
    let (a, r) = b.split_at_checked(n).ok_or("Truncated file")?;
    *b = r;
    Ok(a)
}
pub(super) fn le(b: &mut &[u8]) -> Res<u32> {
    Ok(u32::from_le_bytes(take(b, 4)?.try_into().unwrap()))
}
fn stl(b: &[u8]) -> Res<Mesh> {
    let mut tris = vec![];
    if b.len() >= 84
        && u32::from_le_bytes(b[80..84].try_into().unwrap()) as u64 * 50 + 84 == b.len() as u64
    {
        if b.len() > 84 + MAX * 50 {
            return Err("STL triangle limit");
        }
        for rec in b[84..].as_chunks::<50>().0 {
            let mut r = &rec[12..];
            let mut tri = [[0.; 5]; 3];
            for p in &mut tri {
                for x in &mut p[..3] {
                    *x = f32::from_bits(le(&mut r)?);
                }
            }
            tris.push(tri)
        }
    } else {
        let mut tri = [[0.; 5]; 3];
        let mut i = 0;
        for line in std::str::from_utf8(b).map_err(|_| "Invalid STL")?.lines() {
            let mut t = line.split_whitespace();
            if t.next() == Some("vertex") {
                tri[i] = [
                    number(t.next())?,
                    number(t.next())?,
                    number(t.next())?,
                    0.,
                    0.,
                ];
                i += 1;
                if i == 3 {
                    tris.push(tri);
                    i = 0;
                    if tris.len() > MAX {
                        return Err("STL triangle limit");
                    }
                }
            }
        }
        if i != 0 {
            return Err("Incomplete STL");
        }
    }
    mesh(tris, false)
}
fn inflate(b: &[u8], size: usize) -> Res<Vec<u8>> {
    let mut out = Vec::new();
    ZlibDecoder::new(b)
        .take(size as u64 + 1)
        .read_to_end(&mut out)
        .map_err(|_| "Invalid zlib data")?;
    if out.len() != size {
        return Err("Wrong decompressed size");
    }
    Ok(out)
}
// Static FBX geometry arrays. Skip nodes by absolute offset, never interpret scripts or external links.
fn fbx(b: &[u8]) -> Res<Mesh> {
    let (mut points, mut indices) = (Vec::<f32>::new(), Vec::<i32>::new());
    let (mut uv, mut mapping) = (Vec::<f32>::new(), Vec::<i32>::new());
    if b.starts_with(b"Kaydara FBX Binary  ") {
        let mut r = b.get(23..).ok_or("Short FBX")?;
        let wide = le(&mut r)? >= 7500;
        let int = |p: &mut &[u8]| -> Res<usize> {
            if wide {
                usize::try_from(u64::from_le_bytes(take(p, 8)?.try_into().unwrap()))
                    .map_err(|_| "Overflow")
            } else {
                Ok(le(p)? as usize)
            }
        };
        let mut ends = vec![b.len()];
        while let Some(&limit) = ends.last() {
            if b.len() - r.len() >= limit {
                ends.pop();
                continue;
            }
            let end = int(&mut r)?;
            if end == 0 {
                r = &b[limit..];
                ends.pop();
                continue;
            }
            int(&mut r)?;
            let len = int(&mut r)?;
            let n = take(&mut r, 1)?[0];
            let name = take(&mut r, n as usize)?;
            let mut prop = take(&mut r, len)?;
            if end > limit || end < b.len() - r.len() || ends.len() > 64 {
                return Err("Bad FBX node");
            }
            if (name == b"Geometry" || name == b"Vertices")
                && !indices.is_empty()
                && !points.is_empty()
            {
                break;
            }
            if matches!(
                name,
                b"Vertices" | b"PolygonVertexIndex" | b"UV" | b"UVIndex"
            ) {
                if (name == b"UV" && !uv.is_empty()) || (name == b"UVIndex" && !mapping.is_empty())
                {
                    r = &b[end..];
                    continue;
                }
                let floats = if name == b"UV" { &mut uv } else { &mut points };
                let ints = if name == b"UVIndex" {
                    &mut mapping
                } else {
                    &mut indices
                };
                let kind = take(&mut prop, 1)?[0];
                let count = le(&mut prop)? as usize;
                if count > MAX * 9 {
                    return Err("FBX array too large");
                }
                let encoding = le(&mut prop)?;
                let bytes = le(&mut prop)? as usize;
                let width = if kind == b'd' { 8 } else { 4 };
                let data = match encoding {
                    0 => take(&mut prop, width * count)?.to_vec(),
                    1 => inflate(take(&mut prop, bytes)?, width * count)?,
                    _ => return Err("FBX encoding"),
                };
                if floats.len() + ints.len() + count > MAX * 12 {
                    return Err("FBX array budget");
                }
                for chunk in data.chunks_exact(width) {
                    match kind {
                        b'd' => floats.push(f64::from_le_bytes(chunk.try_into().unwrap()) as f32),
                        b'f' => floats.push(f32::from_le_bytes(chunk.try_into().unwrap())),
                        b'i' => ints.push(i32::from_le_bytes(chunk.try_into().unwrap())),
                        _ => return Err("FBX array type"),
                    }
                }
            }
            if matches!(
                name,
                b"Objects" | b"Geometry" | b"Model" | b"LayerElementUV"
            ) {
                ends.push(end)
            } else {
                r = &b[end..]
            }
        }
    } else {
        let s = std::str::from_utf8(b).map_err(|_| "Invalid FBX")?;
        let array = |key: &str| -> Res<&str> {
            let v = s.split_once(key).ok_or("Missing FBX array")?.1;
            Ok(v.split_once("a:")
                .ok_or("FBX 7.x required")?
                .1
                .split_once('}')
                .ok_or("Unclosed array")?
                .0)
        };
        if let Ok(values) = array("UV:") {
            for v in values.split(',') {
                uv.push(number(Some(v.trim()))?);
                if uv.len() > MAX * 6 {
                    return Err("FBX UV limit");
                }
            }
            if let Ok(values) = array("UVIndex:") {
                for v in values.split(',') {
                    mapping.push(v.trim().parse().map_err(|_| "FBX UV index")?);
                    if mapping.len() > MAX * 3 {
                        return Err("FBX UV limit");
                    }
                }
            }
        }
        for v in array("Vertices:")?.split(',') {
            points.push(number(Some(v.trim()))?);
            if points.len() > MAX * 9 {
                return Err("FBX vertex limit");
            }
        }
        for v in array("PolygonVertexIndex:")?.split(',') {
            indices.push(v.trim().parse().map_err(|_| "FBX index")?);
            if indices.len() > MAX * 3 {
                return Err("FBX index limit");
            }
        }
    }
    let mut face = vec![];
    let mut tris = vec![];
    let polygon_uv = uv.len() / 2 == indices.len();
    for (corner, i) in indices.into_iter().enumerate() {
        let j = if i < 0 { !i } else { i } as usize;
        if j >= points.len() / 3 {
            return Err("Invalid FBX index");
        }
        let [u, v] = if uv.is_empty() {
            [0., 0.]
        } else {
            let index = if !mapping.is_empty() {
                *mapping.get(corner).ok_or("Missing FBX UV index")? as usize
            } else if polygon_uv {
                corner
            } else {
                j
            };
            if index >= uv.len() / 2 {
                return Err("Invalid FBX UV index");
            }
            [uv[index * 2], uv[index * 2 + 1]]
        };
        face.push([points[j * 3], points[j * 3 + 1], points[j * 3 + 2], u, v]);
        if i < 0 {
            fan(&face, &mut tris)?;
            face.clear()
        }
    }
    if !face.is_empty() {
        return Err("Unclosed polygon");
    }
    mesh(tris, !uv.is_empty())
}
pub(super) fn dimensions(w: usize, h: usize) -> Res<()> {
    if w == 0 || h == 0 || w > 4096 || h > 4096 {
        Err("Texture limit 4096 x 4096")
    } else {
        Ok(())
    }
}
fn bmp(b: &[u8]) -> Res<Texture> {
    if b.len() < 54 || &b[..2] != b"BM" {
        return Err("Invalid BMP");
    }
    let mut r = &b[10..];
    let off = le(&mut r)? as usize;
    if le(&mut r)? < 40 {
        return Err("BMP header");
    }
    let w = le(&mut r)? as usize;
    let height = le(&mut r)? as i32;
    let h = height.unsigned_abs() as usize;
    dimensions(w, h)?;
    let bits = le(&mut r)? >> 16;
    if !matches!(bits, 24 | 32) || le(&mut r)? != 0 {
        return Err("Use uncompressed RGB BMP");
    }
    let step = bits as usize / 8;
    let row = (w * step).next_multiple_of(4);
    let pixels = b
        .get(off..)
        .and_then(|v| v.get(..row * h))
        .ok_or("Short BMP")?;
    let mut rgb = vec![];
    for y in 0..h {
        let i = if height > 0 { h - 1 - y } else { y } * row;
        for p in pixels[i..i + w * step].chunks_exact(step) {
            rgb.push(u32::from_le_bytes([p[0], p[1], p[2], 255]))
        }
    }
    Ok(Texture { w, h, rgb })
}
pub(super) fn png(mut b: &[u8]) -> Res<Texture> {
    if take(&mut b, 8)? != b"\x89PNG\r\n\x1a\n" {
        return Err("Invalid PNG");
    }
    let be = |s: &[u8]| u32::from_be_bytes(s.try_into().unwrap());
    let (mut w, mut h, mut mode) = (0, 0, 0);
    let mut data = vec![];
    let mut palette = vec![];
    let mut alpha = vec![];
    loop {
        let n = be(take(&mut b, 4)?) as usize;
        let name = take(&mut b, 4)?;
        let bytes = take(&mut b, n)?;
        let mut crc = crc32fast::Hasher::new();
        crc.update(name);
        crc.update(bytes);
        if crc.finalize() != be(take(&mut b, 4)?) {
            return Err("Bad PNG CRC");
        }
        match name {
            b"IHDR" if n == 13 => {
                w = be(&bytes[..4]) as usize;
                h = be(&bytes[4..8]) as usize;
                dimensions(w, h)?;
                if bytes[8] != 8 || bytes[10..] != [0; 3] {
                    return Err("Use 8-bit non-interlaced PNG");
                }
                mode = bytes[9]
            }
            b"IDAT" => data.extend_from_slice(bytes),
            b"PLTE" => palette = bytes.to_vec(),
            b"tRNS" => alpha = bytes.to_vec(),
            b"IEND" => break,
            _ => (),
        }
    }
    dimensions(w, h)?;
    let step = match mode {
        0 | 3 => 1,
        2 => 3,
        4 => 2,
        6 => 4,
        _ => return Err("PNG color mode"),
    };
    let stride = w * step;
    let raw = inflate(&data, (stride + 1) * h)?;
    let mut last = vec![0u8; stride];
    let mut row = last.clone();
    let mut rgb = Vec::with_capacity(w * h);
    for scan in raw.chunks_exact(stride + 1) {
        for x in 0..stride {
            let a = if x >= step { row[x - step] } else { 0 };
            let b = last[x];
            let c = if x >= step { last[x - step] } else { 0 };
            let pred = match scan[0] {
                0 => 0,
                1 => a,
                2 => b,
                3 => ((a as u16 + b as u16) / 2) as u8,
                4 => {
                    let p = a as i32 + b as i32 - c as i32;
                    [a, b, c]
                        .into_iter()
                        .min_by_key(|v| (p - *v as i32).abs())
                        .unwrap()
                }
                _ => return Err("PNG filter"),
            };
            row[x] = scan[x + 1].wrapping_add(pred)
        }
        for p in row.chunks_exact(step) {
            let px = match mode {
                0 => [p[0], p[0], p[0], 255],
                4 => [p[0], p[0], p[0], p[1]],
                3 => {
                    let i = p[0] as usize;
                    let t = palette.get(i * 3..i * 3 + 3).ok_or("PNG palette")?;
                    [t[2], t[1], t[0], *alpha.get(i).unwrap_or(&255)]
                }
                _ => [p[2], p[1], p[0], *p.get(3).unwrap_or(&255)],
            };
            rgb.push(u32::from_le_bytes(px))
        }
        std::mem::swap(&mut last, &mut row)
    }
    Ok(Texture { w, h, rgb })
}
pub fn copy_verified(src: &Path, dst: &Path, id: &str) -> io::Result<()> {
    let b = read(src)?;
    if hash(&b) != id {
        return Err(io::Error::other("Asset changed. Refresh and reassign."));
    }
    fs::write(dst, b)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn obj_relative_indices_and_uv() {
        let m =
            obj("v 0 0 0\nv 2 0 0\nv 2 1 0\nv 0 1 0\nvt 0.3 0.7\nf -4/1 -3/1 -2/1 -1/1").unwrap();
        assert_eq!(m.tris.len(), 2);
        assert_eq!(&m.tris[1][2][3..], &[0.3, 0.7]);
        assert_eq!(m.size[1], 2.5);
        assert!(obj("v 1 2 3\nf 1 2 3").is_err());
    }
    #[test]
    fn bmp_rows_and_png_crc() {
        let mut b = vec![0; 54];
        b[..2].copy_from_slice(b"BM");
        b[10] = 54;
        b[14] = 40;
        b[18] = 1;
        b[22] = 2;
        b[26] = 1;
        b[28] = 24;
        b.extend_from_slice(&[0, 255, 0, 0, 0, 0, 255, 0]);
        assert_eq!(bmp(&b).unwrap().rgb, [0xffff0000, 0xff00ff00]);
        let mut t = crate::starter::png(|_, _| [16, 32, 64]).unwrap();
        assert_eq!(png(&t).unwrap().rgb[100], 0xff102040);
        t[21] ^= 3;
        assert!(png(&t).is_err())
    }
    #[test]
    fn both_stl_formats() {
        let a = stl(b"solid a\nvertex 0 0 0\nvertex 0 1 0\nvertex 1 0 0\nendsolid").unwrap();
        let mut b = vec![0; 134];
        b[80] = 1;
        b[112..116].copy_from_slice(&1f32.to_le_bytes());
        b[120..124].copy_from_slice(&1f32.to_le_bytes());
        assert_eq!(a.tris, stl(&b).unwrap().tris);
    }
    #[test]
    fn fbx_arrays() {
        let a =
            fbx(b"Vertices: *9 { a: 0,0,0, 1,0,0, 0,1,0 }\nPolygonVertexIndex: *3 { a: 0,1,-3 }")
                .unwrap();
        for version in [7400u32, 7500] {
            let mut file = b"Kaydara FBX Binary  \x00\x1a\x00".to_vec();
            file.extend(version.to_le_bytes());
            fn put(buf: &mut Vec<u8>, n: usize, v: u32) {
                if v >= 7500 {
                    buf.extend((n as u64).to_le_bytes())
                } else {
                    buf.extend((n as u32).to_le_bytes())
                }
            }
            let mut node = |key: &str, kind: u8, raw: Vec<u8>, count: u32| {
                use std::io::Write;
                let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::fast());
                z.write_all(&raw).unwrap();
                let payload = z.finish().unwrap();
                let props = 13 + payload.len();
                let end = file.len() + if version >= 7500 { 25 } else { 13 } + key.len() + props;
                put(&mut file, end, version);
                put(&mut file, 1, version);
                put(&mut file, props, version);
                file.push(key.len() as u8);
                file.extend(key.as_bytes());
                file.push(kind);
                file.extend(count.to_le_bytes());
                file.extend(1u32.to_le_bytes());
                file.extend((payload.len() as u32).to_le_bytes());
                file.extend(payload);
            };
            node(
                "Vertices",
                b'd',
                [0f64, 0., 0., 1., 0., 0., 0., 1., 0.]
                    .into_iter()
                    .flat_map(f64::to_le_bytes)
                    .collect(),
                9,
            );
            node(
                "PolygonVertexIndex",
                b'i',
                [0i32, 1, -3]
                    .into_iter()
                    .flat_map(i32::to_le_bytes)
                    .collect(),
                3,
            );
            assert_eq!(a.tris, fbx(&file).unwrap().tris);
        }
    }
    #[test]
    fn truncated_files_fail_cleanly() {
        for n in 0..96 {
            let mut b = vec![0u8; n];
            for fmt in ["png", "bmp", "fbx", "obj", "stl", "glb"] {
                assert!(parse(fmt, &b).is_err())
            }
            b.extend(b"Kaydara FBX Binary  ");
            assert!(fbx(&b).is_err())
        }
    }
}
fn tga(mut b: &[u8]) -> Res<Texture> {
    let header = take(&mut b, 18)?;
    if header[1] != 0
        || !matches!(header[2], 2 | 10)
        || !matches!(header[16], 24 | 32)
        || header[17] & 0xc0 != 0
    {
        return Err("Use truecolor TGA 24/32 bit");
    }
    let w = u16::from_le_bytes([header[12], header[13]]) as usize;
    let h = u16::from_le_bytes([header[14], header[15]]) as usize;
    dimensions(w, h)?;
    take(&mut b, header[0] as usize)?;
    let step = header[16] as usize / 8;
    let mut rgb = vec![0; w * h];
    let mut i = 0;
    while i < rgb.len() {
        let code = if header[2] == 10 {
            take(&mut b, 1)?[0]
        } else {
            0
        };
        let n = (code & 127) as usize + 1;
        if i + n > rgb.len() {
            return Err("TGA packet overflow");
        }
        let mut color = 0;
        for j in 0..n {
            if code < 128 || j == 0 {
                let p = take(&mut b, step)?;
                let alpha = if step == 4 && header[17] & 15 != 0 {
                    p[3]
                } else {
                    255
                };
                color = u32::from_le_bytes([p[0], p[1], p[2], alpha]);
            }
            let x = if header[17] & 16 != 0 {
                w - 1 - i % w
            } else {
                i % w
            };
            let y = if header[17] & 32 != 0 {
                i / w
            } else {
                h - 1 - i / w
            };
            rgb[y * w + x] = color;
            i += 1;
        }
    }
    Ok(Texture { w, h, rgb })
}
#[test]
fn tga_rle_origin() {
    let mut b = vec![0; 18];
    b[2] = 10;
    b[12] = 2;
    b[14] = 2;
    b[16] = 24;
    b.extend([129, 0, 20, 255, 1, 1, 2, 3, 4, 5, 6]);
    assert_eq!(
        tga(&b).unwrap().rgb,
        [0xff030201, 0xff060504, 0xffff1400, 0xffff1400]
    );
    b[18] = 133;
    assert!(tga(&b).is_err())
}
pub fn signature(root: &Path) -> u64 {
    inventory(root).1
}
fn inventory(root: &Path) -> (Vec<PathBuf>, u64) {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut files = vec![];
    fn visit(p: &Path, out: &mut Vec<PathBuf>, depth: u8) {
        if let Ok(dir) = fs::read_dir(p) {
            for e in dir.flatten() {
                if out.len() >= 1024 {
                    break;
                }
                if let Ok(t) = e.file_type() {
                    if t.is_dir() && depth < 6 {
                        visit(&e.path(), out, depth + 1)
                    } else if t.is_file() && supported(&e.path()) {
                        out.push(e.path())
                    }
                }
            }
        }
    }
    visit(root, &mut files, 0);
    files.sort();

    let mut state = DefaultHasher::new();
    for p in &files {
        p.hash(&mut state);
        if let Ok(m) = p.metadata() {
            m.len().hash(&mut state);
            m.modified().ok().hash(&mut state);
        }
    }
    (files, state.finish())
}

#[test]
fn thousand_assets_move_reimport_and_rebuild() {
    let root = std::env::temp_dir().join(format!(
        "ridge-import-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let old = root.join("old");
    let new = root.join("new");
    fs::create_dir_all(&old).unwrap();
    let texture = |red: u8| {
        let mut b = vec![0u8; 18];
        b[2] = 2;
        b[12] = 1;
        b[14] = 1;
        b[16] = 24;
        b.extend([0, 0, red]);
        b
    };
    fs::write(old.join("base.tga"), texture(80)).unwrap();
    for i in 0..999 {
        fs::write(
            old.join(format!("{i:04}.obj")),
            format!("# {i}\nv 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n"),
        )
        .unwrap();
    }
    let original = Library::scan(&root);
    assert!(original.errors.is_empty(), "{:?}", original.errors);
    assert_eq!(original.ids.len(), 1000);
    fs::rename(&old, &new).unwrap();
    let moved = Library::rescan(&root, || false, original.items);
    assert_eq!(moved.reused, 1000);
    assert_eq!(moved.ids, original.ids);
    fs::write(new.join("base.tga"), texture(125)).unwrap();
    let changed = Library::rescan(&root, || false, moved.items);
    assert_eq!(changed.reused, 999);
    assert_eq!(
        changed
            .ids
            .keys()
            .filter(|id| original.ids.contains_key(*id))
            .count(),
        999
    );
    let rebuilt = Library::scan(&root);
    assert_eq!(changed.ids, rebuilt.ids);
    assert!(
        changed
            .items
            .iter()
            .zip(&rebuilt.items)
            .all(|(a, b)| a.preview == b.preview)
    );
    fs::write(new.join("broken.tga"), [0]).unwrap();
    let failed = Library::rescan(&root, || false, changed.items);
    assert!(failed.errors.iter().any(|e| e.contains("broken.tga: ")));
    fs::remove_dir_all(root).unwrap();
}
