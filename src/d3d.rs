//! Windows SDK D3D11 compute path. All COM ownership stays on the render thread.
use super::{Material, Tri};
use std::{
    collections::HashMap,
    ffi::c_void,
    ops::Range,
    ptr::{null, null_mut},
};
type Ptr = *mut c_void;
type Result<T> = std::result::Result<T, String>;
#[link(name = "d3d11")]
unsafe extern "system" {
    fn D3D11CreateDevice(
        adapter: Ptr,
        driver: u32,
        software: Ptr,
        flags: u32,
        levels: *const u32,
        count: u32,
        sdk: u32,
        device: *mut Ptr,
        level: *mut u32,
        ctx: *mut Ptr,
    ) -> i32;
}
#[link(name = "d3dcompiler")]
unsafe extern "system" {
    fn D3DCompile(
        src: *const u8,
        len: usize,
        name: Ptr,
        defines: Ptr,
        includes: Ptr,
        entry: *const i8,
        profile: *const i8,
        flags: u32,
        flags2: u32,
        code: *mut Ptr,
        errors: *mut Ptr,
    ) -> i32;
}
#[derive(Default)]
struct Com(Ptr);
// Vtable slots follow d3d11.h (ID3D11Device/DeviceContext) and ID3DBlob.
// Every call supplies the exact ABI signature, with the interface as first argument.
macro_rules! call{
 ($o:expr,$slot:expr,$typ:ty $(,$arg:expr)* )=>{{
 let obj=$o.0;assert!(!obj.is_null());
 let addr=*(*(obj as *const *const Ptr)).add($slot);
 let method=std::mem::transmute::<Ptr,$typ>(addr);
 method(obj $(,$arg)*)
 }}
}
impl Drop for Com {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                call!(self, 2, unsafe extern "system" fn(Ptr) -> u32);
            }
        }
    }
}
fn check(hr: i32) -> Result<()> {
    if hr < 0 {
        Err(format!("D3D11 error 0x{hr:08x}"))
    } else {
        Ok(())
    }
}
#[repr(C)]
struct Mapped {
    ptr: Ptr,
    row: u32,
    depth: u32,
}
struct Buffer {
    raw: Com,
    view: Com,
    words: usize,
}
impl Buffer {
    fn create(dev: &Com, words: usize, bind: u32) -> Result<Self> {
        let bytes = u32::try_from(words * 4).map_err(|_| "Buffer too large")?;
        // D3D11_BUFFER_DESC: dynamic input, default output or staging readback.
        let (usage, access) = match bind {
            8 => (2, 0x10000),
            0 => (3, 0x20000),
            _ => (0, 0),
        };
        let desc = [bytes, usage, bind, access, 0, 0];
        let mut raw = Com::default();
        let mut view = Com::default();
        unsafe {
            check(call!(
                dev,
                3,
                unsafe extern "system" fn(Ptr, *const u32, Ptr, *mut Ptr) -> i32,
                desc.as_ptr(),
                null_mut(),
                &mut raw.0
            ))?;
            if bind != 0 {
                // DXGI_FORMAT_R32_UINT, BUFFER view, first element zero.
                let spec = [42u32, 1, 0, words as u32, 0, 0];
                check(call!(
                    dev,
                    if bind == 8 { 7 } else { 8 },
                    unsafe extern "system" fn(Ptr, Ptr, *const u32, *mut Ptr) -> i32,
                    raw.0,
                    spec.as_ptr(),
                    &mut view.0
                ))?;
            }
        }
        Ok(Self { raw, view, words })
    }
    fn map(&self, ctx: &Com, mode: u32) -> Result<*mut u32> {
        let mut out = Mapped {
            ptr: null_mut(),
            row: 0,
            depth: 0,
        };
        unsafe {
            check(call!(
                ctx,
                14,
                unsafe extern "system" fn(Ptr, Ptr, u32, u32, u32, *mut Mapped) -> i32,
                self.raw.0,
                0,
                mode,
                0,
                &mut out
            ))?;
        }
        if out.ptr.is_null() {
            return Err("Device lost".into());
        }
        Ok(out.ptr.cast())
    }
    fn unmap(&self, ctx: &Com) {
        unsafe {
            call!(
                ctx,
                15,
                unsafe extern "system" fn(Ptr, Ptr, u32),
                self.raw.0,
                0
            )
        }
    }
}
// Timestamp queries bracket Dispatch only. Resolve after the existing staging
// readback. Drivers without timestamps retain normal rendering.
struct Timer {
    interval: Com,
    start: Com,
    end: Com,
}
impl Timer {
    fn new(dev: &Com) -> Result<Self> {
        let query = |kind: u32| -> Result<Com> {
            let mut q = Com::default();
            let desc = [kind, 0];
            unsafe {
                check(call!(
                    dev,
                    24,
                    unsafe extern "system" fn(Ptr, *const u32, *mut Ptr) -> i32,
                    desc.as_ptr(),
                    &mut q.0
                ))?;
            }
            Ok(q)
        };
        Ok(Self {
            interval: query(3)?,
            start: query(2)?,
            end: query(2)?,
        })
    }
    fn begin(&self, ctx: &Com) {
        unsafe {
            call!(
                ctx,
                27,
                unsafe extern "system" fn(Ptr, Ptr),
                self.interval.0
            );
            call!(ctx, 28, unsafe extern "system" fn(Ptr, Ptr), self.start.0);
        }
    }
    fn finish(&self, ctx: &Com) {
        unsafe {
            call!(ctx, 28, unsafe extern "system" fn(Ptr, Ptr), self.end.0);
            call!(
                ctx,
                28,
                unsafe extern "system" fn(Ptr, Ptr),
                self.interval.0
            );
        }
    }
    fn resolve(&self, ctx: &Com) -> Option<f64> {
        #[repr(C)]
        #[derive(Default)]
        struct Interval {
            frequency: u64,
            disjoint: i32,
        }
        let mut interval = Interval::default();
        let (mut begin, mut end) = (0u64, 0u64);
        // GetData returns S_FALSE when results have not landed yet. Never spin.
        unsafe {
            for (q, ptr, size) in [
                (
                    &self.interval,
                    std::ptr::from_mut(&mut interval).cast::<c_void>(),
                    std::mem::size_of::<Interval>() as u32,
                ),
                (&self.start, std::ptr::from_mut(&mut begin).cast(), 8),
                (&self.end, std::ptr::from_mut(&mut end).cast(), 8),
            ] {
                if call!(
                    ctx,
                    29,
                    unsafe extern "system" fn(Ptr, Ptr, Ptr, u32, u32) -> i32,
                    q.0,
                    ptr,
                    size,
                    1
                ) != 0
                {
                    return None;
                }
            }
        }
        if interval.frequency == 0 || interval.disjoint != 0 {
            return None;
        }
        Some(end.checked_sub(begin)? as f64 * 1000. / interval.frequency as f64)
    }
}
pub(super) struct Gpu {
    timer: Option<Timer>,
    pub(super) dispatch_ms: Option<f64>,
    #[cfg(test)]
    pub(super) simulate_loss: bool,
    dev: Com,
    ctx: Com,
    shader: Com,
    input: Option<Buffer>,
    output: Option<(Buffer, Buffer)>,
    words: Vec<u32>,
    bins: Vec<Vec<u32>>,
    textures: HashMap<usize, u32>,
    // Slot zero leaves the CPU ground untouched. Scene ID zero is a valid draw.
    palette: [u32; 256],
    slots: usize,
    cols: usize,
    links: usize,
    overflow: bool,
}
impl Gpu {
    pub(super) fn new(warp: bool) -> Result<Self> {
        let mut dev = Com::default();
        let mut ctx = Com::default();
        unsafe {
            check(D3D11CreateDevice(
                null_mut(),
                if warp { 5 } else { 1 },
                null_mut(),
                0,
                &0xb000,
                1,
                7,
                &mut dev.0,
                null_mut(),
                &mut ctx.0,
            ))?;
        }
        let shader = create_shader(&dev, include_bytes!("tiles.hlsl"))?;
        Ok(Self {
            #[cfg(test)]
            simulate_loss: false,
            timer: Timer::new(&dev).ok(),
            dispatch_ms: None,
            dev,
            ctx,
            shader,
            input: None,
            output: None,
            words: vec![],
            bins: vec![],
            textures: HashMap::new(),
            palette: [0; 256],
            slots: 0,
            cols: 0,
            links: 0,
            overflow: false,
        })
    }
    pub(super) fn begin(&mut self, w: usize, h: usize, inv: f32) {
        self.cols = w.div_ceil(16);
        self.bins.resize_with(self.cols * h.div_ceil(16), Vec::new);
        for b in &mut self.bins {
            b.clear();
        }
        self.words.clear();
        self.words.extend([w as u32, h as u32, inv.to_bits(), 0]);
        self.words.resize(5 + h + self.bins.len(), 0);
        self.textures.clear();
        self.slots = 0;
        self.links = 0;
        self.overflow = false;
    }
    pub(super) fn triangle(
        &mut self,
        [a, b, c]: Tri,
        mat: &Material,
        light: u32,
        xs: Range<usize>,
        ys: Range<usize>,
    ) {
        if ys.is_empty() || self.overflow {
            return;
        }
        let (u, v, r, s) = (b[0] - a[0], b[1] - a[1], c[0] - a[0], c[1] - a[1]);
        let inv = (u * s - v * r).recip();
        let mut tex = [0; 3];
        if let Some(t) = mat.texture {
            let key = t.rgb.as_ptr() as usize;
            if !self.textures.contains_key(&key) && self.words.len() + t.rgb.len() > 16_777_216 {
                self.overflow = true;
                return;
            }
            let addr = self.textures.entry(key).or_insert_with(|| {
                let addr = self.words.len() as u32;
                self.words.extend_from_slice(&t.rgb);
                addr
            });
            tex = [*addr, t.w as u32, t.h as u32];
        }
        let addr = self.words.len() as u32;
        self.words.extend(a.map(f32::to_bits));
        self.words.extend(
            [
                s * inv,
                -r * inv,
                b[2] - a[2],
                b[3] - a[3],
                b[4] - a[4],
                -v * inv,
                u * inv,
                c[2] - a[2],
                c[3] - a[3],
                c[4] - a[4],
            ]
            .map(f32::to_bits),
        );
        // Draws arrive grouped by object. Keep full IDs for a late switch to wide output.
        if self.slots < 256 && (self.slots == 0 || self.palette[self.slots] != mat.id) {
            self.slots += 1;
            if self.slots < 256 {
                self.palette[self.slots] = mat.id;
            }
        }
        self.words.extend([
            mat.color,
            tex[0],
            tex[1],
            tex[2],
            mat.texture.and(mat.tint).unwrap_or(0xffffff),
            light,
            mat.id,
            self.slots as u32,
            mat.terms.flags | (u32::from(mat.atlas) << 3) | (u32::from(mat.smooth.is_some()) << 4),
        ]);
        if let Some(gradient) = mat.smooth {
            for row in gradient {
                self.words.extend(row.map(f32::to_bits));
            }
        } else if mat.terms.flags != 0 {
            self.words.extend(mat.terms.mul.map(f32::to_bits));
            self.words.extend(mat.terms.add.map(f32::to_bits));
        }
        for y in ys.start / 16..ys.end.div_ceil(16) {
            for x in xs.start / 16..xs.end.div_ceil(16) {
                let bin = &mut self.bins[y * self.cols + x];
                if bin.len() >= 1024 || self.links >= 1_500_000 || self.words.len() > 24_000_000 {
                    self.overflow = true;
                    return;
                }
                bin.push(addr);
                self.links += 1;
            }
        }
    }
    pub(super) fn readback_bytes(&self) -> usize {
        self.output.as_ref().map_or(0, |(_, stage)| stage.words * 4)
    }
    pub(super) fn removal_reason(&self) -> Option<i32> {
        #[cfg(test)]
        if self.simulate_loss {
            return Some(0x887a0005u32 as i32);
        }
        // ID3D11Device::GetDeviceRemovedReason, Windows SDK d3d11.h.
        let hr = unsafe { call!(self.dev, 39, unsafe extern "system" fn(Ptr) -> i32) };
        (hr < 0).then_some(hr)
    }
    pub(super) fn finish(&mut self, rgb: &mut [u32], ids: &mut [u32], depth: &[f32]) -> Result<()> {
        #[cfg(test)]
        if self.simulate_loss {
            return Err("Simulated removal".into());
        }
        let w = self.words[0] as usize;
        let h = self.words[1] as usize;
        if self.overflow || w == 0 || h == 0 || w * h > 12_000_000 {
            return Err("GPU preview frame budget exceeded".into());
        }
        assert_eq!(rgb.len(), w * h);
        assert_eq!(ids.len(), w * h);
        // The ground plane has constant depth across each row.
        for y in 0..h {
            self.words[4 + y] = depth[y * w].to_bits();
        }
        for (i, b) in self.bins.iter().enumerate() {
            self.words[4 + h + i] = self.words.len() as u32;
            self.words.extend_from_slice(b);
        }
        self.words[4 + h + self.bins.len()] = self.words.len() as u32;
        let compact = self.slots < 256;
        self.words[3] = u32::from(compact);
        let n = w * h * if compact { 1 } else { 2 };
        if self
            .input
            .as_ref()
            .is_none_or(|b| b.words < self.words.len())
        {
            self.input = Some(Buffer::create(
                &self.dev,
                self.words.len().next_multiple_of(65536),
                8,
            )?);
        }
        if self.output.as_ref().is_none_or(|(b, _)| b.words != n) {
            self.output = Some((
                Buffer::create(&self.dev, n, 128)?,
                Buffer::create(&self.dev, n, 0)?,
            ));
        }
        let src = self.input.as_ref().unwrap();
        let (out, stage) = self.output.as_ref().unwrap();
        let ctx = &self.ctx;
        // Mapped ranges are bounded by the allocations above. Unmap before reuse.
        unsafe {
            let ptr = src.map(ctx, 4)?;
            std::ptr::copy_nonoverlapping(self.words.as_ptr(), ptr, self.words.len());
            src.unmap(ctx);
            call!(
                ctx,
                67,
                unsafe extern "system" fn(Ptr, u32, u32, *const Ptr),
                0,
                1,
                &src.view.0
            );
            call!(
                ctx,
                68,
                unsafe extern "system" fn(Ptr, u32, u32, *const Ptr, *const u32),
                0,
                1,
                &out.view.0,
                null()
            );
            call!(
                ctx,
                69,
                unsafe extern "system" fn(Ptr, Ptr, Ptr, u32),
                self.shader.0,
                null_mut(),
                0
            );
            if let Some(t) = &self.timer {
                t.begin(ctx);
            }
            call!(
                ctx,
                41,
                unsafe extern "system" fn(Ptr, u32, u32, u32),
                self.cols as u32,
                h.div_ceil(16) as u32,
                1
            );
            if let Some(t) = &self.timer {
                t.finish(ctx);
            }
            call!(ctx, 110, unsafe extern "system" fn(Ptr));
            call!(
                ctx,
                47,
                unsafe extern "system" fn(Ptr, Ptr, Ptr),
                stage.raw.0,
                out.raw.0
            );
            let pairs = std::slice::from_raw_parts(stage.map(ctx, 1)?, n);
            if compact {
                for ((pixel, id), &packed) in rgb.iter_mut().zip(ids).zip(pairs) {
                    if packed != 0 {
                        *pixel = packed & 0xffffff;
                        *id = self.palette[(packed >> 24) as usize];
                    }
                }
            } else {
                for ((pixel, id), pair) in rgb.iter_mut().zip(ids).zip(pairs.as_chunks::<2>().0) {
                    if pair[0] != 0 {
                        *pixel = pair[0] & 0xffffff;
                        *id = pair[1];
                    }
                }
            }
            stage.unmap(ctx);
            self.dispatch_ms = self.timer.as_ref().and_then(|t| t.resolve(ctx));
        }
        Ok(())
    }
}

