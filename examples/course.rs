//! Runs the course without a window and takes pictures of it: `course <folder> [vi] [what…]`.
//! what: home, tools, game, practice, past, or lesson:step:time[:good|poor|learner[:next]].
use egui::{Pos2, Rect, vec2};
use glam::Vec2;
use smock::{course::{Class, drills::PAGE, front::Page, geo::Rng, judge::Aim, plan::{Step, plan}, room::{Phase, Run}, sim, solid::Need}, gpu::Gpu, i18n, ui::theme};
use std::sync::Arc;

struct Lab { gpu: Arc<Gpu>, ctx: egui::Context, paint: egui_wgpu::Renderer, t: f64, size: [u32; 2], k: f32, c: Class }
impl Lab {
    fn frame(&mut self, dt: f64, shot: Option<&str>) {
        self.t += dt;
        let mut raw = egui::RawInput { time: Some(self.t), screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(self.size[0] as f32 / self.k, self.size[1] as f32 / self.k))), focused: true, ..Default::default() };
        raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(self.k);
        self.ctx.set_pixels_per_point(self.k);
        let c = &mut self.c;
        let mut out = self.ctx.run_ui(raw, |ui| { let r = ui.max_rect(); c.show(ui, r) });
        for (id, d) in &out.textures_delta.set { for d in d { self.paint.update_texture(&self.gpu.device, &self.gpu.queue, *id, d); } }
        if let Some(f) = shot {
            use wgpu::*;
            let jobs = self.ctx.tessellate(out.shapes, out.pixels_per_point);
            let s = egui_wgpu::ScreenDescriptor { size_in_pixels: self.size, pixels_per_point: self.k };
            let g = &self.gpu; let [w, h] = self.size;
            let tex = g.texture(w, h, 1, 1, 1, TextureFormat::Rgba8Unorm, TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC);
            let v = tex.create_view(&Default::default());
            let mut e = g.device.create_command_encoder(&Default::default());
            let more = self.paint.update_buffers(&g.device, &g.queue, &mut e, &jobs, &s);
            { let mut p = e.begin_render_pass(&RenderPassDescriptor { color_attachments: &[Some(RenderPassColorAttachment { view: &v, depth_slice: None, resolve_target: None, ops: Operations { load: LoadOp::Clear(Color::BLACK), store: StoreOp::Store } })], ..Default::default() }).forget_lifetime(); self.paint.render(&mut p, &jobs, &s); }
            let row = (w * 4).next_multiple_of(256);
            let b = g.device.create_buffer(&BufferDescriptor { label: None, size: (row * h) as u64, usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ, mapped_at_creation: false });
            e.copy_texture_to_buffer(tex.as_image_copy(), TexelCopyBufferInfo { buffer: &b, layout: TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } }, tex.size());
            g.queue.submit(more.into_iter().chain([e.finish()]));
            b.slice(..).map_async(MapMode::Read, |_| {});
            g.device.poll(PollType::wait_indefinitely()).unwrap();
            let d = b.slice(..).get_mapped_range(); let d = d.as_ref().map(|d| d.to_vec()).unwrap_or_default();
            let px: Vec<u8> = (0..h).flat_map(|y| d[(y * row) as usize..(y * row + w * 4) as usize].to_vec()).collect();
            std::fs::write(f, smock::io::png(w, h, &px, false)).unwrap();
        }
        for id in &out.textures_delta.free { self.paint.free_texture(id); }
        out.textures_delta.clear();
    }
    fn run(&mut self) -> &mut Run { self.c.run.as_mut().unwrap() }
    /// Draws what the page asks for, through the same door as a real pen.
    fn draw(&mut self, hand: sim::Hand, r: &mut Rng) {
        if let Some(t) = self.run().page.task.clone() {
            use smock::course::tone;
            let n = t.pal.len() as u8; let poor = hand.speed < 500.0; let off = if poor { 26.0 } else { hand.miss * 0.5 };
            let rows = tone::rows(&t, 30.0, off, &|w| if poor { if n > 5 { (w + 3) % n + 1 } else { n + 1 - w } } else { w }, r);
            let e = self.run().easel.as_mut().unwrap(); e.wide = 30.0; let patch = !t.pick && t.answer.is_none(); let mut seen = vec![];
            for (kind, c, w) in rows {
                if patch { let i = w[0].y as usize * tone::W + w[0].x as usize; let e = self.run().easel.as_ref().unwrap(); if e.sheet.px[i][3] > 0 && seen.contains(&t.area[i]) { continue; } seen.push(t.area[i]); }
                let e = self.run().easel.as_mut().unwrap(); e.own = c; e.col = if t.mix { 0 } else { t.pal.iter().position(|p| *p == c).unwrap() }; e.tool = if patch { tone::FILL } else { kind }; self.trace(&w);
            }
            if t.soft && !poor { for mut w in tone::borders(&t) { for _ in 0..3 { let e = self.run().easel.as_mut().unwrap(); e.tool = tone::BLEND; e.wide = 50.0; self.trace(&w); w.reverse(); } } }
            return;
        }
        let ways: Vec<Vec<Vec2>> = { let run = self.run(); match &run.page.form {
            Some(f) => { let through = matches!(run.is(), Step::Drill { with, .. } if with.on("through")); let over = run.page.aims.is_empty() && matches!(run.is(), Step::Drill { with, .. } if with.text("help", "none") == "over"); smock::course::drills::order(f).into_iter().filter(|i| f.parts[*i].need == Need::Must || through && f.parts[*i].need == Need::Behind).map(|i| f.parts[i].line.points().into_iter().map(|p| p + if over { Vec2::ZERO } else { f.to }).collect()).collect() }
            None => run.page.aims.iter().map(|a| match a { Aim::Round(e, _) | Aim::Wheel(e) => e.arc(0.3, 12.9), a => a.points() }).collect() } };
        let kinds: Vec<u8> = self.run().page.aims.iter().map(|a| if let Aim::Weight(_, _, k) = a { *k } else { 9 }).collect();
        for (wi, w) in ways.into_iter().enumerate() { let mut s = hand.draw(&if w.len() == 1 { vec![w[0], w[0] + Vec2::splat(0.5)] } else { w }, r);
            if let Some(k) = kinds.get(wi).filter(|k| **k < 9) && hand.speed > 500.0 { let n = s.dots.len() as f32; for (i, d) in s.dots.iter_mut().enumerate() { let u = i as f32 / n; d.k = match k { 0 => 0.1 + 0.7 * u, 1 => 0.8 - 0.7 * u, 2 => 0.1 + 0.7 * (u * 3.14).sin(), _ => 0.18 }; } }
            let rect = self.run().rect; let k = rect.width() / PAGE.x; let to = |p: Vec2| rect.min + vec2(p.x, p.y) * k;
            let t0 = self.t; let c = &mut self.c; assert!(c.over(to(s.dots[0].p)) || !rect.contains(to(s.dots[0].p)));
            c.press(to(s.dots[0].p), 0, s.dots[0].k, false, t0); for d in &s.dots[1..] { c.moved(to(d.p), d.k, t0 + d.t as f64); } c.release(); if std::env::var_os("SMOCK_DEBUG").is_some() { println!("stroke {wi} at {:?}: {} kept, long {}", s.dots[0].p, self.run().strokes.len(), s.long()); } self.frame(0.05, None); }
    }
}
impl Lab {
    fn trace(&mut self, w: &[Vec2]) { let rect = self.run().rect; let k = rect.width() / PAGE.x; let to = |p: Vec2| rect.min + vec2(p.x, p.y) * k; let t = self.t; self.c.press(to(w[0]), 0, 0.5, false, t); for (i, p) in w[1..].iter().enumerate() { self.c.moved(to(*p), 0.5, t + i as f64 * 0.01); } self.c.release(); }
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let dir = a[0].clone(); std::fs::create_dir_all(&dir).unwrap();
    let vi = a.iter().any(|a| a == "vi"); i18n::set(if vi { i18n::Lang::Vi } else { i18n::Lang::En });
    let gpu = Gpu::headless(); let ctx = egui::Context::default(); theme::setup(&ctx, !a.iter().any(|a| a == "light"));
    ctx.options_mut(|o| o.max_passes = std::num::NonZeroUsize::new(1).unwrap());
    let paint = egui_wgpu::Renderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm, egui_wgpu::RendererOptions { dithering: false, ..Default::default() });
    let mut c = Class::open(std::path::PathBuf::from(&dir).join("data")); c.store.quiet = true;
    let mut l = Lab { gpu, ctx, paint, t: 1.0, size: if a.iter().any(|a| a == "small") { [820, 516] } else if a.iter().any(|a| a == "tall") { [1360, 6400] } else { [1360, 806] }, k: 1.0, c };
    l.frame(0.1, None);
    for w in a.iter().skip(1).filter(|w| !["vi", "light", "small", "tall"].contains(&w.as_str())) {
        let p: Vec<&str> = w.split(':').collect(); let name = format!("{dir}/{}.png", w.replace(':', "-"));
        match p[0] { "home" => l.c.page = Page::Path, "practice" => l.c.page = Page::Practice, "past" => l.c.page = Page::Past, _ => {} }
        if ["home", "tools", "game", "practice", "past"].contains(&p[0]) {
            if ["home", "tools", "game"].contains(&p[0]) {
                l.c.page = Page::Path;
                l.c.track = match p[0] { "tools" => smock::course::plan::Track::Tools, "game" => smock::course::plan::Track::Game, _ => smock::course::plan::Track::Fundamentals };
            }
            l.c.run = None; for _ in 0..40 { l.frame(0.05, None); } l.frame(0.05, Some(&name)); continue; }
        if p[0] == "walk" { walk(&mut l, p.get(1).map(|s| s.parse().unwrap())); continue; }
        let i = plan().lessons.iter().position(|l| l.id == p[0]).expect("lesson");
        let step: usize = p[1].parse().unwrap(); let t: f64 = p.get(2).map_or(3.0, |t| t.parse().unwrap());
        // Without the warming up, so that steps count as in the text.
        l.c.store.p = Default::default(); l.c.store.p.width = 5.0; let mut r = Run::lesson(i, &l.c.store); let lead = r.count() - plan().lessons[i].steps.len(); r = r.seeded(7 + step as u64, &l.c.store); r.go(step + lead, &l.c.store); l.c.run = Some(r);
        for _ in 0..4 { l.frame(0.03, None); }
        if let Some(h) = p.get(3) {
            let hand = match *h { "poor" => sim::Hand { miss: 34.0, ..sim::POOR }, "learner" => sim::LEARNER, _ => sim::SURE };
            if l.run().phase == Phase::Show { let mut r = l.c.run.take().unwrap(); r.next(&mut l.c.store); l.c.run = Some(r); }
            l.draw(hand, &mut Rng::new(3 + step as u64));
            if p.get(4).is_none() { for _ in 0..20 { l.frame(0.05, None); } if l.run().phase != Phase::Done { let mut r = l.c.run.take().unwrap(); while r.phase != Phase::Done { r.next(&mut l.c.store); } l.c.run = Some(r); } }
        }
        let n = (t / 0.05) as usize; let t0 = std::time::Instant::now(); for _ in 0..n { l.frame(0.05, None); } if std::env::var_os("SMOCK_TIME").is_some() { println!("{w}: {:.1} ms a picture", t0.elapsed().as_secs_f64() * 1000.0 / n.max(1) as f64); }
        l.frame(0.05, Some(&name));
    }
}
/// Goes through every lesson from beginning to end with several hands. Fails if one gets stuck.
fn walk(l: &mut Lab, only: Option<usize>) {
    let mut r = Rng::new(77);
    let mut slow = 0.0f64;
    for (i, le) in plan().lessons.iter().enumerate() { if only.is_some_and(|o| o != i) { continue; } for (hn, h) in [("sure", sim::SURE), ("learner", sim::LEARNER), ("poor", sim::Hand { miss: 34.0, ..sim::POOR })] {
        l.c.run = Some(Run::lesson(i, &l.c.store)); let mut tally = [0; 3]; let mut n = 0; let mut unread = 0;
        while l.c.run.is_some() { n += 1; if n >= 400 { let m = l.run(); panic!("stuck in {} at {} {:?} strokes {} ready {} parts {:?}", le.id, m.step, m.phase, m.strokes.len(), m.ready(), m.page.form.as_ref().map(|f| f.parts.iter().map(|p| (p.need, p.line.points().len(), p.line.points()[0])).collect::<Vec<_>>())); }
            let t = std::time::Instant::now(); l.frame(0.05, None); if t.elapsed().as_secs_f64() > slow { slow = t.elapsed().as_secs_f64(); if slow > 0.05 { println!("   {} ms in {} {:?}", (slow * 1000.0) as u32, le.id, l.c.run.as_ref().map(|r| (r.step, r.phase))); } }
            if l.c.run.is_none() { break; }
            let me = l.run(); let (phase, step) = (me.phase, me.is().clone());
            if let (Step::Drill { .. }, Phase::Draw) = (&step, phase) && me.strokes.is_empty() && !me.ready() && me.rect.is_finite() { l.draw(h, &mut r); }
            if let (Step::Free { .. }, Phase::Draw) = (&step, phase) { for _ in 0..3 { let (rc, t) = (l.run().rect, l.t); let q = |r: &mut Rng| rc.min + vec2(rc.width() * r.unit(), rc.height() * r.unit()); let (a, b) = (q(&mut r), q(&mut r)); l.c.press(a, 0, 0.5, false, t); for j in 0..20 { l.c.moved(a.lerp(b, j as f32 / 19.0), 0.5, t + j as f64 * 0.01); } l.c.release(); } }
            if l.c.run.is_some() { let was = l.run().phase; l.c.key(smock::course::Act::Next); if let Some(m) = &l.c.run { if was != Phase::Done && m.phase == Phase::Done && let Some(v) = &m.verdict { tally[v.level as usize] += 1; if v.fault == Some(smock::course::judge::Fault::Unread) { unread += 1; } if hn == "sure" && v.level as usize != 2 { if std::env::var_os("SMOCK_DEBUG").is_some() { println!("{:?} strokes {} aims {:?}", m.looks, m.strokes.len(), m.page.aims.iter().map(|a| a.points()[0]).collect::<Vec<_>>()); } println!("   {} step {}: sure hand got {:?} {:?} {}/{} miss {:.2}", le.id, m.step, v.level, v.fault, v.good, v.all, v.miss); } } } }
            if let Some(m) = &l.c.run && m.id != i { break; }
        }
        println!("{:>12} {hn:>8}: off {} near {} good {} (unread {unread}, {n} turns)", le.id, tally[0], tally[1], tally[2]);
    } }
    println!("slowest picture {:.1} ms", slow * 1000.0);
}
