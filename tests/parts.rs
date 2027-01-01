//! Cutting a drawing into parts and sending them to Ply, through the same calls the buttons make.
use smock::{engine::{doc::{Blend, Selection, State}, parts}, gpu::Gpu, studio::{Studio, Tool, settings::Settings, cut::Doubt}};
use glam::{Vec2, vec2};
use std::{path::PathBuf, rc::Rc, sync::Arc};

const W: usize = 400;
const H: usize = 300;
fn studio() -> Option<Studio> {
    let gpu = match Gpu::new(Gpu::instance(Gpu::ways()[0]), None) {
        Ok(g) => g,
        Err(e) if std::env::var_os("SMOCK_REQUIRE_GPU_TESTS").is_none() => { eprintln!("GPU unavailable; skipping: {e}"); return None; }
        Err(e) => panic!("GPU required: {e}"),
    };
    let mut s = Studio::new(gpu, wgpu::TextureFormat::Rgba8Unorm, Settings::default(), Arc::new(|| {}));
    s.new_picture(W as u32, H as u32, false, false);
    // One pixel of the window for one of the picture.
    s.sheet_area = Some([0.0, 0.0, W as f32, H as f32]);
    s.sheet = smock::view::Sheet::fit([0.0, 0.0, W as f32, H as f32], vec2(W as f32, H as f32), 0.0);
    Some(s)
}
type Rgba = [u8; 4];
fn pic(f: impl Fn(usize, usize) -> Option<Rgba>) -> Vec<u8> { (0..W * H).flat_map(|i| f(i % W, i / W).unwrap_or_default()).collect() }
/// A body, an arm to the right with a hand at its end, and a head, all on one layer.
fn figure(x: usize, y: usize) -> Option<Rgba> {
    let (x, y) = (x as i32, y as i32);
    if (100..200).contains(&x) && (100..260).contains(&y) { return Some([60, 120, 200, 255]); }
    if (200..330).contains(&x) && (130..160).contains(&y) { return Some(if x < 290 { [60, 120, 200, 255] } else { [230, 180, 140, 255] }); }
    if (x - 150).pow(2) + (y - 60).pow(2) < 42 * 42 { return Some([230, 180, 140, 255]); }
    None
}
fn paint(s: &mut Studio, px: &[u8]) { let c = Rc::new(s.engine.cels_from(px)); s.engine.change("Paint", |st| st.layer_mut().unwrap().cels = c); }
/// Draws a line around a box with the scissors, as the pen does.
fn around(s: &mut Studio, x0: f32, y0: f32, x1: f32, y1: f32) {
    s.go(Tool::Cut);
    let c = [vec2(x0, y0), vec2(x1, y0), vec2(x1, y1), vec2(x0, y1), vec2(x0, y0)].map(|p| s.from_sheet(p));
    let line: Vec<Vec2> = c.windows(2).flat_map(|w| (0..20).map(|i| w[0].lerp(w[1], i as f32 / 20.0)).collect::<Vec<_>>()).collect();
    use smock::studio::hand::Button;
    s.press(line[0], Button::Main, 1.0, 0.0);
    for p in &line[1..] { s.moved(*p, 1.0, 0.0); }
    s.release(*line.last().unwrap());
}
fn same(a: &[u8], b: &[u8]) { let bad = a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(a, b)| a[3].abs_diff(b[3]) > 2 || a[3] > 5 && (0..3).any(|k| a[k].abs_diff(b[k]) > 3)).count(); assert_eq!(bad, 0, "{bad} pixels differ"); }
fn layer(s: &Studio, name: &str) -> Rc<smock::engine::doc::Layer> { s.engine.state.layers.iter().find(|l| l.name == name).unwrap_or_else(|| panic!("no layer {name}: {:?}", s.engine.state.layers.iter().map(|l| &l.name).collect::<Vec<_>>())).clone() }
fn name(s: &mut Studio, n: &str) { let c = s.cutting.as_mut().expect("a part was cut"); c.name = n.into(); s.recut(true); }
fn temp(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("smock-parts-{}-{n}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
fn wait(s: &mut Studio) { let t = std::time::Instant::now(); while !s.jobs.is_empty() || s.saving { s.tick(); std::thread::sleep(std::time::Duration::from_millis(5)); assert!(t.elapsed().as_secs() < 30); } s.tick(); }

#[test]
fn a_figure_comes_apart_and_looks_the_same() {
    let Some(mut s) = studio() else { return };
    paint(&mut s, &pic(figure));
    let whole = s.engine.picture();
    let steps = s.engine.steps().0;
    around(&mut s, 200.0, 110.0, 345.0, 180.0);
    same(&s.engine.picture(), &whole);
    name(&mut s, "Arm");
    // Named, turned about and given another reach: still one step back.
    for (front, reach) in [(false, 30.0), (true, 0.0), (true, 22.0)] { let c = s.cutting.as_mut().unwrap(); (c.front, c.reach) = (front, reach); s.recut(true); same(&s.engine.picture(), &whole); }
    assert_eq!(s.engine.steps().0, steps + 1);
    let arm = layer(&s, "Arm");
    let body = layer(&s, "Body");
    let j = Vec2::from(arm.joint.unwrap());
    assert!(j.distance(vec2(200.0, 145.0)) < 2.0, "{j}");
    assert_eq!(s.engine.state.parent(arm.id), Some(body.id));
    // The scissors stay on the body, the hand is found on the arm all the same, and it hangs on it.
    assert_eq!(s.engine.state.active, body.id);
    around(&mut s, 290.0, 110.0, 345.0, 180.0);
    name(&mut s, "Hand");
    assert_eq!(s.engine.state.parent(layer(&s, "Hand").id), Some(arm.id));
    same(&s.engine.picture(), &whole);
    s.engine.state.active = body.id;
    around(&mut s, 95.0, 5.0, 205.0, 100.0);
    name(&mut s, "Head");
    same(&s.engine.picture(), &whole);
    assert!(s.engine.state.valid_structure());
    // All of it back, and forth again.
    for _ in 0..3 { s.undo(); }
    assert_eq!(s.engine.state.layers.len(), 1);
    same(&s.engine.picture(), &whole);
    for _ in 0..3 { s.redo(); }
    assert_eq!(s.engine.state.layers.len(), 4);
    same(&s.engine.picture(), &whole);
}
#[test]
fn a_hand_cut_first_hangs_on_the_arm_later() {
    let Some(mut s) = studio() else { return };
    paint(&mut s, &pic(figure));
    around(&mut s, 290.0, 110.0, 345.0, 180.0); name(&mut s, "Hand");
    around(&mut s, 200.0, 110.0, 345.0, 180.0);
    if s.cutting.is_none() { let b = layer(&s, "Body").id; s.pick_layer(b); around(&mut s, 200.0, 110.0, 345.0, 180.0); }
    name(&mut s, "Arm");
    let st = &s.engine.state;
    assert_eq!(st.parent(layer(&s, "Hand").id), Some(layer(&s, "Arm").id));
    assert_eq!(st.parent(layer(&s, "Arm").id), Some(layer(&s, "Body").id));
}
#[test]
fn several_layers_and_paper_are_asked_about() {
    let Some(mut s) = studio() else { return };
    paint(&mut s, &pic(figure));
    s.add_layer();
    paint(&mut s, &pic(|x, y| (figure(x, y).is_some() && (x / 4 + y / 4) % 3 == 0).then_some([20, 20, 30, 180])));
    let whole = s.engine.picture();
    around(&mut s, 200.0, 110.0, 345.0, 180.0);
    assert!(s.cutting.is_none());
    assert_eq!(s.cut_ask.as_ref().unwrap().what, Doubt::Layers(2));
    s.cut_answer(true);
    same(&s.engine.picture(), &whole);
    assert_eq!(s.parts(), 2);
    assert!(s.engine.state.valid_structure());

    let Some(mut s) = studio() else { return };
    paint(&mut s, &pic(|x, y| Some(figure(x, y).unwrap_or([255; 4]))));
    around(&mut s, 200.0, 110.0, 345.0, 180.0);
    assert_eq!(s.cut_ask.as_ref().unwrap().what, Doubt::Paper);
    s.cut_answer(true);
    same(&s.engine.picture(), &pic(figure));
    assert_eq!(s.parts(), 2);
    // Nothing there, and all of it: no cut, no harm.
    let n = s.engine.steps();
    around(&mut s, 5.0, 200.0, 60.0, 280.0);
    assert_eq!(s.engine.steps(), n);
}
#[test]
fn a_selection_is_cut_and_pasted_in_place() {
    let Some(mut s) = studio() else { return };
    paint(&mut s, &pic(figure));
    let whole = s.engine.picture();
    let sel = |s: &mut Studio| { let m = (0..W * H).map(|i| if i % W >= 200 { 255 } else { 0 }).collect(); s.select(Selection::new(W as u32, H as u32, m)); };
    sel(&mut s);
    s.cut_selected();
    same(&s.engine.picture(), &whole);
    assert!(s.engine.state.layers.len() == 2 && s.engine.state.sel.is_none());
    s.undo();
    assert!(s.engine.state.sel.is_some());
    // Ctrl+X, Ctrl+V.
    let (w, h, px) = s.cut_out().unwrap();
    s.delete_part();
    s.paste("Pasted", w, h, &px);
    s.settle_down();
    same(&s.engine.picture(), &whole);
    // A picture from elsewhere still comes to the middle.
    s.paste("Other", 20, 20, &[200; 1600]);
    let f = s.frame.unwrap();
    assert_eq!(f.c, vec2(W as f32, H as f32) * 0.5);
    s.settle_down();
    // Ctrl+J takes only what is selected.
    let b = s.engine.state.layers[0].id; s.pick_layer(b);
    let m = (0..W * H).map(|i| if i % W < 150 { 255 } else { 0 }).collect(); s.select(Selection::new(W as u32, H as u32, m));
    let n = s.engine.state.layers.len();
    s.copy_layer(b);
    assert_eq!(s.engine.state.layers.len(), n + 1);
}
#[test]
fn ply_gets_every_part_with_its_joint() {
    let Some(mut s) = studio() else { return };
    unsafe { std::env::set_var("SMOCK_PLY", "/nowhere"); std::env::set_var("SMOCK_RESCUE", "100000"); }
    let dir = temp("send");
    paint(&mut s, &pic(figure));
    around(&mut s, 200.0, 110.0, 345.0, 180.0); name(&mut s, "Arm");
    // A shadow over everything and a wash clipped to the body belong to what they lie on.
    let b = layer(&s, "Body").id; s.pick_layer(b);
    s.add_layer(); paint(&mut s, &pic(|x, _| (x < 150).then_some([255, 0, 0, 255])));
    let c = s.engine.state.active; s.layer(c, "Clip", |l| l.clip = true);
    let top = s.engine.state.layers.last().unwrap().id; s.pick_layer(top);
    s.add_layer(); paint(&mut s, &pic(|_, _| Some([128, 128, 128, 255])));
    let c = s.engine.state.active; s.layer(c, "Blend", |l| l.blend = Blend::Multiply);
    s.engine.change("Hidden sketch", |st: &mut State| { st.add("Sketch").visible = false; });
    let path = dir.join("Nhân vật.smock");
    unsafe { std::env::set_var("SMOCK_CHOOSE", &path); }
    s.send_to_ply();
    let t = std::time::Instant::now();
    let out = smock::studio::ply::folder(&path).join("manifest.json");
    while !out.exists() { s.tick(); std::thread::sleep(std::time::Duration::from_millis(5)); assert!(t.elapsed().as_secs() < 30, "never sent"); }
    wait(&mut s);
    let read = || -> serde_json::Value { serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap() };
    let m = read();
    assert_eq!((m["schema"].as_str(), m["version"].as_u64(), m["canvas"]["width"].as_u64()), (Some("ply.smock.assets"), Some(1), Some(W as u64)));
    let a = m["assets"].as_array().unwrap();
    assert_eq!(a.iter().map(|a| a["name"].as_str().unwrap()).collect::<Vec<_>>(), ["Body", "Arm"]);
    assert_eq!(a[1]["parent"], a[0]["id"]);
    assert!(a[1]["joint"][0].as_f64().unwrap().abs_diff(200.0) < 2.5);
    let open = |a: &serde_json::Value| smock::io::picture(&std::fs::read(out.parent().unwrap().join(a["image"].as_str().unwrap())).unwrap(), 4096).unwrap();
    let (w, h, px) = open(&a[0]);
    assert_eq!((w as u64, h as u64), (a[0]["width"].as_u64().unwrap(), a[0]["height"].as_u64().unwrap()));
    // Half as light as red, and as blue on the other side.
    let at = |x: u64, y: u64| { let i = ((y - a[0]["y"].as_u64().unwrap()) * w as u64 + x - a[0]["x"].as_u64().unwrap()) as usize * 4; [px[i], px[i + 1], px[i + 2], px[i + 3]] };
    let near = |a: Rgba, b: Rgba| assert!((0..4).all(|i| a[i].abs_diff(b[i]) < 4), "{a:?} {b:?}");
    near(at(120, 200), [128, 0, 0, 255]);
    near(at(180, 200), [30, 60, 100, 255]);
    // Sent again after a change: the same parts, a new picture, and the old one is gone.
    let first = a[0]["image"].as_str().unwrap().to_string();
    s.pick_layer(b); paint(&mut s, &pic(|x, y| figure(x, y).filter(|_| x < 200).map(|_| [10, 200, 10, 255])));
    s.send_to_ply(); wait(&mut s);
    let m2 = read();
    assert_ne!(m2["assets"][0]["image"].as_str().unwrap(), first);
    assert_eq!(m2["assets"][0]["id"], m["assets"][0]["id"]);
    assert!(!out.parent().unwrap().join(&first).exists());
    assert_eq!(std::fs::read_dir(out.parent().unwrap().join("textures")).unwrap().count(), 2);
    // The file remembers joints and what hangs on what.
    s.save(None); wait(&mut s);
    let arm = layer(&s, "Arm");
    s.open(&path);
    let l = layer(&s, "Arm");
    assert_eq!((l.joint, l.parent), (arm.joint, arm.parent));
    std::fs::remove_dir_all(dir).unwrap();
}
trait Diff { fn abs_diff(self, o: f64) -> f64; } impl Diff for f64 { fn abs_diff(self, o: f64) -> f64 { (self - o).abs() } }
#[test]
fn parts_drawn_apart_find_their_joints() {
    let Some(mut s) = studio() else { return };
    paint(&mut s, &pic(|x, y| ((100..200).contains(&x) && (100..260).contains(&y)).then_some([60, 120, 200, 255])));
    let first = s.engine.state.active; s.layer(first, "Name", |l| l.name = "Torso".into());
    s.add_layer(); paint(&mut s, &pic(|x, y| ((180..330).contains(&x) && (130..160).contains(&y)).then_some([200, 120, 60, 255]))); let a = s.engine.state.active; s.layer(a, "Name", |l| l.name = "Arm".into());
    s.add_layer(); paint(&mut s, &pic(|x, y| ((310..380).contains(&x) && (120..170).contains(&y)).then_some([230, 180, 140, 255]))); let h = s.engine.state.active; s.layer(h, "Name", |l| l.name = "Hand".into());
    s.find_joints();
    let st = &s.engine.state;
    // The arm touches both, so it may be the middle of it all; what matters is one tree without a loop.
    let roots = st.layers.iter().filter(|l| st.parent(l.id).is_none()).count();
    assert_eq!(roots, 1);
    let pairs: Vec<(u32, u32)> = st.layers.iter().filter_map(|l| Some((l.id, st.parent(l.id)?))).collect();
    assert!(pairs.iter().all(|(a_, b)| *a_ == a || *b == a), "the torso and the hand both hang on the arm or hold it");
    assert!(st.layers.iter().all(|l| l.joint.is_some()));
    // Moving a whole part takes its joint along.
    let j = Vec2::from(layer(&s, "Hand").joint.unwrap());
    s.pick_layer(h); s.go(Tool::Move);
    let mut f = s.frame.unwrap(); f.c += vec2(0.0, 40.0); s.place(f, false); s.settle_down();
    assert!(Vec2::from(layer(&s, "Hand").joint.unwrap()).distance(j + vec2(0.0, 40.0)) < 1.0);
    assert!(parts::around(&pic(figure), W, H).is_some());
}
#[test]
fn looking_at_one_layer_changes_nothing() {
    let Some(mut s) = studio() else { return };
    paint(&mut s, &pic(figure));
    around(&mut s, 200.0, 110.0, 345.0, 180.0); name(&mut s, "Arm");
    let whole = s.engine.picture();
    let n = s.engine.edits;
    s.look_behind(true);
    let ctx = egui::Context::default();
    s.stripes(&ctx);
    assert!(s.hidden.as_ref().unwrap().3 > 50);
    s.engine.update();
    let shown = s.gpu.read(&s.engine.comp.color, 0, 0, 0, 0, W as u32, H as u32);
    assert_eq!(shown[(145 * W + 320) * 4 + 3], 0, "the arm is away");
    assert!(shown[(145 * W + 150) * 4 + 3] > 250);
    same(&s.engine.picture(), &whole);
    s.look_behind(false);
    s.engine.update();
    assert!(s.gpu.read(&s.engine.comp.color, 0, 0, 0, 0, W as u32, H as u32)[(145 * W + 320) * 4 + 3] > 250);
    assert_eq!(s.engine.edits, n);
}
