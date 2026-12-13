//! Continuous sphere contact with triangle faces, finite edges and vertices.
use super::{CUBE, Data, Library, SPHERE, Scene};
type V = [f64; 3];
fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
fn at(a: V, b: V, t: f64) -> V {
    std::array::from_fn(|i| a[i] + b[i] * t)
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross([a, b, c]: V, [x, y, z]: V) -> V {
    [b * z - c * y, c * x - a * z, a * y - b * x]
}
// Entry root only, so a camera initially overlapping can move away.
fn root(p: V, d: V, r: f64) -> Option<f64> {
    let a = dot(d, d);
    let b = dot(p, d);
    let c = dot(p, p) - r * r;
    let det = b * b - a * c;
    if a < 1e-20 || b >= 0. || det < 0. {
        return None;
    }
    Some(c.max(0.) / (-b + det.sqrt()))
}
fn sweep(p: V, d: V, r: f64, [a, b, c]: [V; 3], mut best: f64) -> f64 {
    let edges = [(a, b), (b, c), (c, a)];
    let n = cross(sub(b, a), sub(c, a));
    let len = dot(n, n).sqrt();
    if len > 1e-12 {
        let n = n.map(|x| x / len);
        let dist = dot(sub(p, a), n);
        let speed = dot(d, n);
        if dist * speed < 0. {
            let t = ((dist.abs() - r) / speed.abs()).max(0.);
            if t < best {
                let q = at(p, d, t);
                if edges
                    .iter()
                    .all(|&(x, y)| dot(cross(sub(y, x), sub(q, x)), n) >= -1e-10)
                {
                    best = t;
                }
            }
        }
    }
    for (x, y) in edges {
        let w = sub(p, x);
        let e = sub(y, x);
        let l = dot(e, e);
        if let Some(t) = root(w, d, r) {
            best = best.min(t);
        }
        if l < 1e-20 {
            continue;
        }
        let u = dot(w, e) / l;
        let v = dot(d, e) / l;
        if let Some(t) = root(at(w, e, -u), at(d, e, -v), r)
            && (0.0..=1.0).contains(&(u + v * t))
        {
            best = best.min(t);
        }
    }
    best
}
pub fn camera_cast(scene: &Scene, lib: &Library, start: V, delta: V, r: f64) -> f64 {
    let mut best = 1f64;
    for o in &scene.objects {
        if !o.surface.collision || o.surface.hidden || o.behavior == crate::Behavior::Pickup {
            continue;
        }
        let mesh = if o.surface.pbr.is_some_and(|p| p.sphere) {
            &*SPHERE
        } else if let Some(Data::Model(m)) = o.asset.as_ref().and_then(|id| lib.get(id)) {
            m
        } else {
            &*CUBE
        };
        let axes = o.axes();
        let local = |v| axes.map(|axis| dot(axis, v));
        let p = local(sub(start, o.position));
        let d = local(delta);
        if (0..3).any(|k| {
            let h = o.scale[k].abs() * 0.5 + r;
            p[k].min(p[k] + best * d[k]) > h || p[k].max(p[k] + best * d[k]) < -h
        }) {
            continue;
        }
        for tri in &mesh.tris {
            let pts = tri.map(|v| std::array::from_fn(|k| v[k] as f64 * o.scale[k]));
            best = sweep(p, d, r, pts, best);
        }
    }
    if best < 1. {
        (best - 1e-5 / dot(delta, delta).sqrt().max(1e-9)).max(0.)
    } else {
        1.
    }
}
#[test]
fn continuous_contacts() {
    let tri = [[0., 0., 0.], [2., 0., 0.], [0., 2., 0.]];
    let hit = |x, y| sweep([x, y, 5.], [0., 0., -100.], 0.5, tri, 1.);
    assert!((hit(0.5, 0.5) - 0.045).abs() < 1e-9);
    assert!((hit(-0.3, 1.) - 0.046).abs() < 1e-9);
    assert!((hit(-0.3, -0.4) - 0.05).abs() < 1e-8);
    assert_eq!(hit(1.9, 1.9), 1.);
    assert_eq!(sweep([0.5, 0.5, 0.1], [0., 0., 2.], 0.5, tri, 1.), 1.);
}
