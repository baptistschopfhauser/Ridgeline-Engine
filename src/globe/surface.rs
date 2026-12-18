//! Procedural test planet. Sample a continuous 3D field on the sphere so
//! there is no longitude seam. This is a material, not elevation data.
use super::*;

const SUN: V = [-0.795, 0.484, 0.365];
fn sat(x: f64) -> f64 {
    x.clamp(0., 1.)
}
fn blend(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
fn mix(a: V, b: V, t: f64) -> V {
    std::array::from_fn(|i| blend(a[i], b[i], sat(t)))
}
fn rgb([r, g, b]: V) -> u32 {
    let byte = |x: f64| x.clamp(0., 255.) as u32;
    (byte(r) << 16) | (byte(g) << 8) | byte(b)
}
fn hash(x: u32) -> f64 {
    let k = (x ^ (x >> 16)).wrapping_mul(0x7feb352d);
    let z = (k ^ (k >> 15)).wrapping_mul(0x846ca68b);
    (z ^ (z >> 16)) as f64 / u32::MAX as f64
}
fn noise(p: V) -> f64 {
    let [x, y, z] = p.map(|v| v.floor() as i32 as u32);
    let [u, v, w] = p.map(|s| {
        let t = s - s.floor();
        t * t * (3. - 2. * t)
    });
    let ystep = 0x9e3779b9;
    let base = x
        .wrapping_mul(0x632be5ab)
        .wrapping_add(y.wrapping_mul(ystep))
        .wrapping_add(z.wrapping_mul(0x85157af5));
    let line = |k: u32| blend(hash(k), hash(k.wrapping_add(0x632be5ab)), u);
    let slice = |k: u32| blend(line(k), line(k.wrapping_add(ystep)), v);
    blend(slice(base), slice(base.wrapping_add(0x85157af5)), w)
}
fn fractal(mut p: V, octaves: usize) -> f64 {
    let mut value = 0.;
    let mut amplitude = 0.5;
    for _ in 0..octaves {
        value += amplitude * (noise(p) - 0.5);
        p = [p[1] * 2.07 + 4.71, p[2] * 2.07 - 3.78, p[0] * 2.07 + 1.24];
        amplitude *= 0.54;
    }
    value + 0.5
}
// Evaluate small waves in world metres. Attenuate each frequency
// before its wavelength falls below the projected pixel footprint.
fn ripple(n: V, ray: V, footprint: f64, water: V) -> V {
    let mut slope = [0.; 3];
    for (direction, rate, strength) in [
        ([0.35, 0.89, 0.31], 1.7, 0.095),
        ([-0.22, 0.78, 0.58], 3.2, 0.083),
        ([0.91, 0.39, -0.16], 5.5, 0.06),
        ([-0.55, 0.63, 0.54], 12.3, 0.048),
        ([0.47, 0.29, 0.83], 28.5, 0.04),
        ([-0.67, 0.73, 0.13], 49., 0.024),
    ] {
        let fade = sat(1. - footprint * rate * 0.34);
        if fade > 0. {
            let phase = dot(n, direction) * RADIUS_M * rate;
            slope = add(slope, direction, strength * fade * phase.sin());
        }
    }
    let normal = unit(add(n, slope, 1.));
    let cosine = sat(-dot(normal, ray));
    let reflected = add(ray, normal, 2. * cosine);
    let fresnel = 0.035 + 0.92 * (1. - cosine).powi(5);
    let sky = mix(
        [168., 218., 249.],
        [48., 122., 193.],
        sat(dot(n, reflected) * 1.8),
    );
    let tint = add(water, [0., 36., 39.], 1. + slope[1]);
    let sun = sat(dot(reflected, SUN)).powi(550);
    add(mix(tint, sky, fresnel), [255., 228., 183.], sun * 2.7)
}
fn terrain(n: V, footprint: f64, ray: V, day: f64) -> V {
    let land = fractal(add(mul(n, 4.7), [1.23, -4.55, 0.45], 1.), 8) - 0.529;
    let ice = (n[1].abs() - 0.92 + land * 0.4) * 20.;
    let micro = if footprint < 150. {
        fractal(mul(n, RADIUS_M * 0.034), 4) - 0.5
    } else {
        0.
    };
    let mut base = if land < 0. {
        let sea = mix(
            [8., 35., 76.],
            [18., 153., 168.],
            (1. + land * 30.).max(0.).powi(3),
        );
        let half = unit(add(SUN, ray, -1.));
        let glint = sat(dot(n, half) + micro * 0.005);
        let sun = glint.powi(200) * 0.45 + glint.powi(1400) * 0.6;
        let deep = add(mul(sea, 1. + micro * 0.65), [236., 200., 153.], sun);
        if footprint < 2. {
            mix(deep, ripple(n, ray, footprint, deep), 1. - footprint * 0.5)
        } else {
            deep
        }
    } else {
        let ridge = (fractal(mul(n, 45.), 5) - 0.5).abs();
        let sand = 1. - ((n[1].abs() - 0.36) * 7.).abs() + ridge * 2. - land * 2.;
        let relief = fractal(mul(n, 175.), 4);
        let forest = mix([22., 68., 60.], [109., 137., 75.], relief * 1.6 - 0.35);
        let base = mix(forest, [215., 175., 121.], sand);
        let mountains = land * 5. + ridge + relief - 1.;
        let base = mix(base, [122., 111., 93.], mountains * 3.);
        let base = mix(base, [217., 227., 226.], (mountains - 0.56) * 7.);
        let coast = mix([211., 192., 137.], base, land * 180.);
        mul(coast, 0.64 + relief * 0.74 + micro * 0.95)
    };
    base = mix(base, [198., 222., 238.], ice);
    mul(base, 0.09 + day * 1.21)
}
fn clouds(n: V) -> f64 {
    let twist = fractal(mul(n, 6.), 3);
    let p = add(mul(n, 11.), [1.45, 0.64, -0.73], twist * 2.);
    let band = fractal([p[0], p[1] * 1.8, p[2]], 6);
    let wisps = noise(mul(n, 110.));
    sat((band - 0.52) * 5. + wisps * 0.32 - 0.17)
}
fn stars(ray: V) -> V {
    let [x, y, z] = ray.map(|s| (s * 660.).floor() as i32 as u32);
    let h = hash(x.wrapping_mul(43823) ^ y.wrapping_mul(7801) ^ z.wrapping_mul(6113));
    let star = sat((h - 0.997) * 334.).powi(3);
    let sky = mix([3., 7., 17.], [13., 23., 44.], (ray[1] + 0.6) * 0.6);
    add(sky, [145., 165., 190.], star)
}
pub(super) fn shade(cam: &Camera, ray: V, step: f64) -> u32 {
    let down = -dot(cam.up, ray);
    let sun = dot(ray, SUN).max(0.);
    let local = sat((dot(cam.up, SUN) + 0.13) * 2.5);
    let atmosphere = (-cam.height / 28000.).exp();
    let haze = [157., 200., 239.];
    let mut col = if let Some(d) = hit(cam.height, down) {
        let n = mul(add(cam.eye(), ray, d), 1. / RADIUS_M);
        let day = sat(dot(n, SUN) * 1.1 + 0.055).sqrt();
        let grazing = sat(1. + dot(n, ray));
        let mut ground = terrain(n, step * d, ray, day);
        let air = 1. - (-d / 28000.).exp();
        ground = mix(
            ground,
            mul(haze, 0.08 + 0.9 * day),
            air * (0.68 * atmosphere + 0.08),
        );
        let rim = grazing.powi(3) * air;
        ground = add(ground, [41., 128., 228.], rim * day);
        mix(ground, [171., 216., 255.], rim * rim * day)
    } else {
        let space = stars(ray);
        let height =
            (RADIUS_M + cam.height) * (1. - down.max(0.).powi(2)).max(0.).sqrt() - RADIUS_M;
        let glow = (-height / 18500.).exp();
        let zenith = sat(-down).powf(0.42);
        let sky = mix(haze, [23., 97., 180.], zenith);
        let limb = mul([68., 145., 244.], glow * (0.36 + local * 0.9));
        let mut col = mix(add(space, limb, 1.), mul(sky, local + 0.06), atmosphere);
        col = add(
            col,
            [252., 203., 133.],
            sun.powi(45) * 0.45 * atmosphere + sun.powi(18000) * 2.5,
        );
        col
    };
    // Offset cloud shell with correct near/far roots for cameras on either side.
    let shell = 9000.;
    let b = (RADIUS_M + cam.height) * down;
    let c = (cam.height - shell) * (cam.height + shell + 2. * RADIUS_M);
    let disc = b * b - c;
    if disc >= 0.
        && (cam.height >= shell && down > 0.
            || cam.height < shell && hit(cam.height, down).is_none())
    {
        let d = if cam.height >= shell {
            b - disc.sqrt()
        } else {
            b + disc.sqrt()
        };
        let n = mul(add(cam.eye(), ray, d), 1. / (RADIUS_M + shell));
        let day = sat(dot(n, SUN) + 0.06).sqrt();
        let local = if cam.height < 120_000. {
            let p = mul(n, 462.);
            let cover = fractal([p[0], p[1] * 0.55, p[2]], 6);
            sat((cover - 0.552) * 7.) * (1. - cam.height / 120_000.) * 0.84
        } else {
            0.
        };
        let alpha = clouds(n).max(local) * sat((cam.height - shell).abs() / 2000.);
        let light = mul([246., 249., 255.], 0.07 + day * 1.18);
        col = mix(col, light, alpha * 0.94);
    }
    rgb(col)
}
