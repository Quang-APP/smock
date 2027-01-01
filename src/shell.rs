//! The window: brings pen, mouse and keys in and pictures out. Draws only when something changed.
use crate::{brand, gpu::Gpu, studio::{Next, Studio, Tool, Want, hand::{Button, Mods}, settings::Settings}, ui::{self, Copied, Shelf, Win, theme}, view::{Colors, SheetView, SpaceView}};
use glam::{Vec2, vec2};
use std::{path::PathBuf, sync::Arc, time::{Duration, Instant}};
use winit::{
    application::ApplicationHandler,
    cursor::{Cursor, CursorIcon},
    data_transfer::{DataTransferId, DataTransferSendBuilder, TypeHint},
    dpi::{LogicalSize, PhysicalPosition, PhysicalSize},
    event::{ButtonSource, ElementState, Force, Ime, KeyEvent, MouseButton, MouseScrollDelta, PointerKind, PointerSource, TabletToolButton, TabletToolKind, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, DndAction, EventLoop},
    keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey},
    raw_window_handle as rwh,
    window::{ImeCapabilities, ImeEnableRequest, ImeRequest, ImeRequestData, ResizeDirection, Window, WindowAttributes, WindowId},
};

pub fn run(open: Option<PathBuf>) -> Result<(), String> {
    let l = EventLoop::new().map_err(|e| e.to_string())?;
    l.run_app(Box::new(Boot { app: None, open, start: Instant::now() })).map_err(|e| e.to_string())
}

struct Boot { app: Option<App>, open: Option<PathBuf>, start: Instant }

struct App {
    // Drop renderer and swapchain before the Studio's GPU, and the real
    // window only after all GPU/window-owned resources.
    paint: egui_wgpu::Renderer,
    surface: wgpu::Surface<'static>,
    conf: wgpu::SurfaceConfiguration,
    st: Studio,
    ctx: egui::Context,
    jobs: Vec<egui::ClippedPrimitive>,
    screen: egui_wgpu::ScreenDescriptor,
    input: egui::RawInput,
    bar: Win,
    shelf: Shelf,
    start: Instant,
    mods: ModifiersState,
    at: Vec2,
    /// The interface has to be made anew before the next picture.
    fresh: bool,
    again: Option<Instant>,
    /// A press on the picture is under way.
    painting: Option<Btn>,
    pressed: Vec<Btn>,
    cursor: (Option<CursorIcon>, bool),
    ime: bool,
    drag: Option<(DataTransferId, Vec2, bool)>,
    paste: Option<Paste>,
    shown: bool,
    clock: Clock,
    round: bool,
    look: (bool, bool),
    saved: Settings,
    saved_at: Instant,
    settings_failed: bool,
    stats: Option<Stats>,
    pen_trace: bool,
    /// Where the hand dragged something to since the last picture. A mouse reports far more often than the screen can show.
    dragged: Option<(Vec2, f32, f64)>,
    win: Arc<dyn Window>,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Btn { Mouse(u8), Pen(u8) }
/// A tablet proximity loss must not release an unrelated mouse drag.
fn lost_pen_buttons(painting: Option<Btn>, pressed: &[Btn]) -> [Option<(Btn, Button)>; 3] {
    [(Btn::Pen(0), Button::Main), (Btn::Pen(1), Button::Side(0)), (Btn::Pen(2), Button::Side(1))]
        .map(|(b, button)| (painting == Some(b) || pressed.contains(&b)).then_some((b, button)))
}
#[derive(Clone, Copy, PartialEq)]
enum Paste { Text, Picture, Files }

/// Measuring for the tests: SMOCK_STATS=file.
struct Stats { file: PathBuf, first: Option<Duration>, frames: u32, touch: Option<Instant>, delays: Vec<f32>, work: Vec<f32>, kinds: std::collections::BTreeMap<&'static str, Vec<[f32; 2]>>, last: (Option<Instant>, f32, &'static str), slow: std::collections::BTreeMap<String, f32> }
/// Milliseconds of processor time that this thread took so far.
fn spent() -> f32 {
    #[cfg(target_os = "linux")]
    { let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 }; unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t); } (t.tv_sec as f64 * 1e3 + t.tv_nsec as f64 / 1e6) as f32 }
    #[cfg(not(target_os = "linux"))]
    { 0.0 }
}

