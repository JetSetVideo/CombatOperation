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
    /// Switch position (ignored for other kinds).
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
        };
        Self { id, kind, links, aabb, conductivity: 1.0, hp, alive: true, closed: true, shorted: false, wet: false, powered: false }
    }
    fn conducts(&self) -> bool {
        self.alive && !self.shorted && self.conductivity >= MIN_CONDUCTIVITY && (self.kind != PowerKind::Switch || self.closed)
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
            for l in self.nodes[i].links.clone() {
                if let Some(&j) = self.index.get(&l) {
                    if i != j && !self.adj[i].contains(&j) {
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

    fn flood(&self) -> Vec<bool> {
        let n = self.nodes.len();
        let mut on = vec![false; n];
        let mut q = VecDeque::new();
        for i in 0..n {
            if self.nodes[i].kind == PowerKind::Generator && self.nodes[i].conducts() {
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
                if on[j] {
                    continue;
                }
                let receives = if nj.kind.passes() { nj.conducts() } else { nj.alive };
                if receives {
                    on[j] = true;
                    q.push_back(j);
                }
            }
        }
        // Mains: sinks never wired to a generator stay on while alive.
        for i in 0..n {
            let nd = &self.nodes[i];
            if !self.wired[i] && !nd.kind.passes() && nd.alive {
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
