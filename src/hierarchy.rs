//! Scene files store world poses. Apply the change from the parent bind
//! pose exactly once in parent-first order. TRS has no shear component.
use crate::{Object, Scene};
type V = [f64; 3];
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Pose {
    position: V,
    scale: V,
    rotation: f64,
    tilt: [f64; 2],
    axes: [V; 3],
}
impl From<&Object> for Pose {
    fn from(o: &Object) -> Self {
        Self {
            position: o.position,
            scale: o.scale,
            rotation: o.rotation,
            tilt: o.tilt,
            axes: o.axes(),
        }
    }
}
impl Pose {
    pub fn inherit(self, parent: &Object, child: &mut Object) {
        let now = Self::from(parent);
        if self == now {
            return;
        }
        let ratio: V = std::array::from_fn(|i| now.scale[i] / self.scale[i]);
        let local = |v: V| {
            self.axes
                .map(|axis| axis[0] * v[0] + axis[1] * v[1] + axis[2] * v[2])
        };
        let world = |v: V| -> V {
            std::array::from_fn(|i| {
                now.axes[0][i] * v[0] + now.axes[1][i] * v[1] + now.axes[2][i] * v[2]
            })
        };
        let delta: V = std::array::from_fn(|i| child.position[i] - self.position[i]);
        let offset = local(delta);
        let moved = world(std::array::from_fn(|i| offset[i] * ratio[i]));
        child.position = std::array::from_fn(|i| now.position[i] + moved[i]);
        child.scale = std::array::from_fn(|i| child.scale[i] * ratio[i]);
        if now.tilt == self.tilt {
            child.rotation += now.rotation - self.rotation;
            return;
        }
        let [x, y, z] = child.axes().map(|axis| world(local(axis)));
        let horizontal = x[0].hypot(x[2]);
        child.tilt[1] = x[1].atan2(horizontal).to_degrees();
        if horizontal > 1e-10 {
            child.rotation = x[2].atan2(x[0]).to_degrees();
            child.tilt[0] = (-z[1]).atan2(y[1]).to_degrees();
        } else {
            child.rotation = (-z[0]).atan2(z[2]).to_degrees();
            child.tilt[0] = 0.;
        }
    }
}
impl Scene {
    /// Propagate from explicitly edited world poses. Explicitly moved children
    /// (e.g. a multi-selection) already have their desired world pose.
    pub fn propagate_edits(&mut self, old: &Scene) -> Result<(), String> {
        if self.objects.len() != old.objects.len()
            || self
                .objects
                .iter()
                .zip(&old.objects)
                .any(|(a, b)| a.id != b.id || a.parent != b.parent)
        {
            return Err("Hierarchy changed during transform".into());
        }
        if !self.objects.iter().any(|o| o.parent.is_some()) {
            return Ok(());
        }
        let graph =
            ridgeline_kernel::Hierarchy::build(old.objects.iter().map(|o| (o.id, o.parent)))
                .map_err(|e| e.to_string())?;
        let mut staged = self.clone();
        for (child, parent) in graph.order {
            let before = &old.objects[child];
            if Pose::from(before) != Pose::from(&self.objects[child]) {
                continue;
            }
            let mut next = before.clone();
            Pose::from(&old.objects[parent]).inherit(&staged.objects[parent], &mut next);
            if next != *before && (before.surface.locked || before.surface.hidden) {
                return Err("Unlock or reveal descendants first".into());
            }
            staged.objects[child] = next;
        }
        staged.validate().map_err(|e| e.to_string())?;
        *self = staged;
        Ok(())
    }
}

#[test]
fn composed_axes_including_singular_roll() {
    for roll in [-90., -47., 0., 46., 90.] {
        let mut old = Scene {
            version: 3,
            ..Default::default()
        };
        old.objects[1].parent = Some(old.objects[0].id);
        let mut s = old.clone();
        s.objects[0].tilt = [37., roll];
        s.objects[0].rotation = 81.;
        s.propagate_edits(&old).unwrap();
        for (x, y) in s.objects[0]
            .axes()
            .into_iter()
            .flatten()
            .zip(s.objects[1].axes().into_iter().flatten())
        {
            assert!((x - y).abs() < 1e-9);
        }
    }
}