impl ApplicationHandler for Boot {
    fn can_create_surfaces(&mut self, el: &dyn ActiveEventLoop) {
        if self.app.is_some() { return; }
        match App::new(el, self.start) {
            Ok(mut a) => { if let Some(p) = self.open.take() { a.st.open(&p); } self.app = Some(a); }
            Err(e) => { eprintln!("{}: {e}", brand::NAME); complain(&e); el.exit(); }
        }
    }
    fn proxy_wake_up(&mut self, _: &dyn ActiveEventLoop) { if let Some(a) = &mut self.app { a.st.tick(); if std::mem::take(&mut a.st.stir) || !a.st.jobs.is_empty() { a.touch(); } if std::mem::take(&mut a.st.link.raise) { a.win.set_minimized(false); a.win.focus_window(); if !a.win.has_focus() { a.win.request_user_attention(Some(winit::window::UserAttentionType::Informational)); } } } }
    fn window_event(&mut self, el: &dyn ActiveEventLoop, _: WindowId, e: WindowEvent) {
        let Some(a) = &mut self.app else { return };
        let what = a.stats.is_some().then(|| match &e {
            WindowEvent::RedrawRequested => "a picture".into(), WindowEvent::KeyboardInput { event, .. } => format!("key {:?}", event.logical_key),
            WindowEvent::PointerButton { state, .. } => format!("button {state:?} with {:?}", a.st.tool), _ => "something else".into(),
        });
        let t = Instant::now();
        a.event(el, e);
        let ms = t.elapsed().as_secs_f32() * 1000.0;
        if let (Some(w), Some(s)) = (what, &mut a.stats) && ms > 25.0 { eprintln!("{w} took {ms:.0} ms"); let k = s.slow.entry(w).or_default(); *k = k.max(ms); }
    }
    fn about_to_wait(&mut self, el: &dyn ActiveEventLoop) {
        let Some(a) = &mut self.app else { return };
        let next = a.st.tick();
        if std::mem::take(&mut a.st.stir) || !a.st.waiting.is_empty() && !a.st.engine.stroking() { a.touch(); }
        if a.st.quit { a.leave(); el.exit(); return; }
        let now = Instant::now();
        if a.again.is_some_and(|t| t <= now) { a.again = None; a.touch(); }
        let prefs = a.remember();
        let t = [next.map(|d| now + d), a.again, prefs].into_iter().flatten().min();
        el.set_control_flow(t.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
}

/// Without a window there is no other place to say what is wrong.
fn complain(e: &str) {
    #[cfg(target_os = "linux")]
    { let _ = std::process::Command::new("zenity").args(["--error", "--title", brand::NAME, "--text"]).arg(format!("{} could not start its graphics: {e}\n\nIt needs a graphics driver with Vulkan.", brand::NAME)).spawn(); }
    #[cfg(windows)]
    unsafe {
        let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(std::ptr::null_mut(), w(&format!("{} could not start its graphics: {e}\n\nUpdating the graphics driver usually helps.", brand::NAME)).as_ptr(), w(brand::NAME).as_ptr(), 0x10);
    }
}

impl App {
    fn new(el: &dyn ActiveEventLoop, start: Instant) -> Result<Self, String> {
        let set = Settings::load();
        let size = set.window.unwrap_or([1360, 850]);
        let mut a = WindowAttributes::default().with_title(brand::NAME).with_surface_size(LogicalSize::new(size[0].max(820), size[1].max(560))).with_min_surface_size(LogicalSize::new(820, 560)).with_decorations(false).with_transparent(cfg!(not(windows)));
        #[cfg(target_os = "linux")]
        {
            use winit::platform::wayland::ActiveEventLoopExtWayland;
            a = if el.is_wayland() { a.with_platform_attributes(Box::new(winit::platform::wayland::WindowAttributesWayland::default().with_name(brand::ID, ""))) } else { a.with_platform_attributes(Box::new(winit::platform::x11::WindowAttributesX11::default().with_name(brand::ID, brand::ID))) };
        }
        #[cfg(windows)]
        { use winit::platform::windows::{CornerPreference, WindowAttributesWindows}; a = a.with_platform_attributes(Box::new(WindowAttributesWindows::default().with_undecorated_shadow(true).with_corner_preference(CornerPreference::Round))); }
        a = a.with_window_icon(icon());
        let win: Arc<dyn Window> = el.create_window(a).map_err(|e| e.to_string())?.into();
        // The X11 smoke test must use this real top-level handle, not infer
        // it from a visible-window PID search while the WM is mapping it.
        // Normal launches do not write or change any window state here.
        #[cfg(target_os = "linux")]
        if let Some(path) = std::env::var_os("SMOCK_X11_QA_WINDOW") {
            let handle = rwh::HasWindowHandle::window_handle(&win).map_err(|e| e.to_string())?;
            let wid = match handle.as_raw() {
                rwh::RawWindowHandle::Xlib(h) => h.window as u64,
                rwh::RawWindowHandle::Xcb(h) => u64::from(h.window.get()),
                _ => return Err("X11 QA requires a real X11 window; another backend was selected".into()),
            };
            std::fs::write(path, format!("{wid}\n")).map_err(|e| e.to_string())?;
            eprintln!("X11 QA: DISPLAY={:?}, native window id={wid}", std::env::var_os("DISPLAY"));
        }
        let mut found = Err(String::new());
        for w in Gpu::ways() {
            let inst = Gpu::instance(w);
            found = inst.create_surface(Handle(win.clone(), el.owned_display_handle())).map_err(|e| e.to_string()).and_then(|s| Ok((Gpu::new(inst, Some(&s))?, s)));
            if found.is_ok() { break; }
        }
        let (gpu, surface) = found?;
        let cap = surface.get_capabilities(&gpu.adapter);
        use wgpu::{CompositeAlphaMode as A, PresentMode as P, TextureFormat as F};
        let format = [F::Bgra8Unorm, F::Rgba8Unorm].into_iter().find(|f| cap.formats.contains(f)).or(cap.formats.first().copied()).ok_or("this screen can't be drawn to")?;
        let s = win.surface_size();
        // Newest picture first, without waiting for the screen; the window system paces it.
        let mode = if cap.present_modes.contains(&P::Mailbox) { P::Mailbox } else { P::Fifo };
        let round = cap.alpha_modes.contains(&A::PreMultiplied) && !cfg!(windows);
        let mut conf = surface.get_default_config(&gpu.adapter, s.width.max(1), s.height.max(1)).ok_or("this screen can't be drawn to")?;
        conf.format = format; conf.present_mode = mode; conf.desired_maximum_frame_latency = 1; conf.view_formats = vec![];
        conf.alpha_mode = if round { A::PreMultiplied } else if cap.alpha_modes.contains(&A::Opaque) { A::Opaque } else { cap.alpha_modes[0] };
        surface.configure(&gpu.device, &conf);
        let ctx = egui::Context::default();
        theme::setup(&ctx, set.dark);
        ui::motion::set_calm(set.calm);
        ctx.options_mut(|o| { o.zoom_with_keyboard = false; o.max_passes = std::num::NonZeroUsize::new(1).unwrap(); });
        let paint = egui_wgpu::Renderer::new(&gpu.device, format, egui_wgpu::RendererOptions { dithering: false, ..Default::default() });
        let proxy = el.create_proxy();
        let st = Studio::new(gpu, format, set.clone(), Arc::new(move || proxy.wake_up()));
        // A newer app brings a newer button, and a newer Blender gets one too.
        if set.blender { std::thread::spawn(crate::link::add_button); }
        let look = (set.dark, set.calm);
        let mut a = Self {
            surface, conf, st, ctx, paint, jobs: vec![], screen: egui_wgpu::ScreenDescriptor { size_in_pixels: [1, 1], pixels_per_point: 1.0 }, input: egui::RawInput::default(), bar: Win::default(), shelf: Shelf::default(), start,
            mods: ModifiersState::empty(), at: Vec2::ZERO, fresh: true, again: None, painting: None, pressed: vec![], cursor: (Some(CursorIcon::Default), true), ime: false, drag: None, paste: None, shown: false, clock: Clock::default(), round, look, saved: set, saved_at: Instant::now(), settings_failed: false,
            pen_trace: std::env::var_os("SMOCK_PEN_TRACE").is_some(),
            dragged: None, stats: std::env::var_os("SMOCK_STATS").map(|f| Stats { file: f.into(), first: None, frames: 0, touch: None, delays: vec![], work: vec![], kinds: Default::default(), last: (None, 0.0, ""), slow: Default::default() }), win,
        };
        a.frame(None);
        a.win.request_redraw();
        Ok(a)
    }

    /// The interface has something new to show.
    fn touch(&mut self) { self.fresh = true; self.win.request_redraw(); }
    fn ppp(&self) -> f32 { self.win.scale_factor() as f32 * if self.st.set.large { 1.2 } else { 1.0 } }
    fn time(&self) -> f64 { self.start.elapsed().as_secs_f64() }
    /// When the hand was at the place just reported.
    fn tick(&mut self) -> f64 { let t = self.time(); self.clock.tick(t) }

    /// Persist explicit appearance changes promptly. Other preferences are
    /// throttled so brushing/dragging stays smooth; the event loop wakes even
    /// if the user stops interacting before the debounce interval.
    fn remember(&mut self) -> Option<Instant> {
        self.capture_window();
        if self.st.set == self.saved || self.st.hand.busy() { return None; }
        let urgent = self.st.set.lang != self.saved.lang || self.st.set.dark != self.saved.dark;
        let due = self.saved_at + Duration::from_secs(3);
        if (urgent && !self.settings_failed) || Instant::now() >= due {
            self.keep();
            if self.st.set == self.saved { None } else { Some(self.saved_at + Duration::from_secs(3)) }
        } else { Some(due) }
    }
    fn capture_window(&mut self) {
        if !self.win.is_maximized() && self.win.fullscreen().is_none() {
            let s = self.win.surface_size().to_logical::<u32>(self.win.scale_factor());
            if s.width > 100 && s.height > 100 { self.st.set.window = Some([s.width, s.height]); }
        }
    }
    fn keep(&mut self) {
        self.capture_window();
        if self.st.set == self.saved { return; }
        self.saved_at = Instant::now();
        match self.st.set.save_since(&self.saved) {
            Ok(()) => { self.saved = self.st.set.clone(); self.settings_failed = false; }
            Err(e) => {
                if !self.settings_failed {
                    eprintln!("Smock settings: {e}");
                    self.st.toast(crate::i18n::tr("Could not save preferences. Smock will retry."), true, None);
                    self.touch();
                }
                self.settings_failed = true;
            }
        }
    }
    fn leave(&mut self) {
        self.keep();
        self.st.home();
        // Complete submitted GPU work before releasing the renderer/surface/device.
        self.st.gpu.wait();
        if let Some(s) = &self.stats {
            let mid = |v: &[f32], q: f32| { let mut v = v.to_vec(); v.sort_by(f32::total_cmp); v.get(((v.len().max(1) - 1) as f32 * q) as usize).copied().unwrap_or(0.0) };
            let _ = std::fs::write(&s.file, format!("first picture {:.0} ms\nframes {}\ntouch to picture: middle {:.2} ms, 95% {:.2} ms, {} strokes' touches\nwork per frame while painting: middle {:.2} ms, 95% {:.2} ms\n", s.first.unwrap_or_default().as_secs_f32() * 1000.0, s.frames, mid(&s.delays, 0.5), mid(&s.delays, 0.95), s.delays.len(), mid(&s.work, 0.5), mid(&s.work, 0.95)) + &s.kinds.iter().map(|(k, v)| { let c = |i: usize| v.iter().map(|x| x[i]).collect::<Vec<_>>(); format!("{k:>11}: processor per frame {:.2} ms, 95% {:.2}; frame every {:.1} ms, 95% {:.1}; {} frames\n", mid(&c(0), 0.5), mid(&c(0), 0.95), mid(&c(1), 0.5), mid(&c(1), 0.95), v.len()) }).collect::<String>() + &s.slow.iter().map(|(w, ms)| format!("{w}: {ms:.0} ms at most\n")).collect::<String>());
        }
    }

    // ---- a picture ----

    fn frame(&mut self, el: Option<&dyn ActiveEventLoop>) {
        let t0 = Instant::now();
        let s = self.win.surface_size();
        if s.width == 0 || s.height == 0 { return; }
        if s.width != self.conf.width || s.height != self.conf.height { (self.conf.width, self.conf.height) = (s.width, s.height); self.surface.configure(&self.st.gpu.device, &self.conf); self.fresh = true; }
        let ppp = self.ppp();
        self.st.scale = ppp;
        self.catch_up();
        self.st.flush();
        self.st.refs_need();
        let gliding = self.st.glide();
        let stroking = self.st.engine.stroking();
        if self.fresh && !stroking || self.jobs.is_empty() { self.interface(el, ppp, [s.width, s.height]); }
        if gliding { self.fresh = true; self.win.request_redraw(); }
        let st = &mut self.st;
        let g = st.gpu.clone();
        if st.doc.is_some() { st.engine.update(); }
        let t = theme::theme();
        let f = |c: egui::Color32| [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0];
        let checks = if t.dark { [[0.42; 3], [0.36; 3]] } else { [[0.98; 3], [0.90; 3]] };
        let colors = Colors { table: f(t.table), check: checks, line: if t.dark { [0.0, 0.0, 0.0, 0.42] } else { [0.0, 0.0, 0.0, 0.34] } };
        let window = [s.width, s.height];
        if st.doc.is_some() { let a = st.sheet_area; let d = a.and_then(|a| st.solids(a)); st.view.solids(d, a.unwrap_or_default()); }
        if let Some(a) = st.space_area { let (cam, look, wire, crisp, light) = (st.cam, st.set.look, st.wire, st.crisp(), st.light); st.view.space(&st.engine, &SpaceView { area: a, cam: &cam, look, wire, crisp, light }, ppp, &colors); }
        use wgpu::CurrentSurfaceTexture as T;
        let tex = match self.surface.get_current_texture() {
            T::Success(t) | T::Suboptimal(t) => t,
            T::Outdated | T::Lost | T::Validation => { self.surface.configure(&g.device, &self.conf); self.win.request_redraw(); return; }
            T::Timeout => { self.win.request_redraw(); return; }
            T::Occluded => return,
        };
        let to = tex.texture.create_view(&Default::default());
        let mut e = g.encoder();
        let more = self.paint.update_buffers(&g.device, &g.queue, &mut e, &self.jobs, &self.screen);
        {
            let c = colors.table;
            let mut p = crate::gpu::pass(&mut e, &[(&to, Some([c[0] as f64, c[1] as f64, c[2] as f64, 1.0]))], None).forget_lifetime();
            if let Some(a) = st.sheet_area && st.doc.is_some() {
                let sheet = st.sheet;
                let v = SheetView { area: a, sheet: &sheet, wire: st.has_model(), grid: st.crisp(), dim: 0.0 };
                st.view.sheet(&mut p, &mut st.engine, &v, ppp, &colors, window);
            }
            if let Some(a) = st.space_area { st.view.put_space(&mut p, a, window); }
            if let Some(a) = st.refs.area && st.refs.open && st.doc.is_some() { st.view.refs(&mut p, &st.refs.draws(), st.refs.k_grid, f(t.raised), f(t.panel), ppp, a, window); }
            if (self.painting.is_some() || !self.bar_over(self.at)) && let Some((c, r, kind)) = self.st.ring() {
                let a = if self.st.over_space(c) { self.st.space_area } else { self.st.sheet_area };
                if let Some(a) = a { self.st.view.ring(&mut p, c, r, kind, ppp, a, window); }
            }
            self.paint.render(&mut p, &self.jobs, &self.screen);
            if self.round && !self.bar.maximized && !self.bar.full { self.st.view.corners(&mut p, 12.0 * ppp, window); }
        }
        g.queue.submit(more.into_iter().chain([e.finish()]));
        self.win.pre_present_notify();
        g.queue.present(tex);
        if !std::mem::replace(&mut self.shown, true) { self.st.engine.pipes.warm(); }
        if let Some(s) = &mut self.stats {
            s.frames += 1;
            let (now, cpu, doing) = (Instant::now(), spent(), match self.st.hand.doing() { "" if self.ctx.egui_is_using_pointer() => "panel", d => d });
            if !doing.is_empty() && doing == s.last.2 && let Some(l) = s.last.0 { s.kinds.entry(doing).or_default().push([cpu - s.last.1, (now - l).as_secs_f32() * 1000.0]); }
            s.last = (Some(now), cpu, doing);
            if s.first.is_none() { s.first = Some(self.start.elapsed()); let _ = std::fs::write(&s.file, format!("first picture {:.0} ms\n", s.first.unwrap().as_secs_f32() * 1000.0)); }
            if let Some(t) = s.touch.take() { s.delays.push(t.elapsed().as_secs_f32() * 1000.0); s.work.push(t0.elapsed().as_secs_f32() * 1000.0); }
        }
    }

    fn interface(&mut self, el: Option<&dyn ActiveEventLoop>, ppp: f32, size: [u32; 2]) {
        self.fresh = false;
        let full = (self.st.set.dark, self.st.set.calm);
        if full != self.look { theme::apply(&self.ctx, full.0); ui::motion::set_calm(full.1); self.look = full; self.shelf.map.retain(|k, _| k.0 > 2); }
        self.bar.maximized = self.win.is_maximized();
        self.bar.full = self.win.fullscreen().is_some();
        self.bar.dropping = self.drag.as_ref().is_some_and(|d| d.2);
        let mut raw = std::mem::take(&mut self.input);
        raw.time = Some(self.time());
        raw.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size[0] as f32 / ppp, size[1] as f32 / ppp)));
        raw.max_texture_side = Some(self.st.gpu.max_size as usize);
        raw.focused = self.win.has_focus();
        raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(ppp);
        self.ctx.set_pixels_per_point(ppp);
        self.input = egui::RawInput { ..Default::default() };
        let (st, bar, shelf) = (&mut self.st, &mut self.bar, &mut self.shelf);
        let out = self.ctx.run_ui(raw, |ui| ui::show(ui, st, bar, shelf));
        let g = self.st.gpu.clone();
        for (id, d) in &out.textures_delta.set { for d in d { self.paint.update_texture(&g.device, &g.queue, *id, d); } }
        self.jobs = self.ctx.tessellate(out.shapes, out.pixels_per_point);
        self.screen = egui_wgpu::ScreenDescriptor { size_in_pixels: size, pixels_per_point: ppp };
        for id in &out.textures_delta.free { self.paint.free_texture(id); }
        if let Some(v) = out.viewport_output.get(&egui::ViewportId::ROOT) {
            if v.repaint_delay.is_zero() { self.fresh = true; self.win.request_redraw(); self.again = None; }
            else { self.again = Instant::now().checked_add(v.repaint_delay).filter(|_| v.repaint_delay < Duration::from_secs(3600)); }
        }
        // The pointer.
        let over = self.over_picture(self.at);
        let c = if over && !self.st.hand.space || self.painting.is_some() { ui::canvas::cursor(&self.st) } else if self.over_picture(self.at) { Some(CursorIcon::Grab) } else { Some(icon_of(out.platform_output.cursor_icon)) };
        self.point(c);
        for c in out.platform_output.commands { match c { egui::OutputCommand::CopyText(t) => if let Some(el) = el { copy_text(el, t); }, egui::OutputCommand::OpenUrl(_) => {} _ => {} } }
        self.typing(out.platform_output.ime.map(|i| i.cursor_rect), ppp);
        // What the bar asked for.
        let b = std::mem::take(&mut self.bar);
        self.bar = Win { maximized: b.maximized, full: b.full, ..Win::default() };
        if b.drag { self.input.events.push(egui::Event::PointerButton { pos: self.pos(), button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() }); self.pressed.clear(); let _ = self.win.drag_window(); }
        if b.min { self.win.set_minimized(true); }
        if b.max { self.win.set_maximized(!self.win.is_maximized()); }
        if b.close { self.st.next(Next::Quit); self.touch(); }
        if b.full_toggle { self.full_screen(); }
        if let (Some(Copied::Picture(w, h, px)), Some(el)) = (b.copy, el) { copy_picture(el, w, h, &px); }
    }
    fn point(&mut self, c: Option<CursorIcon>) {
        if c.is_some() != self.cursor.1 { self.win.set_cursor_visible(c.is_some()); self.cursor.1 = c.is_some(); }
        if let Some(i) = c && self.cursor.0 != c { self.win.set_cursor(Cursor::Icon(i)); self.cursor.0 = c; }
    }
    /// Turns the input method on only while a text field has the focus, so that it never swallows a shortcut.
    fn typing(&mut self, r: Option<egui::Rect>, ppp: f32) {
        let data = |r: egui::Rect| ImeRequestData::default().with_cursor_area(PhysicalPosition::new(r.left() * ppp, r.top() * ppp).into(), PhysicalSize::new(1.0, r.height() * ppp).into());
        match (r, self.ime) {
            (Some(r), false) => { if let Some(q) = ImeEnableRequest::new(ImeCapabilities::new().with_cursor_area(), data(r)) { let _ = self.win.request_ime_update(ImeRequest::Enable(q)); } self.ime = true; }
            (Some(r), true) => { let _ = self.win.request_ime_update(ImeRequest::Update(data(r))); }
            (None, true) => { let _ = self.win.request_ime_update(ImeRequest::Disable); self.ime = false; }
            _ => {}
        }
    }
    fn full_screen(&mut self) { let on = self.win.fullscreen().is_some(); self.win.set_fullscreen((!on).then_some(winit::monitor::Fullscreen::Borderless(None))); }

    // ---- what comes in ----

    fn pos(&self) -> egui::Pos2 { let k = self.ppp(); egui::pos2(self.at.x / k, self.at.y / k) }
    fn egui_mods(&self) -> egui::Modifiers { let m = self.mods; egui::Modifiers { alt: m.alt_key(), ctrl: m.control_key(), shift: m.shift_key(), mac_cmd: false, command: m.control_key() } }
    /// Whether a point lies on something of the interface.
    fn bar_over(&self, at: Vec2) -> bool { !self.over_picture(at) }
    fn over_picture(&self, at: Vec2) -> bool {
        if let Some(c) = &self.st.class { let p = egui::pos2(at.x / self.ppp(), at.y / self.ppp()); return self.st.dialog.is_none() && c.over(p) && self.ctx.layer_id_at(p).is_none_or(|l| l.order == egui::Order::Background); }
        if self.st.doc.is_none() || self.st.dialog.is_some() { return false; }
        if !self.st.over_sheet(at) && !self.st.over_space(at) { return false; }
        let k = self.ppp();
        let p = egui::pos2(at.x / k, at.y / k);
        // The line between the two views can be pulled.
        if let (Some(a), Some(_)) = (self.st.sheet_area, self.st.space_area) && (at.x - a[0]).abs() < 4.0 * k { return false; }
        self.ctx.layer_id_at(p).is_none_or(|l| l.order == egui::Order::Background)
    }
    fn over_board(&self, at: Vec2) -> bool {
        let k = self.ppp();
        self.st.doc.is_some() && self.st.dialog.is_none() && !self.st.refs.choosing && self.st.refs.board.is_some() && self.st.refs.over(at) && !self.popup_open() && self.ctx.layer_id_at(egui::pos2(at.x / k, at.y / k)).is_none_or(|l| l.order == egui::Order::Background)
    }
    fn popup_open(&self) -> bool { egui::Popup::is_any_open(&self.ctx) }

    fn event(&mut self, el: &dyn ActiveEventLoop, e: WindowEvent) {
        match e {
            WindowEvent::RedrawRequested => self.frame(Some(el)),
            WindowEvent::SurfaceResized(_) | WindowEvent::ScaleFactorChanged { .. } | WindowEvent::ThemeChanged(_) => self.touch(),
            WindowEvent::CloseRequested => { self.st.next(Next::Quit); self.touch(); }
            WindowEvent::Focused(on) => {
                if !on { self.catch_up(); if self.painting.take().is_some() { self.st.release(self.at); } self.pressed.clear(); self.st.hand.space = false; if let Some(c) = &mut self.st.class { c.hold(false, false); } self.mods = ModifiersState::empty(); self.st.hand.mods = Mods::default(); self.input.events.push(egui::Event::PointerGone); }
                self.input.events.push(egui::Event::WindowFocused(on));
                self.st.watch = Instant::now() - Duration::from_secs(5);
                self.touch();
            }
            WindowEvent::ModifiersChanged(m) => { self.mods = m.state(); let m = self.mods; self.st.hand.mods = Mods { shift: m.shift_key(), ctrl: m.control_key(), alt: m.alt_key() }; let m = self.egui_mods(); self.input.events.push(egui::Event::ModifiersChanged(m)); self.touch(); }
            WindowEvent::PointerMoved { position, source, .. } => {
                let (pen, p) = match &source { PointerSource::TabletTool { data, .. } => (true, data.force.map(norm)), _ => (false, None) };
                if self.pen_trace && pen { eprintln!("pen move pressure={p:?} painting={:?} ui={:?}", self.painting, self.pressed); }
                self.moved(at(position), pen, p);
            }
            WindowEvent::PointerEntered { position, kind, .. } => { if !matches!(kind, PointerKind::Touch(_)) { self.at = at(position); self.st.hand.at = Some(self.at); self.cursor = (None, true); self.touch(); } }
            WindowEvent::PointerLeft { kind, .. } => {
                if matches!(kind, PointerKind::TabletTool(_)) {
                    // On Windows a pen "leaves" each time it is lifted, though it still hovers.
                    if cfg!(windows) { return; }
                    if self.pen_trace { eprintln!("pen proximity left painting={:?} ui={:?}", self.painting, self.pressed); }
                    // A compositor can end proximity while a contact or side button is
                    // still held. Never leave a lost pen holding the painting or UI latch.
                    for (b, button) in lost_pen_buttons(self.painting, &self.pressed).into_iter().flatten() {
                        self.button(b, button, false, 0.0);
                    }
                    self.st.hand.pressure = 0.0;
                }
                if self.painting.is_none() { self.st.hand.at = None; self.input.events.push(egui::Event::PointerGone); self.touch(); }
            }
            WindowEvent::PointerButton { state, position, button, .. } => {
                let (b, kind, p) = match button {
                    ButtonSource::Mouse(m) => match m { MouseButton::Left => (Btn::Mouse(0), Button::Main, 1.0), MouseButton::Middle => (Btn::Mouse(1), Button::Middle, 1.0), MouseButton::Right => (Btn::Mouse(2), Button::Right, 1.0), _ => return },
                    ButtonSource::Touch { .. } => (Btn::Mouse(0), Button::Main, 1.0),
                    ButtonSource::TabletTool { kind, button, data } => {
                        self.st.hand.pen = true;
                        let p = data.force.map_or(1.0, norm);
                        let rubber = matches!(kind, TabletToolKind::Eraser);
                        match button { TabletToolButton::Contact => (Btn::Pen(0), if rubber { Button::Rubber } else { Button::Main }, p), TabletToolButton::Barrel => (Btn::Pen(1), Button::Side(0), p.max(0.01)), TabletToolButton::Other(4) if cfg!(windows) => (Btn::Pen(0), Button::Rubber, p), TabletToolButton::Other(_) => (Btn::Pen(2), Button::Side(1), p.max(0.01)) }
                    }
                    _ => return,
                };
                if matches!(b, Btn::Mouse(_)) { self.st.hand.pen = false; }
                self.at = at(position);
                if self.pen_trace && matches!(b, Btn::Pen(_)) { eprintln!("pen button {b:?} {state:?} pressure={p:.4} canvas={} painting={:?} ui={:?}", self.over_picture(self.at), self.painting, self.pressed); }
                self.button(b, kind, state == ElementState::Pressed, p);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let (d, fine) = match delta { MouseScrollDelta::LineDelta(x, y) => (vec2(x, y), false), MouseScrollDelta::PixelDelta(p) => (vec2(p.x as f32, p.y as f32), true), _ => return };
                if let Some(c) = self.st.class.as_mut().filter(|c| c.over(egui::pos2(self.at.x / self.st.scale, self.at.y / self.st.scale))) { c.wheel(egui::pos2(self.at.x / self.st.scale, self.at.y / self.st.scale), if fine { d.y / 40.0 } else { d.y }); }
                else if self.over_board(self.at) { let c = self.mods.control_key(); self.st.refs.wheel(self.at, d, fine, c); }
                else if self.over_picture(self.at) && !self.popup_open() { self.st.wheel(self.at, d, fine); }
                else { let k = self.ppp(); self.input.events.push(egui::Event::MouseWheel { unit: if fine { egui::MouseWheelUnit::Point } else { egui::MouseWheelUnit::Line }, delta: if fine { egui::vec2(d.x / k, d.y / k) } else { egui::vec2(d.x, d.y) }, phase: egui::TouchPhase::Move, source: if fine { egui::MouseWheelSource::Trackpad } else { egui::MouseWheelSource::Wheel }, modifiers: self.egui_mods() }); }
                self.touch();
            }
            WindowEvent::PinchGesture { delta, .. } => { if self.over_board(self.at) { self.st.refs.zoom_at(self.at, (1.0 + delta as f32).clamp(0.5, 2.0)); self.touch(); } else if self.over_picture(self.at) { self.st.pinch(self.at, delta as f32); self.touch(); } }
            WindowEvent::RotationGesture { delta, .. } => { if let Some(a) = self.st.sheet_area && self.over_picture(self.at) && !self.st.over_space(self.at) { self.st.sheet.turn_at(a, self.at, -delta.to_radians()); self.touch(); } }
            WindowEvent::KeyboardInput { event, is_synthetic, .. } => { if !(is_synthetic && event.state == ElementState::Pressed) { self.key(el, event); } self.touch(); }
            WindowEvent::Ime(i) => {
                let chars = |t: &str, a: usize| t.char_indices().take_while(|c| c.0 < a).count();
                self.input.events.push(match i { Ime::Preedit(t, r) => egui::Event::Ime(egui::ImeEvent::Preedit { active_range_chars: r.map(|(a, b)| chars(&t, a)..chars(&t, b)), text: t }), Ime::Commit(t) => egui::Event::Ime(egui::ImeEvent::Commit(t)), Ime::DeleteSurrounding { before_bytes, after_bytes } => egui::Event::Ime(egui::ImeEvent::DeleteSurrounding { before_chars: before_bytes, after_chars: after_bytes }), _ => return });
                self.touch();
            }
            WindowEvent::DragEntered { id, position } => { let p = position.map_or(self.at, at); let good = el.data_transfer(id).is_ok_and(|d| d.has_type(&TypeHint::UriList)); let _ = el.set_valid_dnd_actions(id, if good { &[DndAction::Copy] } else { &[] }); self.drag = Some((id, p, good)); self.touch(); }
            WindowEvent::DragPosition { id, position, .. } => { if let Some(d) = &mut self.drag { d.1 = at(position); } let _ = el.set_valid_dnd_actions(id, &[DndAction::Copy]); }
            WindowEvent::DragLeft { .. } => { self.drag = None; self.touch(); }
            WindowEvent::DragDropped { id, .. } => { let _ = el.fetch_data_transfer(id, &TypeHint::UriList); if let Some(d) = &mut self.drag { d.2 = false; } self.touch(); }
            WindowEvent::DataTransferReceived { value, .. } => { self.received(&*value); self.touch(); }
            _ => {}
        }
    }
    fn received(&mut self, v: &dyn winit::data_transfer::TypedData) {
        if let Some((_, at, _)) = self.drag.take() {
            if let Ok(u) = v.try_as_uris() { let f = u.iter().filter_map(|u| crate::desk::path_of(u)).collect(); self.st.dropped(f, Some(at)); }
            return;
        }
        match self.paste.take() {
            Some(Paste::Text) => if let Ok(s) = v.try_as_string() { self.input.events.push(egui::Event::Paste(s)); },
            Some(Paste::Files) => if let Ok(u) = v.try_as_uris() { let f = u.iter().filter_map(|u| crate::desk::path_of(u)).collect(); self.st.dropped(f, None); },
            Some(Paste::Picture) => if let Ok(d) = v.try_as_bytes() { match crate::io::picture(&d, self.st.gpu.max_size) { Ok((w, h, px)) => if self.st.doc.is_some() { self.st.paste(crate::i18n::tr("Pasted"), w, h, &px); }, Err(e) => self.st.fail(e) } },
            None => {}
        }
    }

    fn moved(&mut self, to: Vec2, pen: bool, p: Option<f32>) {
        let old = self.at;
        self.at = to;
        if pen { self.st.hand.pen = true; } else if self.painting.is_none() && self.pressed.is_empty() && old != to { self.st.hand.pen = false; }
        let k = p.unwrap_or(if self.painting.is_some() { 1.0 } else { 0.0 });
        let t = self.tick();
        if self.painting.is_some() || self.st.hand.sizing.is_some() {
            if self.st.class.is_none() && self.st.hand.one_step() && !self.st.engine.stroking() { self.dragged = Some((to, k, t)); self.touch(); return; }
            self.st.moved(to, k, t);
            if self.st.engine.stroking() { if let Some(s) = &mut self.stats { s.touch.get_or_insert_with(Instant::now); } self.win.request_redraw(); } else { self.touch(); }
            return;
        }
        self.st.hand.pressure = k;
        self.st.hand.at = Some(to);
        if let Some(c) = &mut self.st.class { c.hover(egui::pos2(to.x / self.st.scale, to.y / self.st.scale)); }
        // Over the picture the interface sleeps, unless it was hovered a moment ago or shows handles.
        let over = self.over_picture(to);
        self.input.events.push(egui::Event::PointerMoved(self.pos()));
        if over && self.st.class.is_none() && self.over_picture(old) && self.pressed.is_empty() && self.st.paints() && !self.popup_open() && self.again.is_none() {
            let c = ui::canvas::cursor(&self.st);
            self.point(c);
            // One event is enough for it to know where the pointer is, when it wakes.
            let n = self.input.events.len(); if n > 1 && matches!(self.input.events[n - 2], egui::Event::PointerMoved(_)) { self.input.events.remove(n - 2); }
            self.win.request_redraw();
        } else { self.edge(); self.touch(); }
    }
    /// Does what was dragged since the last picture.
    fn catch_up(&mut self) { if let Some((at, p, t)) = self.dragged.take() { self.st.moved(at, p, t); } }
    /// Near the border the window can be made larger.
    fn edge(&mut self) -> Option<ResizeDirection> {
        if self.bar.maximized || self.bar.full { return None; }
        let s = self.win.surface_size();
        let k = 5.0 * self.ppp();
        let (l, r, t, b) = (self.at.x < k, self.at.x > s.width as f32 - k, self.at.y < k, self.at.y > s.height as f32 - k);
        use ResizeDirection as D;
        Some(match (l, r, t, b) { (true, _, true, _) => D::NorthWest, (_, true, true, _) => D::NorthEast, (true, _, _, true) => D::SouthWest, (_, true, _, true) => D::SouthEast, (true, ..) => D::West, (_, true, ..) => D::East, (_, _, true, _) => D::North, (_, _, _, true) => D::South, _ => return None })
    }
    fn button(&mut self, b: Btn, kind: Button, down: bool, p: f32) {
        self.catch_up();
        let t = self.clock.now.max(self.time() - 0.05);
        if down {
            if self.painting.is_some() { return; }
            // A picture that was only just opened has no place on the screen yet.
            if self.st.doc.is_some() && self.st.sheet_area.is_none() && self.st.space_area.is_none() { self.fresh = true; self.frame(None); }
            if matches!(b, Btn::Mouse(0) | Btn::Pen(0)) && let Some(d) = self.edge() { let _ = self.win.drag_resize_window(d); return; }
            if self.over_picture(self.at) {
                // An open list closes, a text field lets go; the stroke is not lost on that.
                if self.popup_open() || self.ctx.egui_wants_keyboard_input() { for pressed in [true, false] { self.input.events.push(egui::Event::PointerButton { pos: self.pos(), button: egui::PointerButton::Primary, pressed, modifiers: self.egui_mods() }); } self.ctx.memory_mut(|m| if let Some(f) = m.focused() { m.surrender_focus(f) }); let open = self.popup_open(); egui::Popup::close_all(&self.ctx); if open { self.fresh = true; } }
                self.painting = Some(b);
                self.st.press(self.at, kind, p, t);
                if let Some(s) = &mut self.stats { s.touch.get_or_insert_with(Instant::now); }
                if self.fresh { let (k, s) = (self.ppp(), self.win.surface_size()); let _ = (k, s); }
                self.touch();
                return;
            }
        } else if self.painting == Some(b) {
            self.painting = None;
            self.st.release(self.at);
            self.input.events.push(egui::Event::PointerMoved(self.pos()));
            self.touch();
            return;
        }
        let e = match kind { Button::Main | Button::Rubber => egui::PointerButton::Primary, Button::Middle => egui::PointerButton::Middle, _ => egui::PointerButton::Secondary };
        if down { if !self.pressed.contains(&b) { self.pressed.push(b); } } else { let n = self.pressed.len(); self.pressed.retain(|x| *x != b); if n == self.pressed.len() { return; } }
        self.input.events.push(egui::Event::PointerMoved(self.pos()));
        self.input.events.push(egui::Event::PointerButton { pos: self.pos(), button: e, pressed: down, modifiers: self.egui_mods() });
        self.touch();
    }

    fn key(&mut self, el: &dyn ActiveEventLoop, e: KeyEvent) {
        self.catch_up();
        let down = e.state == ElementState::Pressed;
        let (ctrl, shift) = (self.mods.control_key(), self.mods.shift_key());
        if let Some(k) = egui_key(&e) { self.input.events.push(egui::Event::Key { key: k, physical_key: None, pressed: down, repeat: e.repeat, modifiers: self.egui_mods() }); }
        let ramp_focus=ui::widgets::ramp_keyboard_focus(&self.ctx);
        // The arrow event has already been forwarded to egui. Do not also
        // move the canvas selection or model while a ramp owns that focus.
        if ramp_focus && matches!(e.logical_key,Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowRight | NamedKey::ArrowUp | NamedKey::ArrowDown)) {self.touch();return;}
        let typing = self.ctx.egui_wants_keyboard_input() && !ramp_focus;
        if typing {
            self.touch();
            if !down { return; }
            if ctrl { match e.key_without_modifiers.as_ref() { Key::Character("c") => self.input.events.push(egui::Event::Copy), Key::Character("x") => self.input.events.push(egui::Event::Cut), Key::Character("v") => self.fetch(el, true), _ => {} } }
            else if let Some(t) = &e.text { let s: String = t.chars().filter(|c| !c.is_control()).collect(); if !s.is_empty() { self.input.events.push(egui::Event::Text(s)); } }
            return;
        }
        if e.logical_key == Key::Named(NamedKey::F11) && down && !e.repeat { self.full_screen(); return; }
        if self.st.dialog.is_some() { self.touch(); return; }
        if e.logical_key == Key::Named(NamedKey::F1) && down && !e.repeat && !ctrl { self.st.dialog=Some(crate::studio::Dialog::Keys); return; }
        if self.st.class.is_some() && self.st.doc.is_none() && !(ctrl && matches!(e.key_without_modifiers.as_ref(), Key::Character("q" | "w" | ","))) { class_key(&mut self.st, &e, ctrl, shift); self.touch(); return; }
        let s = &mut self.st;
        if e.physical_key == PhysicalKey::Code(KeyCode::Space) { if s.doc.is_some() { s.hand.space = down; } return; }
        if !down { return; }
        let base = e.key_without_modifiers.clone();
        if ctrl {
            let Key::Character(c) = base.as_ref() else { return };
            match (c.to_lowercase().as_str(), shift) {
                ("n", false) => { s.dialog = Some(crate::studio::Dialog::New { w: 1024, h: 1024, crisp: false, tiling: false }); return }
                ("o", _) => { s.next(Next::Pick(Want::Open)); return }
                (",", _) => { s.dialog = Some(crate::studio::Dialog::Settings); return }
                ("q", _) | ("w", _) => { s.next(Next::Quit); return }
                ("v", _) => { self.fetch(el, false); return }
                _ => {}
            }
            if s.doc.is_none() || s.hand.busy() { return; }
            match (c.to_lowercase().as_str(), shift) {
                ("n", true) => if !e.repeat {ui::side::new_layer(&self.ctx,s);},
                ("z", false) => s.undo(),
                ("z", true) | ("y", _) => s.redo(),
                ("s", false) => s.save(None),
                ("s", true) => s.choose(Want::Save, None),
                ("p", _) => if !e.repeat { s.send_to_ply(); },
                ("e", false) => s.export_again(),
                ("e", true) => s.ask_export(),
                ("a", _) => s.select_all(),
                ("d", _) => s.select(None),
                ("i", _) => s.select_not(),
                ("j", true) => if !e.repeat { s.cut_selected(); },
                ("j", _) => { let id = s.engine.state.active; s.copy_layer(id) }
                ("g", false) => if !e.repeat { let id=s.engine.state.active; ui::side::group_layer(&self.ctx,s,id); },
                ("l", _) => if !e.repeat { let id = s.engine.state.active; let on = !s.held(id); s.hold(id, on); },
                ("m", true) => if !e.repeat { let id=s.engine.state.active; ui::side::mask_layer(&self.ctx,s,id); },
                ("m", false) => { let id = s.engine.state.active; s.merge(id) }
                ("c", _) => if let Some((w, h, px)) = s.cut_out() { copy_picture(el, w, h, &px); },
                ("x", _) => if let Some((w, h, px)) = s.cut_out() { copy_picture(el, w, h, &px); s.delete_part(); },
                ("=" | "+" | ";", _) => s.wheel(middle(s), vec2(0.0, 2.0), false),
                ("-", _) => s.wheel(middle(s), vec2(0.0, -2.0), false),
                _ => {}
            }
            return;
        }
        if s.doc.is_none() { return; }
        if let PhysicalKey::Code(c) = e.physical_key { match c {
            KeyCode::Numpad1 => return ui::bar::look(s, 0.0, 0.0), KeyCode::Numpad3 => return ui::bar::look(s, 90.0, 0.0), KeyCode::Numpad7 => return ui::bar::look(s, 0.0, 88.9),
            KeyCode::NumpadDecimal | KeyCode::Numpad0 | KeyCode::Home => return s.fit(true),
            _ => {}
        } }
        match base.as_ref() {
            Key::Named(NamedKey::Escape) => {
                if s.quick.is_some() { s.shut_quick(); return; }
                if s.cancel() { self.painting = None; return; }
                if s.cut_ask.take().is_some() || s.cutting.take().is_some() { return; }
                if s.engine.peek.is_some() { s.look_behind(false); return; }
                if s.tool == Tool::Guide && s.block.take().is_some() { return; }
                if s.hand.curve.is_some() { s.hand.curve = None; } else if s.tracing { s.go(Tool::Brush); } else if s.engine.lifted() { s.undo(); } else if s.armed.take().is_some() {} else if s.shape.take().is_some() { s.nodes = false; } else if s.engine.state.sel.is_some() { s.select(None); } else if s.zen { s.zen = false; }
            }
            Key::Named(NamedKey::Enter) => { if s.tool == Tool::Gradient { if s.apply_gradient() { self.painting = None; } } else if s.hand.curve.is_some() { s.end_curve(); } else if s.engine.lifted() || s.tracing { s.go(Tool::Brush); } }
            Key::Named(NamedKey::Tab) => if !e.repeat { s.zen = !s.zen; },
            Key::Named(NamedKey::Delete | NamedKey::Backspace) => s.delete_part(),
            Key::Named(n @ (NamedKey::ArrowLeft | NamedKey::ArrowRight | NamedKey::ArrowUp | NamedKey::ArrowDown)) => { let d = match n { NamedKey::ArrowLeft => vec2(-1.0, 0.0), NamedKey::ArrowRight => vec2(1.0, 0.0), NamedKey::ArrowUp => vec2(0.0, -1.0), _ => vec2(0.0, 1.0) } * if shift { 10.0 } else { 1.0 }; if let Some(mut f) = s.box_now() { f.c += if s.sheet.flip { vec2(-d.x, d.y) } else { d }; s.place(f, e.repeat); } }
            Key::Character(c) => match c.to_lowercase().as_str() {
                "b" => s.go(Tool::Brush), "e" => s.go(Tool::Eraser), "s" => s.go(Tool::Blend), "g" => s.go(Tool::Fill), "d" => s.gradient_tool(), "i" => s.go(Tool::Pick), "m" => s.go(Tool::Select), "j" => s.go(Tool::Cut), "v" => s.go(Tool::Move), "u" => s.go(Tool::Shape), "k" => s.go(Tool::Sticker), "p" => s.go(Tool::Guide),
                "c" => if !e.repeat { if s.quick.is_some() { s.shut_quick(); } else { s.quick = Some(ui::quick::Quick::new(self.at)); } },
                "[" | "," => s.step_size(false), "]" | "." => s.step_size(true),
                "f" => if !e.repeat { s.start_sizing() },
                "x" => if !e.repeat { if s.tool == Tool::Gradient { s.swap_gradient_colors(); } else { ui::side::swap(s); } },
                "h" => if !e.repeat && !s.hand.busy() { let m = &mut s.engine.mirror; m.x = !m.x; let t = if m.x { crate::i18n::tr("Left/right symmetry on") } else { crate::i18n::tr("Left/right symmetry off") }; s.say(t); }
                "l" => if !e.repeat { s.next_look(); },
                "w" => if !e.repeat { s.wire = !s.wire; },
                "n" => if !e.repeat && !s.hand.busy() { s.flip_view(); },
                "r" => if !e.repeat { s.toggle_refs(); },
                "0" => s.fit(true),
                "=" | "+" | "-" => { let (at, by) = (self.at, if c == "-" { -2.0 } else { 2.0 }); s.wheel(at, Vec2::new(0.0, by), false); }
                d if d.len() == 1 && ("1"..="8").contains(&d) => { s.take_brush(d.parse::<usize>().unwrap() - 1); }
                _ => {}
            },
            _ => {}
        }
    }
    /// Asks for what is on the clipboard; it comes in a moment later.
    fn fetch(&mut self, el: &dyn ActiveEventLoop, text: bool) {
        let Ok(Some(id)) = el.clipboard() else { return };
        let Ok(d) = el.data_transfer(id) else { return };
        let png = TypeHint::Image { extension_hint: Some("png") };
        let (t, p) = if text { (TypeHint::Plaintext, Paste::Text) } else if d.has_type(&png) { (png, Paste::Picture) } else if d.has_type(&TypeHint::UriList) { (TypeHint::UriList, Paste::Files) } else { return };
        drop(d);
        if el.fetch_data_transfer(id, &t).is_ok() { self.paste = Some(p); }
    }
}

