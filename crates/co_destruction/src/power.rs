//! Electrical network: generators feed cables, switches, lamps and alarms.
//!
//! Nodes mirror `co_world::InteractiveDef` (id + links) without depending on
//! co_world. Links are treated as UNDIRECTED wires (map data may list them in
//! either direction). Power flows from every live, non-shorted generator through
//! conducting nodes: a node conducts when it is alive, not shorted, its
//! conductivity >= `MIN_CONDUCTIVITY`, and (switches) it is closed. Sinks
//! (Lamp, Alarm, Other) receive power but never pass it on.
//!
//! A sink with NO path to any generator node at all is on "mains" (always
//! powered while alive): map lights without power topology keep working.
//! Water touching a live cable or switch shorts it: the node blows (stays
//! non-conducting) and everything downstream goes dark.
//!
//! Wave 8 (S1): a `Breaker` (fuse box, wall switch, siren cut-off) is no part of the wire. Its `links` are what it
//! COMMANDS: while it is open or shot, those nodes are dead, on a generator or on the mains. A hand may also open any
//! other node (`closed`): stop a generator, silence an alarm.
use co_core::Aabb;
use std::collections::{HashMap, VecDeque};

pub const MIN_CONDUCTIVITY: f32 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PowerKind {
    Generator,
    Cable,
    Switch,
    Lamp,
    Alarm,
    Other,
    /// Commands its `links`, carries nothing (wave 8).
    Breaker,
}

impl PowerKind {
    pub fn passes(self) -> bool {
        matches!(self, PowerKind::Generator | PowerKind::Cable | PowerKind::Switch)
    }
}

#[derive(Clone, Debug)]
pub struct PowerNode {
    pub id: u32,
    pub kind: PowerKind,
    pub links: Vec<u32>,
    pub aabb: Aabb,
    /// 0..1 (copper core ~1, steel 1, rubber 0).
    pub conductivity: f32,
    pub hp: f32,
    pub alive: bool,
    /// Position of its switch. Everything is closed until a hand opens it.
    pub closed: bool,
    pub shorted: bool,
    pub wet: bool,
    pub powered: bool,
}

impl PowerNode {
    pub fn new(id: u32, kind: PowerKind, aabb: Aabb, links: Vec<u32>) -> Self {
        let hp = match kind {
            PowerKind::Generator => 900.0,
            PowerKind::Cable => 150.0,
            PowerKind::Switch => 120.0,
            PowerKind::Lamp => 60.0,
            PowerKind::Alarm => 150.0,
            PowerKind::Other => 200.0,
            PowerKind::Breaker => 120.0,
        };
        Self { id, kind, links, aabb, conductivity: 1.0, hp, alive: true, closed: true, shorted: false, wet: false, powered: false }
    }
    fn conducts(&self) -> bool {
        self.alive && !self.shorted && self.conductivity >= MIN_CONDUCTIVITY && self.closed
    }
}

/// What changed during `recompute`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PowerChanges {
    /// (node id, now powered)
    pub toggled: Vec<(u32, bool)>,
    /// Nodes that just shorted (spark position = aabb centre).
    pub shorted: Vec<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct PowerGraph {
    pub nodes: Vec<PowerNode>,
    index: HashMap<u32, usize>,
    /// Undirected adjacency (node index lists), rebuilt on `add`.
    adj: Vec<Vec<usize>>,
    /// Per node: is any generator reachable through the raw wiring (ignoring state)?
    wired: Vec<bool>,
}

