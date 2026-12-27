//! Where painted pixels live: squares of 128 x 128, all in one array texture on the graphics card.
//!
//! A tile never changes once a stroke is done. Painting makes a new tile and leaves the old one alone,
//! so undo is a matter of keeping the old one, and copies of a layer cost nothing.
//! Every finished tile is also read back and packed, a few at a time. That copy is what gets saved,
//! and it lets tiles that only undo still needs leave the graphics card.
use crate::gpu::{Gpu, RGBA};
use std::{cell::{Cell, RefCell}, collections::VecDeque, rc::Rc, sync::{Arc, atomic::{AtomicBool, Ordering}}};

pub const TILE: u32 = 128;
/// Bytes of one tile.
pub const BYTES: usize = (TILE * TILE * 4) as usize;
const PAGE: u32 = 2048;
const PER_PAGE: u32 = (PAGE / TILE) * (PAGE / TILE);
const NONE: u32 = u32::MAX;

type Free = Rc<RefCell<Vec<u32>>>;

pub struct Tile {
    slot: Cell<u32>,
    packed: RefCell<Option<Arc<[u8]>>>,
    free: Free,
}
pub type TileRef = Rc<Tile>;

impl Tile {
    pub fn packed(&self) -> Option<Arc<[u8]>> { self.packed.borrow().clone() }
    pub fn on_card(&self) -> bool { self.slot.get() != NONE }
    fn leave(&self) { let s = self.slot.replace(NONE); if s != NONE { self.free.borrow_mut().push(s); } }
}
impl Drop for Tile { fn drop(&mut self) { self.leave() } }

