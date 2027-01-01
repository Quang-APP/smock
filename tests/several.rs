//! Moving several layers as one, locked layers, the mirrored view, and what every brush must do.
use glam::{Vec2, vec2};
use smock::{engine::{Ink, Mode, brush::{Tip, Touch}, doc::{Kind, Place, Picture}}, gpu::Gpu, stock::BRUSHES, studio::{Frame, Studio, Tool, hand::Button, settings::Settings}, vector::{Geo, Shape}};
use std::{rc::Rc, sync::Arc};

const W: usize = 320;
const H: usize = 240;
fn studio() -> Option<Studio> {
    let gpu = match Gpu::new(Gpu::instance(Gpu::ways()[0]), None) {
        Ok(g) => g,
        Err(e) if std::env::var_os("SMOCK_REQUIRE_GPU_TESTS").is_none() => { eprintln!("GPU unavailable; skipping: {e}"); return None; }
        Err(e) => panic!("GPU required: {e}"),
    };
    let mut s = Studio::new(gpu, wgpu::TextureFormat::Rgba8Unorm, Settings::default(), Arc::new(|| {}));
    s.new_picture(W as u32, H as u32, false, false);
    s.sheet_area = Some([0.0, 0.0, W as f32, H as f32]);
    s.sheet = smock::view::Sheet::fit([0.0, 0.0, W as f32, H as f32], vec2(W as f32, H as f32), 0.0);
    Some(s)
}
fn blot(s: &mut Studio, r: [usize; 4], c: [u8; 4]) -> u32 {
    let px: Vec<u8> = (0..W * H).flat_map(|i| if (r[0]..r[2]).contains(&(i % W)) && (r[1]..r[3]).contains(&(i / W)) { c } else { [0; 4] }).collect();
    let cels = Rc::new(s.engine.cels_from(&px));
    s.add_layer();
    s.engine.change("Paint", |st| st.layer_mut().unwrap().cels = cels);
    s.engine.state.active
}
fn px(s: &Studio, id: u32) -> Vec<u8> { s.engine.layer_pixels(&s.engine.state.layers[s.engine.state.index(id).unwrap()]) }
/// The rectangle around a layer's paint.
fn rect(s: &Studio, id: u32) -> [usize; 4] {
    let p = px(s, id);
    let on: Vec<(usize, usize)> = (0..W * H).filter(|i| p[i * 4 + 3] > 127).map(|i| (i % W, i / W)).collect();
    [on.iter().map(|p| p.0).min().unwrap(), on.iter().map(|p| p.1).min().unwrap(), on.iter().map(|p| p.0).max().unwrap() + 1, on.iter().map(|p| p.1).max().unwrap() + 1]
}
fn layer(s: &Studio, id: u32) -> &smock::engine::doc::Layer { &s.engine.state.layers[s.engine.state.index(id).unwrap()] }

