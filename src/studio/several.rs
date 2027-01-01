//! Several layers chosen at once, and layers that are locked.
use super::*;

/// The layers chosen next to the one that is worked on. They count as long as that one stays.
#[derive(Default)]
pub struct With { to: u32, ids: Vec<u32> }

impl Studio {
    /// Every chosen layer, from the bottom up. Masks go with the layer they belong to.
    pub fn picks(&self) -> Vec<u32> {
        let s = &self.engine.state;
        let Some(now) = s.owner(s.active) else { return vec![] };
        let more = self.with.to == now && s.active == now;
        s.layers.iter().filter(|l| l.mask_of.is_none() && (l.id == now || more && self.with.ids.contains(&l.id))).map(|l| l.id).collect()
    }
    pub fn several(&self) -> bool { self.picks().len() > 1 }
    fn choose_all(&mut self, now: u32, ids: Vec<u32>) {
        if self.tracing { self.go(Tool::Brush); }
        self.settle_down();
        self.shape = None;
        self.engine.state.active = now;
        self.with = With { to: now, ids };
        if self.tool == Tool::Move { self.take_up(); }
    }
    /// Chooses one more layer, or lets go of it.
    pub fn pick_also(&mut self, id: u32) {
        let Some(id) = self.engine.state.owner(id) else { return };
        let mut all = self.picks();
        if let Some(i) = all.iter().position(|l| *l == id) {
            all.remove(i);
            let Some(&top) = all.last() else { return };
            let now = self.engine.state.active;
            self.choose_all(if all.contains(&now) { now } else { top }, all);
        } else { all.push(id); self.choose_all(id, all); }
    }
    /// Chooses everything from the layer worked on to another one.
    pub fn pick_through(&mut self, id: u32) {
        let s = &self.engine.state;
        let (Some(now), Some(id)) = (s.owner(s.active), s.owner(id)) else { return };
        let (a, b) = (s.index(now).unwrap(), s.index(id).unwrap());
        let all = s.layers[a.min(b)..=a.max(b)].iter().filter(|l| l.mask_of.is_none()).map(|l| l.id).collect();
        self.choose_all(now, all);
    }
    pub fn in_group(&self, group: u32) -> Vec<u32> { self.engine.state.layers.iter().filter(|l| l.mask_of.is_none() && l.group == Some(group)).map(|l| l.id).collect() }
    /// Chooses all of a group; with `also`, next to what is chosen already.
    pub fn pick_group(&mut self, group: u32, also: bool) {
        let mut ids = self.in_group(group);
        let Some(&top) = ids.last() else { return };
        let had = if also { self.picks() } else { vec![] };
        if also && ids.iter().all(|i| had.contains(i)) {
            let left: Vec<u32> = had.into_iter().filter(|i| !ids.contains(i)).collect();
            if let Some(&top) = left.last() { self.choose_all(top, left); }
            return;
        }
        let now = self.engine.state.active;
        let now = if ids.contains(&now) { now } else { top };
        ids.extend(had);
        self.choose_all(now, ids);
    }
    /// One new group around all chosen layers.
    pub fn group_chosen(&mut self) {
        let ids = self.picks();
        self.settle_down();
        let name = format!("{} {}", tr("Group"), self.engine.state.groups.len() + 1);
        self.engine.change("New layer group", |s| { s.group_all(&ids, name); });
    }

    // ---- locked layers ----

    pub fn held(&self, id: u32) -> bool { let s = &self.engine.state; s.owner(id).and_then(|i| s.index(i)).is_some_and(|i| s.layers[i].hold) }
    /// Is this layer locked? Then it says so.
    pub fn barred(&mut self, id: u32) -> bool { let b = self.held(id); if b { self.say(tr("This layer is locked. Click its lock to unlock it")); } b }
    /// The same for paint: on shapes or a sticker, a stroke goes to a new layer anyway.
    pub fn barred_paint(&mut self) -> bool { self.engine.state.layer().is_some_and(|l| matches!(l.kind, Kind::Paint)) && self.barred(self.engine.state.active) }
    /// Locks or unlocks a layer, and the others chosen with it.
    pub fn hold(&mut self, id: u32, on: bool) { let all = self.picks(); self.hold_all(if all.contains(&id) { all } else { vec![id] }, on); }
    pub fn hold_all(&mut self, ids: Vec<u32>, on: bool) {
        self.settle_down();
        self.engine.change(if on { "Lock layer" } else { "Unlock layer" }, |s| for id in ids { if let Some(l) = s.edit(id) && l.adjustment().is_none() { l.hold = on; } });
        if self.tool == Tool::Move { self.go(Tool::Brush); }
    }
}