impl PowerGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, n: PowerNode) {
        self.index.insert(n.id, self.nodes.len());
        self.nodes.push(n);
        self.rebuild_adjacency();
    }

    fn rebuild_adjacency(&mut self) {
        let n = self.nodes.len();
        self.adj = vec![Vec::new(); n];
        for i in 0..n {
            if self.nodes[i].kind == PowerKind::Breaker {
                continue;
            }
            for l in self.nodes[i].links.clone() {
                if let Some(&j) = self.index.get(&l) {
                    if i != j && self.nodes[j].kind != PowerKind::Breaker && !self.adj[i].contains(&j) {
                        self.adj[i].push(j);
                        self.adj[j].push(i);
                    }
                }
            }
        }
        // Raw wiring reachability from generators (ignores alive/switch/short).
        self.wired = vec![false; n];
        let mut q: VecDeque<usize> = (0..n).filter(|&i| self.nodes[i].kind == PowerKind::Generator).collect();
        for &i in &q {
            self.wired[i] = true;
        }
        while let Some(i) = q.pop_front() {
            if !self.nodes[i].kind.passes() {
                continue;
            }
            for &j in &self.adj[i] {
                if !self.wired[j] {
                    self.wired[j] = true;
                    q.push_back(j);
                }
            }
        }
    }

    pub fn get(&self, id: u32) -> Option<&PowerNode> {
        self.index.get(&id).map(|&i| &self.nodes[i])
    }
    pub fn get_mut(&mut self, id: u32) -> Option<&mut PowerNode> {
        self.index.get(&id).copied().map(move |i| &mut self.nodes[i])
    }
    pub fn is_powered(&self, id: u32) -> bool {
        self.get(id).is_some_and(|n| n.powered)
    }
    pub fn set_switch(&mut self, id: u32, closed: bool) {
        if let Some(n) = self.get_mut(id) {
            n.closed = closed;
        }
    }
    /// Destroy a node (cable cut, generator wrecked, lamp shot).
    pub fn cut(&mut self, id: u32) {
        if let Some(n) = self.get_mut(id) {
            n.alive = false;
            n.hp = 0.0;
        }
    }
    /// Damage a node; returns true when this damage destroyed it.
    pub fn damage(&mut self, id: u32, dmg: f32) -> bool {
        if let Some(n) = self.get_mut(id) {
            if n.alive {
                n.hp -= dmg;
                if n.hp <= 0.0 {
                    n.alive = false;
                    n.hp = 0.0;
                    return true;
                }
            }
        }
        false
    }
    pub fn set_wet(&mut self, id: u32, wet: bool) {
        if let Some(n) = self.get_mut(id) {
            n.wet = wet;
        }
    }

    /// Nodes an open or shot breaker keeps dead.
    fn barred(&self) -> Vec<bool> {
        let mut bar = vec![false; self.nodes.len()];
        for b in self.nodes.iter().filter(|b| b.kind == PowerKind::Breaker && !(b.alive && b.closed)) {
            for j in b.links.iter().filter_map(|l| self.index.get(l)) {
                bar[*j] = true;
            }
        }
        bar
    }

    fn flood(&self) -> Vec<bool> {
        let n = self.nodes.len();
        let bar = self.barred();
        let mut on = vec![false; n];
        let mut q = VecDeque::new();
        for i in 0..n {
            if self.nodes[i].kind == PowerKind::Generator && self.nodes[i].conducts() && !bar[i] {
                on[i] = true;
                q.push_back(i);
            }
        }
        while let Some(i) = q.pop_front() {
            if !self.nodes[i].kind.passes() {
                continue;
            }
            for &j in &self.adj[i] {
                let nj = &self.nodes[j];
                if on[j] || bar[j] {
                    continue;
                }
                let receives = if nj.kind.passes() { nj.conducts() } else { nj.alive && nj.closed };
                if receives {
                    on[j] = true;
                    q.push_back(j);
                }
            }
        }
        // Mains: sinks never wired to a generator stay on while alive.
        for i in 0..n {
            let nd = &self.nodes[i];
            if !self.wired[i] && !nd.kind.passes() && nd.alive && nd.closed && !bar[i] {
                on[i] = true;
            }
        }
        on
    }

    /// Recompute who is powered. Live wet cables/switches short first.
    pub fn recompute(&mut self) -> PowerChanges {
        let mut ch = PowerChanges::default();
        let on = self.flood();
        let mut any_short = false;
        for (i, nd) in self.nodes.iter_mut().enumerate() {
            if on[i] && nd.wet && matches!(nd.kind, PowerKind::Cable | PowerKind::Switch) && !nd.shorted {
                nd.shorted = true;
                any_short = true;
                ch.shorted.push(nd.id);
            }
        }
        let on = if any_short { self.flood() } else { on };
        for (i, nd) in self.nodes.iter_mut().enumerate() {
            if nd.powered != on[i] {
                nd.powered = on[i];
                ch.toggled.push((nd.id, on[i]));
            }
        }
        ch
    }

    pub fn powered_count(&self, kind: PowerKind) -> usize {
        self.nodes.iter().filter(|n| n.kind == kind && n.powered).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use co_core::Vec3;

    /// 1 generator - 2 switch - 3 lamp, 4 alarm; 5 a lamp on the mains; 6 fuse box over 3 4 5; 7 wall switch over 5.
    fn house() -> PowerGraph {
        let b = Aabb::from_center_half(Vec3::ZERO, Vec3::splat(0.1));
        let mut g = PowerGraph::new();
        use PowerKind::*;
        for (id, k, l) in [(1, Generator, vec![2, 4]), (2, Switch, vec![3]), (3, Lamp, vec![]), (4, Alarm, vec![]), (5, Lamp, vec![]), (6, Breaker, vec![3, 4, 5]), (7, Breaker, vec![5])] {
            g.add(PowerNode::new(id, k, b, l));
        }
        g.recompute();
        g
    }
    fn lit(g: &mut PowerGraph) -> [bool; 3] {
        g.recompute();
        [3, 4, 5].map(|i| g.is_powered(i))
    }

    #[test]
    fn a_breaker_commands_and_carries_nothing() {
        let mut g = house();
        assert_eq!(lit(&mut g), [true; 3], "a breaker that is closed changes nothing, lamp 5 stays on the mains");
        g.set_switch(6, false);
        assert_eq!(lit(&mut g), [false; 3]);
        g.set_switch(6, true);
        g.set_switch(7, false);
        assert_eq!(lit(&mut g), [true, true, false]);
        g.set_switch(6, false);
        g.set_switch(6, true);
        assert_eq!(lit(&mut g), [true, true, false], "the wall switch stays where the hand left it");
        g.cut(6);
        assert_eq!(lit(&mut g), [false; 3], "a shot fuse box is dark for good");
    }

    #[test]
    fn a_hand_may_stop_a_generator_and_silence_an_alarm() {
        let mut g = house();
        g.set_switch(4, false);
        assert_eq!(lit(&mut g), [true, false, true]);
        g.set_switch(4, true);
        g.set_switch(1, false);
        assert_eq!(lit(&mut g), [false, false, true]);
        g.set_switch(1, true);
        assert_eq!(lit(&mut g), [true; 3]);
    }
}