/// The same keys as on the painting side, for the course.
fn class_key(s: &mut Studio, e: &KeyEvent, ctrl: bool, shift: bool) {
    use crate::course::Act as A;
    let down = e.state == ElementState::Pressed;
    let Some(c) = &mut s.class else { return };
    if e.physical_key == PhysicalKey::Code(KeyCode::Space) || matches!(e.logical_key, Key::Named(NamedKey::Shift)) { let space = if e.physical_key == PhysicalKey::Code(KeyCode::Space) { down } else { s.hand.space }; s.hand.space = space; c.hold(space, if matches!(e.logical_key, Key::Named(NamedKey::Shift)) { down } else { shift }); return; }
    if !down { return; }
    let base = e.key_without_modifiers.clone();
    let act = match base.as_ref() {
        Key::Character(k) => match (k.to_lowercase().as_str(), ctrl) { ("z", true) => A::Undo, ("0", false) => A::Fit, ("]" | ".", false) => A::Bigger, ("[" | ",", false) => A::Smaller, ("b", false) => A::Brush, ("e", false) => A::Eraser, ("h", false) if !e.repeat => A::Mirror, ("p", false) if !e.repeat => A::Grid, ("g", false) => A::Fill, ("s", false) => A::Blend, ("i", false) => A::Pick, _ => return },
        Key::Named(NamedKey::Enter) if !e.repeat => A::Next, Key::Named(NamedKey::Escape) if !e.repeat => A::Back,
        _ => return,
    };
    c.key(act);
}
fn middle(s: &Studio) -> Vec2 { s.hand.at.or_else(|| s.sheet_area.or(s.space_area).map(|a| vec2(a[0] + a[2] * 0.5, a[1] + a[3] * 0.5))).unwrap_or_default() }
fn at(p: PhysicalPosition<f64>) -> Vec2 { vec2(p.x as f32, p.y as f32) }
fn norm(f: Force) -> f32 { f.normalized(None) as f32 }
fn copy_text(el: &dyn ActiveEventLoop, t: String) { let _ = el.set_clipboard(DataTransferSendBuilder::new(t).with_type(TypeHint::Plaintext, |t: &String, _| Some(t.clone())).build()); }
fn copy_picture(el: &dyn ActiveEventLoop, w: u32, h: u32, px: &[u8]) { let _ = el.set_clipboard(DataTransferSendBuilder::new(crate::io::png(w, h, px, true)).with_type(TypeHint::Image { extension_hint: Some("png") }, |d: &Vec<u8>, _| Some(d.clone())).build()); }