type Bytecode = std::sync::Arc<[u8]>;
fn shader_bytes(src: &[u8]) -> Result<Bytecode> {
    use sha2::{Digest, Sha256};
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<[u8; 32], Bytecode>>> = OnceLock::new();
    if src.is_empty() || src.len() > 262144 {
        return Err("Shader must contain 1 to 262144 bytes".into());
    }
    let key: [u8; 32] = Sha256::digest(src).into();
    let mut cache = CACHE
        .get_or_init(Default::default)
        .lock()
        .map_err(|_| "Shader cache unavailable")?;
    if let Some(bytes) = cache.get(&key) {
        return Ok(bytes.clone());
    }
    let mut code = Com::default();
    let mut err = Com::default();
    // The source slice stays live during compilation. Copy the blob before releasing COM.
    let bytes: Bytecode = unsafe {
        let hr = D3DCompile(
            src.as_ptr(),
            src.len(),
            null_mut(),
            null_mut(),
            null_mut(),
            c"main".as_ptr(),
            c"cs_5_0".as_ptr(),
            0,
            0,
            &mut code.0,
            &mut err.0,
        );
        if hr < 0 && !err.0.is_null() {
            let p = call!(err, 3, unsafe extern "system" fn(Ptr) -> Ptr);
            let len = call!(err, 4, unsafe extern "system" fn(Ptr) -> usize);
            return Err(
                String::from_utf8_lossy(std::slice::from_raw_parts(p.cast(), len)).into_owned(),
            );
        }
        check(hr)?;
        let ptr = call!(code, 3, unsafe extern "system" fn(Ptr) -> Ptr);
        let len = call!(code, 4, unsafe extern "system" fn(Ptr) -> usize);

        std::slice::from_raw_parts(ptr.cast::<u8>(), len).into()
    };
    if cache.len() >= 8 {
        cache.clear();
    }
    cache.insert(key, bytes.clone());
    Ok(bytes)
}
fn create_shader(dev: &Com, src: &[u8]) -> Result<Com> {
    let code = shader_bytes(src)?;
    let mut shader = Com::default();
    unsafe {
        check(call!(
            dev,
            18,
            unsafe extern "system" fn(Ptr, Ptr, usize, Ptr, *mut Ptr) -> i32,
            code.as_ptr().cast_mut().cast(),
            code.len(),
            null_mut(),
            &mut shader.0
        ))?;
    }
    Ok(shader)
}
impl Gpu {
    pub(super) fn reload(&mut self, src: &[u8]) -> Result<()> {
        let next = create_shader(&self.dev, src)?;
        self.shader = next;
        Ok(())
    }
}
#[test]
fn cached_reload_preserves_working_kernel() {
    let src = include_bytes!("tiles.hlsl");
    let a = shader_bytes(src).unwrap();
    let b = shader_bytes(src).unwrap();
    assert!(std::sync::Arc::ptr_eq(&a, &b));
    let mut gpu = Gpu::new(true).unwrap();
    let old = gpu.shader.0;
    assert!(gpu.reload(b"broken shader").is_err());
    assert_eq!(gpu.shader.0, old);
    let mut edited = src.to_vec();
    edited.extend_from_slice(b"\n// revision");
    gpu.reload(&edited).unwrap();
    assert!(!gpu.shader.0.is_null());
}