/// One square of a layer.
#[derive(Clone, Default)]
pub enum Cel {
    #[default]
    Empty,
    /// All of it one colour, without any memory of its own.
    Solid([u8; 4]),
    Full(TileRef),
}
impl Cel {
    pub fn same(&self, o: &Cel) -> bool {
        match (self, o) {
            (Cel::Empty, Cel::Empty) => true,
            (Cel::Solid(a), Cel::Solid(b)) => a == b,
            (Cel::Full(a), Cel::Full(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
    pub fn is_empty(&self) -> bool { matches!(self, Cel::Empty) || matches!(self, Cel::Solid([_, _, _, 0])) }
}

pub fn pack(px: &[u8]) -> Arc<[u8]> { lz4_flex::compress(px).into() }
pub fn unpack(b: &[u8], len: usize) -> Option<Vec<u8>> { lz4_flex::decompress(b, len).ok().filter(|v| v.len() == len) }

/// What a square of pixels comes to. Can be worked out on any core.
pub enum Look { Empty, Solid([u8; 4]), Packed(Arc<[u8]>) }
impl Look {
    pub fn of(px: &[u8]) -> Self {
        let first: [u8; 4] = px[..4].try_into().unwrap();
        if px.chunks_exact(4).all(|p| p[3] == 0) { Self::Empty } else if px.chunks_exact(4).all(|p| p == first) { Self::Solid(first) } else { Self::Packed(pack(px)) }
    }
}

struct Reading { tiles: Vec<TileRef>, buf: wgpu::Buffer, ready: Arc<AtomicBool>, done: usize }

pub struct Pool {
    gpu: Arc<Gpu>,
    tex: RefCell<wgpu::Texture>,
    view: RefCell<wgpu::TextureView>,
    pages: Cell<u32>,
    free: Free,
    to_read: RefCell<VecDeque<TileRef>>,
    reading: RefCell<VecDeque<Reading>>,
    /// Counts the tiles that came back from their packed form, since such a one has a new place.
    pub moves: Cell<u64>,
}

impl Pool {
    pub fn new(gpu: &Arc<Gpu>) -> Self {
        let tex = Self::make(gpu, 1);
        Self { view: RefCell::new(Self::look(&tex)), tex: RefCell::new(tex), gpu: gpu.clone(), pages: Cell::new(1), free: Rc::new(RefCell::new((0..PER_PAGE).rev().collect())), to_read: Default::default(), reading: Default::default(), moves: Cell::new(0) }
    }
    fn make(gpu: &Gpu, pages: u32) -> wgpu::Texture {
        use wgpu::TextureUsages as U;
        gpu.texture(PAGE, PAGE, pages, 1, 1, RGBA, U::TEXTURE_BINDING | U::COPY_SRC | U::COPY_DST)
    }
    fn look(t: &wgpu::Texture) -> wgpu::TextureView { t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() }) }

    pub fn view(&self) -> wgpu::TextureView { self.view.borrow().clone() }
    pub fn texture(&self) -> wgpu::Texture { self.tex.borrow().clone() }
    /// Bytes held on the graphics card, and how many tiles of them are in use.
    pub fn size(&self) -> (u64, u32) { let p = self.pages.get(); (p as u64 * (PAGE * PAGE * 4) as u64, p * PER_PAGE - self.free.borrow().len() as u32) }

    fn take(&self) -> u32 {
        if self.free.borrow().is_empty() { self.grow(1); }
        self.free.borrow_mut().pop().expect("the graphics card has no room for more tiles")
    }
    /// Room for many tiles at once, since every growth moves all that is there.
    pub fn reserve(&self, n: usize) { let have = self.free.borrow().len(); if n > have { self.grow((n - have).div_ceil(PER_PAGE as usize) as u32); } }
    fn grow(&self, least: u32) {
        let old = self.pages.get();
        let now = (old + (old / 2).clamp(1, 8).max(least)).min(self.gpu.max_layers);
        if now == old { return; }
        let new = Self::make(&self.gpu, now);
        let mut e = self.gpu.encoder();
        e.copy_texture_to_texture(self.tex.borrow().as_image_copy(), new.as_image_copy(), wgpu::Extent3d { width: PAGE, height: PAGE, depth_or_array_layers: old });
        self.gpu.submit(e);
        self.view.replace(Self::look(&new));
        self.tex.replace(new);
        self.pages.set(now);
        self.free.borrow_mut().extend((old * PER_PAGE..now * PER_PAGE).rev());
    }
    /// Gives memory back once most of it is empty: after a large picture was closed, for example.
    pub fn shrink(&self) {
        let pages = self.pages.get();
        let last = |f: &Vec<u32>| (0..pages).rev().take_while(|p| f.iter().filter(|s| **s / PER_PAGE == *p).count() as u32 == PER_PAGE).count() as u32;
        let empty = last(&self.free.borrow());
        let keep = (pages - empty).max(1);
        if keep + 2 >= pages { return; }
        let new = Self::make(&self.gpu, keep);
        let mut e = self.gpu.encoder();
        e.copy_texture_to_texture(self.tex.borrow().as_image_copy(), new.as_image_copy(), wgpu::Extent3d { width: PAGE, height: PAGE, depth_or_array_layers: keep });
        self.gpu.submit(e);
        self.view.replace(Self::look(&new));
        self.tex.replace(new);
        self.pages.set(keep);
        self.free.borrow_mut().retain(|s| *s < keep * PER_PAGE);
    }

    /// A new tile whose pixels are still undefined.
    pub fn fresh(&self) -> TileRef { Rc::new(Tile { slot: Cell::new(self.take()), packed: RefCell::new(None), free: self.free.clone() }) }
    /// A tile from its packed form. It goes to the graphics card when it is first needed.
    pub fn from_packed(&self, b: Arc<[u8]>) -> TileRef { Rc::new(Tile { slot: Cell::new(NONE), packed: RefCell::new(Some(b)), free: self.free.clone() }) }
    pub fn from_pixels(&self, px: &[u8]) -> Cel { self.from_look(Look::of(px)) }
    pub fn from_look(&self, l: Look) -> Cel { match l { Look::Empty => Cel::Empty, Look::Solid(c) => Cel::Solid(c), Look::Packed(b) => Cel::Full(self.from_packed(b)) } }

    /// The same for pixels that change again in a moment: straight to the card. The packed copy is made in quiet moments.
    pub fn from_new(&self, px: &[u8]) -> Cel {
        let first: [u8; 4] = px[..4].try_into().unwrap();
        if px.chunks_exact(4).all(|p| p == first) { return if first[3] == 0 { Cel::Empty } else { Cel::Solid(first) }; }
        let t = self.fresh();
        let (x, y, page) = Self::place(t.slot.get());
        self.gpu.write(&self.tex.borrow(), page, x, y, TILE, TILE, px);
        Cel::Full(t)
    }

    /// The place of a tile on the graphics card; brings it there first if it was put away.
    pub fn slot(&self, t: &Tile) -> u32 {
        if t.slot.get() == NONE {
            let px = t.packed.borrow().as_ref().and_then(|b| unpack(b, BYTES)).unwrap_or_else(|| vec![0; BYTES]);
            let s = self.take();
            let (x, y, page) = Self::place(s);
            self.gpu.write(&self.tex.borrow(), page, x, y, TILE, TILE, &px);
            t.slot.set(s);
            self.moves.set(self.moves.get() + 1);
        }
        t.slot.get()
    }
    pub fn place(slot: u32) -> (u32, u32, u32) {
        let c = slot % PER_PAGE;
        (c % (PAGE / TILE) * TILE, c / (PAGE / TILE) * TILE, slot / PER_PAGE)
    }

    /// The two numbers a shader knows a tile by.
    pub fn code(&self, c: &Cel) -> [u32; 2] {
        match c {
            Cel::Empty => [0, 0],
            Cel::Solid(v) => [1, u32::from_le_bytes(*v)],
            Cel::Full(t) => [2, self.slot(t)],
        }
    }

    /// Asks for a packed copy of a finished tile.
    pub fn keep(&self, t: &TileRef) { if t.packed.borrow().is_none() { self.to_read.borrow_mut().push_back(t.clone()); } }
    pub fn busy(&self) -> bool { !self.to_read.borrow().is_empty() || !self.reading.borrow().is_empty() }

    /// Carries the reading on by a small step. With `all`, waits until every tile has its copy.
    pub fn step(&self, all: bool) {
        loop {
            while self.reading.borrow().len() < 2 && !self.to_read.borrow().is_empty() { self.start(); }
            if self.reading.borrow().is_empty() { return; }
            let _ = self.gpu.device.poll(if all { wgpu::PollType::wait_indefinitely() } else { wgpu::PollType::Poll });
            let mut left = if all { usize::MAX } else { 12 };
            let mut r = self.reading.borrow_mut();
            while let Some(first) = r.front_mut() {
                if !first.ready.load(Ordering::Acquire) || left == 0 { break; }
                if let Ok(data) = first.buf.get_mapped_range(..) {
                    while first.done < first.tiles.len() && left > 0 {
                        let i = first.done;
                        first.tiles[i].packed.replace(Some(pack(&data[i * BYTES..(i + 1) * BYTES])));
                        first.done += 1;
                        left -= 1;
                    }
                } else { first.done = first.tiles.len(); }
                if first.done == first.tiles.len() { r.pop_front(); }
            }
            if !all || (r.is_empty() && self.to_read.borrow().is_empty()) { return; }
        }
    }
    fn start(&self) {
        // One that nobody else holds any more was undone or painted over: no need to read it.
        let mut tiles = Vec::new();
        while tiles.len() < 64 {
            let Some(t) = self.to_read.borrow_mut().pop_front() else { break };
            if Rc::strong_count(&t) > 1 && t.packed.borrow().is_none() && t.on_card() { tiles.push(t); }
        }
        if tiles.is_empty() { return; }
        let buf = self.gpu.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (tiles.len() * BYTES) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut e = self.gpu.encoder();
        for (i, t) in tiles.iter().enumerate() {
            let (x, y, z) = Self::place(t.slot.get());
            e.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo { texture: &self.tex.borrow(), mip_level: 0, origin: wgpu::Origin3d { x, y, z }, aspect: wgpu::TextureAspect::All },
                wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: (i * BYTES) as u64, bytes_per_row: Some(TILE * 4), rows_per_image: None } },
                wgpu::Extent3d { width: TILE, height: TILE, depth_or_array_layers: 1 },
            );
        }
        self.gpu.submit(e);
        let ready = Arc::new(AtomicBool::new(false));
        let r = ready.clone();
        buf.map_async(wgpu::MapMode::Read, .., move |x| if x.is_ok() { r.store(true, Ordering::Release) });
        self.reading.borrow_mut().push_back(Reading { tiles, buf, ready, done: 0 });
    }

    /// Takes a tile off the graphics card, if its packed copy exists.
    pub fn put_away(&self, t: &Tile) -> bool {
        if t.packed.borrow().is_some() { t.leave(); true } else { false }
    }

    /// The pixels of a square, straight from the packed copy where there is one.
    pub fn pixels(&self, c: &Cel) -> Vec<u8> {
        match c {
            Cel::Empty => vec![0; BYTES],
            Cel::Solid(v) => v.repeat(BYTES / 4),
            Cel::Full(t) => {
                if let Some(b) = t.packed() { return unpack(&b, BYTES).unwrap_or_else(|| vec![0; BYTES]); }
                let (x, y, z) = Self::place(self.slot(t));
                self.gpu.read(&self.tex.borrow(), 0, z, x, y, TILE, TILE)
            }
        }
    }
}