#[test]
fn a_group_moves_grows_and_turns_as_one() {
    let Some(mut s) = studio() else { return };
    let a = blot(&mut s, [100, 80, 120, 100], [255, 0, 0, 255]);
    let m = { s.add_layer_mask(a); s.engine.state.active };
    let dark: Vec<u8> = (0..W * H).flat_map(|i| if (100..110).contains(&(i % W)) && (80..100).contains(&(i / W)) { [0, 0, 0, 255] } else { [0; 4] }).collect();
    let c = Rc::new(s.engine.cels_from(&dark)); s.engine.change("Mask", |st| st.edit(m).unwrap().cels = c);
    let b = blot(&mut s, [140, 100, 180, 120], [0, 255, 0, 255]);
    s.engine.change("Joint", |st| st.edit(b).unwrap().joint = Some([150.0, 110.0]));
    s.engine.change("Shapes", |st| { st.add("Shapes").kind = Kind::Vector(Rc::default()); });
    let v = s.engine.state.active;
    let mut r = Shape::new(Geo::Rect { round: 0.0 }, Some([0.0, 0.0, 1.0]), None, 0.0); (r.c, r.half) = ([120.0, 130.0], [10.0, 10.0]);
    s.add_shape(r);
    s.shape = None;
    let pic = Picture { name: "Dot".into(), w: 4, h: 4, px: Rc::new(vec![255; 64]), id: 1 };
    s.add_sticker(pic.clone(), Place::Flat { x: 170.0, y: 90.0, w: 10.0, h: 10.0, angle: 0.0 }, true);
    let k = s.engine.state.active;
    let out = blot(&mut s, [10, 10, 30, 30], [9, 9, 9, 255]);
    // All but the last, which stays alone.
    s.pick_layer(a); s.pick_through(k);
    assert_eq!(s.picks(), [a, b, v, k]);
    s.group_chosen();
    let g = layer(&s, a).group.unwrap();
    assert!([a, m, b, v, k].iter().all(|i| layer(&s, *i).group == Some(g)) && layer(&s, out).group.is_none());
    s.pick_layer(out);
    assert_eq!(s.picks(), [out]);
    s.pick_group(g, false);
    assert_eq!(s.picks(), [a, b, v, k]);

    s.go(Tool::Move);
    let f = s.box_now().expect("a box around the group");
    assert_eq!((f.c - f.half, f.c + f.half), (vec2(100.0, 80.0), vec2(180.0, 140.0)));
    let steps = s.engine.edits;
    s.place(Frame { c: f.c + vec2(20.0, 30.0), ..f }, false);
    s.place(Frame { c: f.c + vec2(40.0, 50.0), ..f }, true);
    s.go(Tool::Brush);
    assert_eq!(s.engine.edits, steps + 1, "one step of the history");
    assert_eq!(rect(&s, a), [140, 130, 160, 150]);
    assert_eq!(rect(&s, m), [140, 130, 150, 150], "the mask goes along");
    assert_eq!(rect(&s, b), [180, 150, 220, 170]);
    assert_eq!(rect(&s, v), [150, 170, 170, 190]);
    assert_eq!(rect(&s, k), [200, 130, 220, 150]);
    assert_eq!(rect(&s, out), [10, 10, 30, 30], "what is not in the group stays");
    assert_eq!(layer(&s, b).joint, Some([190.0, 160.0]));
    s.undo();
    assert_eq!((rect(&s, a), rect(&s, v), rect(&s, k), layer(&s, b).joint), ([100, 80, 120, 100], [110, 120, 130, 140], [160, 80, 180, 100], Some([150.0, 110.0])));

    // Twice as large around the same middle (140, 110), then a quarter turn.
    s.pick_group(g, false); s.go(Tool::Move);
    s.place(Frame { half: f.half * 2.0, ..f }, false);
    s.go(Tool::Brush);
    assert_eq!((rect(&s, a), rect(&s, b), rect(&s, v), rect(&s, k)), ([60, 50, 100, 90], [140, 90, 220, 130], [80, 130, 120, 170], [180, 50, 220, 90]));
    s.undo();
    s.pick_group(g, false); s.go(Tool::Move); s.turn(std::f32::consts::FRAC_PI_2);
    s.go(Tool::Brush);
    // (x, y) goes to (140 - (y - 110), 110 + (x - 140)).
    let want = |r: [usize; 4]| [250 - r[3], r[0] - 30, 250 - r[1], r[2] - 30];
    let near = |a: [usize; 4], b: [usize; 4]| assert!(a.iter().zip(&b).all(|(a, b)| a.abs_diff(*b) <= 1), "{a:?} {b:?}");
    near(rect(&s, a), want([100, 80, 120, 100])); near(rect(&s, b), want([140, 100, 180, 120])); near(rect(&s, v), want([110, 120, 130, 140])); near(rect(&s, k), want([160, 80, 180, 100]));

    // Escape puts everything back; nothing is left in the history.
    let steps = s.engine.edits;
    let was = px(&s, v);
    s.pick_group(g, false); s.go(Tool::Move); let f = s.box_now().unwrap(); s.place(Frame { c: f.c + vec2(5.0, 5.0), angle: 0.3, ..f }, false);
    s.undo();
    assert!(!s.engine.lifted() && s.engine.edits == steps && px(&s, v) == was);
}