/// Window and display, held together for the surface.
struct Handle(Arc<dyn Window>, winit::event_loop::OwnedDisplayHandle);
impl rwh::HasWindowHandle for Handle { fn window_handle(&self) -> Result<rwh::WindowHandle<'_>, rwh::HandleError> { self.0.window_handle() } }
impl rwh::HasDisplayHandle for Handle { fn display_handle(&self) -> Result<rwh::DisplayHandle<'_>, rwh::HandleError> { self.1.display_handle() } }

fn icon() -> Option<winit::icon::Icon> {
    let (w, h, px) = crate::io::picture(include_bytes!("../assets/icon-64.png"), 256).ok()?;
    winit::icon::RgbaIcon::new(px, w, h).ok().map(Into::into)
}

fn icon_of(c: egui::CursorIcon) -> CursorIcon {
    use egui::CursorIcon as E;
    match c { E::PointingHand => CursorIcon::Pointer, E::Text => CursorIcon::Text, E::ResizeHorizontal => CursorIcon::EwResize, E::ResizeVertical => CursorIcon::NsResize, E::Grab => CursorIcon::Grab, E::Grabbing => CursorIcon::Grabbing, E::Crosshair => CursorIcon::Crosshair, _ => CursorIcon::Default }
}
fn egui_key(e: &KeyEvent) -> Option<egui::Key> {
    use egui::Key as K;
    Some(match e.key_without_modifiers.as_ref() {
        Key::Named(n) => match n { NamedKey::ArrowDown => K::ArrowDown, NamedKey::ArrowLeft => K::ArrowLeft, NamedKey::ArrowRight => K::ArrowRight, NamedKey::ArrowUp => K::ArrowUp, NamedKey::Escape => K::Escape, NamedKey::Tab => K::Tab, NamedKey::Backspace => K::Backspace, NamedKey::Enter => K::Enter, NamedKey::Delete => K::Delete, NamedKey::Home => K::Home, NamedKey::End => K::End, _ => return None },
        Key::Character(c) => K::from_name(&c.to_uppercase())?,
        _ => return None,
    })
}

/// Reports of the pen often come in bunches, when the app was busy for a moment. Then their time of
/// arrival says nothing; this spreads them out at the pace the pen has shown so far.
struct Clock { now: f64, pace: f64, first: f64, last: f64, count: u32 }
impl Default for Clock { fn default() -> Self { Self { now: 0.0, pace: 0.005, first: 0.0, last: 0.0, count: 0 } } }
impl Clock {
    fn tick(&mut self, real: f64) -> f64 {
        if real - self.last > 0.06 { (self.first, self.count) = (real, 0); } else { self.count += 1; }
        self.last = real;
        if self.count >= 40 && real - self.first > 0.08 { self.pace = ((real - self.first) / self.count as f64).clamp(0.0005, 0.02); (self.first, self.count) = (real, 0); }
        let next = self.now + self.pace;
        self.now = if real - next > 0.05 { real } else if real > next { next + (real - next) * 0.2 } else { self.now + self.pace * 0.9 };
        self.now
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn proximity_release_is_scoped_to_lost_pen() {
        use super::{Btn, Button, lost_pen_buttons};
        assert_eq!(lost_pen_buttons(None, &[]), [None; 3]);
        assert_eq!(lost_pen_buttons(Some(Btn::Pen(0)), &[Btn::Pen(1), Btn::Mouse(0)]),
                   [Some((Btn::Pen(0), Button::Main)), Some((Btn::Pen(1), Button::Side(0))), None]);
        assert_eq!(lost_pen_buttons(Some(Btn::Mouse(0)), &[Btn::Pen(2)]), [None, None, Some((Btn::Pen(2), Button::Side(1)))]);
        assert_eq!(lost_pen_buttons(Some(Btn::Mouse(0)), &[Btn::Mouse(1)]), [None; 3]);
    }
    #[test]
    fn bunches_are_spread() {
        let mut c = super::Clock::default();
        let mut last = c.tick(1.0);
        // Five reports each 25 ms, all at once.
        for i in 1..60 { for _ in 0..5 { let t = c.tick(1.0 + i as f64 * 0.025); let d = t - last; assert!(d > 0.002 && d < 0.012, "{i} {d}"); last = t; } }
    }
}
