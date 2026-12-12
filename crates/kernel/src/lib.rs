//! Stable scene identities, dependency order and static system lifecycle.
use std::collections::{BTreeMap, VecDeque};

#[derive(Default)]
pub struct Hierarchy {
    pub order: Vec<(usize, usize)>,
    pub entities: BTreeMap<u32, usize>,
}
impl Hierarchy {
    pub fn build(
        nodes: impl IntoIterator<Item = (u32, Option<u32>)>,
    ) -> Result<Self, &'static str> {
        let nodes: Vec<_> = nodes.into_iter().collect();
        let mut world = Self::default();
        for (i, &(id, _)) in nodes.iter().enumerate() {
            if id == 0 || world.entities.insert(id, i).is_some() {
                return Err("duplicate or zero ID");
            }
        }
        let mut children = vec![Vec::new(); nodes.len()];
        let mut queue = VecDeque::new();
        for (i, &(_, parent)) in nodes.iter().enumerate() {
            if let Some(id) = parent {
                children[*world.entities.get(&id).ok_or("missing parent")?].push(i);
            } else {
                queue.push_back(i);
            }
        }
        let mut visited = 0;
        while let Some(p) = queue.pop_front() {
            visited += 1;
            for &i in &children[p] {
                world.order.push((i, p));
                queue.push_back(i);
            }
        }
        if visited != nodes.len() {
            return Err("parent cycle");
        }
        Ok(world)
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Fixed,
    Display,
}
pub struct Plugin<T> {
    pub name: &'static str,
    pub api: u32,
    pub requires: &'static [&'static str],
    pub phase: Phase,
    pub update: fn(&mut T, f64),
}
pub struct Schedule<T>(Vec<Plugin<T>>);
impl<T> Default for Schedule<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}
impl<T> Schedule<T> {
    pub fn install(&mut self, plugin: Plugin<T>) -> Result<(), &'static str> {
        if plugin.api != 1 || plugin.name.is_empty() || self.0.iter().any(|p| p.name == plugin.name)
        {
            return Err("incompatible plugin");
        }
        if plugin
            .requires
            .iter()
            .any(|name| !self.0.iter().any(|p| p.name == *name))
        {
            return Err("missing dependency");
        }
        self.0.push(plugin);
        Ok(())
    }
    pub fn unload(&mut self, name: &str) -> bool {
        if self.0.iter().any(|p| p.requires.contains(&name)) {
            return false;
        }
        let n = self.0.len();
        self.0.retain(|p| p.name != name);
        self.0.len() != n
    }
    pub fn run(&self, phase: Phase, state: &mut T, dt: f64) {
        for p in &self.0 {
            if p.phase == phase {
                (p.update)(state, dt);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dependency_order() {
        assert!(Hierarchy::build([(1, Some(2)), (2, Some(1))]).is_err());
        assert!(Hierarchy::build([(1, Some(9))]).is_err());
        assert_eq!(
            Hierarchy::build([(1, Some(2)), (2, None), (3, Some(1))])
                .unwrap()
                .order,
            [(0, 1), (2, 0)]
        );
    }
    #[test]
    fn unload() {
        let mut s = Schedule::<usize>::default();
        let plugin = |name, requires| Plugin {
            name,
            requires,
            api: 1,
            phase: Phase::Fixed,
            update: |n, _| *n += 1,
        };
        assert!(s.install(plugin("child", &["base"])).is_err());
        s.install(plugin("base", &[])).unwrap();
        s.install(plugin("child", &["base"])).unwrap();
        let mut n = 0;
        s.run(Phase::Fixed, &mut n, 1.);
        assert!(!s.unload("base"));
        assert!(s.unload("child"));
        assert!(s.unload("base"));
        s.run(Phase::Fixed, &mut n, 1.);
        assert_eq!(n, 2);
    }
}