#[test]
fn a_shape_that_stands_askew_keeps_its_look_in_a_group() {
    use smock::vector::Going;
    for geo in [Geo::Rect { round: 6.0 }, Geo::Ellipse, Geo::Poly { sides: 5, inner: 0.5 }] {
        let mut s = Shape::new(geo, Some([1.0; 3]), Some([0.0; 3]), 3.0); (s.c, s.half, s.angle) = ([60.0, 50.0], [30.0, 12.0], 0.4);
        for (half, angle) in [(vec2(80.0, 40.0), 0.0), (vec2(-40.0, 80.0), 1.1), (vec2(40.0, 40.0), -0.7), (vec2(-60.0, 60.0), 0.2)] {
            let g = Going { c0: vec2(50.0, 50.0), h0: vec2(40.0, 40.0), c: vec2(70.0, 90.0), half, angle };
            let mut t = s.clone(); t.carry(&g);
            // The corners of the outline go where the group's own movement puts them.
            let b = |s: &Shape| s.outline().unwrap().compute_tight_bounds().unwrap();
            let (mut lo, mut hi) = (Vec2::MAX, Vec2::MIN);
            let mut loose = s.clone(); loose.loosen();
            let Geo::Path { nodes, .. } = &loose.geo else { unreachable!() };
            for n in nodes { let p = g.point(n.p.into()); (lo, hi) = (lo.min(p), hi.max(p)); }
            let r = b(&t);
            // Points on the outline lie within the new outline's box, and straight shapes fill it.
            assert!(r.left() <= lo.x + 0.6 && r.top() <= lo.y + 0.6 && r.right() >= hi.x - 0.6 && r.bottom() >= hi.y - 0.6, "{half:?} {angle}");
            if matches!(s.geo, Geo::Poly { .. }) { assert!((r.left() - lo.x).abs() < 0.1 && (r.bottom() - hi.y).abs() < 0.1); }
        }
    }
}

fn draw(s: &mut Studio, from: Vec2, to: Vec2) {
    s.press(s.from_sheet(from), Button::Main, 1.0, 0.0);
    for i in 1..=12 { let u = i as f32 / 12.0; s.moved(s.from_sheet(from.lerp(to, u)), 1.0, i as f64 * 0.01); }
    s.release(s.from_sheet(to));
    s.engine.finish();
}

#[test]
fn a_locked_layer_keeps_still() {
    let Some(mut s) = studio() else { return };
    let a = blot(&mut s, [100, 80, 120, 100], [255, 0, 0, 255]);
    let b = blot(&mut s, [140, 100, 180, 120], [0, 255, 0, 255]);
    draw(&mut s, vec2(20.0, 20.0), vec2(300.0, 200.0)); assert!(rect(&s, b) != [140, 100, 180, 120]); s.undo();
    // A tap is a dot, even when no frame was drawn in between.
    let n = s.engine.edits; s.press(s.from_sheet(vec2(50.0, 50.0)), Button::Main, 1.0, 0.0); s.release(s.from_sheet(vec2(50.0, 50.0)));
    assert!(s.engine.edits > n && px(&s, b)[(50 * W + 50) * 4 + 3] > 200); s.undo();
    s.hold(b, true);
    assert!(s.held(b) && !s.held(a));
    let was = px(&s, b);
    let n = s.engine.state.layers.len();
    s.go(Tool::Brush); draw(&mut s, vec2(20.0, 20.0), vec2(300.0, 200.0));
    s.go(Tool::Eraser); draw(&mut s, vec2(150.0, 90.0), vec2(160.0, 130.0));
    s.go(Tool::Blend); draw(&mut s, vec2(150.0, 90.0), vec2(160.0, 130.0));
    s.go(Tool::Fill); s.fill_at(s.from_sheet(vec2(5.0, 5.0)), false); s.fill_picked();
    s.go(Tool::Gradient); draw(&mut s, vec2(5.0, 5.0), vec2(200.0, 200.0)); assert!(!s.apply_gradient());
    s.delete_part();
    s.drop_layer(b);
    s.merge(b);
    s.go(Tool::Move); assert!(s.box_now().is_none());
    s.select_all(); s.delete_part(); s.cut_selected(); s.select(None);
    assert_eq!(s.engine.state.layers.len(), n);
    assert!(px(&s, b) == was);
    // With others, only the free ones move.
    s.pick_layer(a); s.pick_also(b); s.go(Tool::Move);
    let f = s.box_now().unwrap(); s.place(Frame { c: f.c + vec2(10.0, 0.0), ..f }, false); s.go(Tool::Brush);
    assert!(px(&s, b) == was); assert_eq!(rect(&s, a), [110, 80, 130, 100]);
    // A copy is free; unlocked, everything works again; the file remembers.
    s.pick_layer(b); s.copy_layer(b); assert!(!s.held(s.engine.state.active));
    s.pick_layer(b); s.hold(b, false);
    s.go(Tool::Brush); draw(&mut s, vec2(20.0, 20.0), vec2(300.0, 200.0));
    assert!(!s.held(b) && s.engine.state.active == b && s.engine.state.sel.is_none());
    assert!(px(&s, b) != was);
}

#[test]
fn a_mirrored_view_changes_only_the_view() {
    let Some(mut s) = studio() else { return };
    s.sheet.pan = vec2(13.0, -7.0); s.sheet.angle = 0.3; s.sheet.zoom = 1.7;
    let (edits, p) = (s.engine.edits, vec2(40.0, 60.0));
    let at = s.from_sheet(p);
    s.flip_view();
    let q = s.from_sheet(p);
    assert!((q.x - (W as f32 - at.x)).abs() < 1e-2 && (q.y - at.y).abs() < 1e-2, "{at} {q}");
    assert!(s.to_sheet(q).distance(p) < 1e-2);
    s.fit(false); assert!(s.sheet.flip);
    s.flip_view(); assert!(!s.sheet.flip && s.engine.edits == edits);
}

/// Every brush: leaves something, stays near the line, obeys symmetry, a locked transparency and the selection, erases, and can be undone.
#[test]
fn every_brush_behaves() {
    let Some(mut s) = studio() else { return };
    let base = blot(&mut s, [0, 0, 160, 240], [120, 130, 140, 255]);
    for (i, k) in BRUSHES.iter().enumerate() {
        s.take_brush(i);
        let mut b = k.brush; b.size = if b.tip == Tip::Pixel { 5.0 } else { 36.0 }; b.steady = 0.0;
        let ink = || Ink { color: [0.9, 0.3, 0.2], pattern: None };
        let line = |s: &mut Studio, mode: Mode| {
            s.engine.stroke_begin(b, ink(), mode, None);
            let t: Vec<Touch> = (0..=40).map(|i| { let u = i as f32 / 40.0; Touch { at: vec2(60.0 + 50.0 * u, 120.0 + 20.0 * (u * 6.0).sin()), p: 0.2 + 0.8 * u, t: i as f64 * 0.01 } }).collect();
            for c in t.chunks(7) { s.engine.stroke_flat(c); s.engine.stroke_flush(); }
            s.engine.stroke_end();
        };
        // On an empty layer.
        s.pick_layer(base); s.add_layer();
        let id = s.engine.state.active;
        line(&mut s, Mode::Paint);
        let p = px(&s, id);
        let on = p.chunks_exact(4).filter(|p| p[3] > 40).count();
        assert!(on > 60, "{} leaves {on} pixels", k.name);
        let r = rect_any(&p);
        assert!(r[0] >= 4 && r[1] >= 24 && r[2] <= 190 && r[3] <= 216, "{} strays to {r:?}", k.name);
        s.undo(); assert!(px(&s, id).iter().all(|v| *v == 0), "{} undone", k.name);
        // The same line twice is not necessarily the same picture, but with symmetry both sides match.
        s.engine.mirror.x = true;
        line(&mut s, Mode::Paint);
        let p = px(&s, id);
        let (mut l, mut r) = (0u32, 0u32);
        for (i, p) in p.chunks_exact(4).enumerate() { if i % W < W / 2 { l += p[3] as u32 } else { r += p[3] as u32 } }
        assert!(r > 0 && (l as f32 / r as f32 - 1.0).abs() < if b.tip == Tip::Spray { 0.2 } else { 0.08 }, "{}: {l} {r}", k.name);
        s.engine.mirror.x = false;
        // With locked transparency paint stays where paint was; nothing new appears.
        s.pick_layer(base); let before = px(&s, base);
        s.engine.change("Lock transparency", |st| st.edit(base).unwrap().lock = true);
        line(&mut s, Mode::Paint);
        let p = px(&s, base);
        assert!(p.chunks_exact(4).zip(before.chunks_exact(4)).all(|(a, b)| a[3] == b[3]) && p != before, "{} on locked transparency", k.name);
        s.undo(); s.undo();
        line(&mut s, Mode::Erase);
        let p = px(&s, base);
        assert!(p.chunks_exact(4).zip(before.chunks_exact(4)).all(|(a, b)| a[3] <= b[3] && (a[3] < 250 || a[..3] == b[..3])) && p != before, "{} erases", k.name);
        s.undo(); assert!(px(&s, base) == before);
        s.pick_layer(id); s.drop_layer(id);
    }
}
fn rect_any(p: &[u8]) -> [usize; 4] {
    let on: Vec<(usize, usize)> = (0..W * H).filter(|i| p[i * 4 + 3] > 8).map(|i| (i % W, i / W)).collect();
    [on.iter().map(|p| p.0).min().unwrap(), on.iter().map(|p| p.1).min().unwrap(), on.iter().map(|p| p.0).max().unwrap() + 1, on.iter().map(|p| p.1).max().unwrap() + 1]
}
