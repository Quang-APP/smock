use smock::mesh::*;
use glam::*;
fn main() {
    let p = std::env::args().nth(1).unwrap();
    let m = glb::load(p.as_ref()).unwrap();
    println!("{} tris {} parts {:?} uv {:?}", m.name, m.len(), m.parts, m.uv_state());
    let t = std::time::Instant::now();
    let u = unwrap::unwrap(&m);
    let (_, n) = u.islands();
    println!("unwrap {:?} pieces {n} {:?}", t.elapsed(), u.uv_state());
    let size = 1024.0;
    let d: Vec<f32> = (0..u.len()).map(|t| u.density(t, Vec2::splat(size))).collect();
    let mut s = d.clone(); s.sort_by(f32::total_cmp);
    println!("density {} {} {}", s[s.len()/50], s[s.len()/2], s[s.len()*49/50]);
    let area: f32 = u.uv.iter().map(|t| (t[1]-t[0]).perp_dot(t[2]-t[0]).abs()*0.5).sum();
    println!("filled {:.0}%", area*100.0);
    let own = u.owners(1024, 1024);
    let isl = u.islands();
    let mut px = vec![255u8; 1024*1024*4];
    for (i, o) in own.iter().enumerate() { if *o != u32::MAX { let k = isl.0[*o as usize]; let f = u.face_normal(*o as usize); let c = [(k*97%200) as f32+55.0, (k*57%200) as f32+55.0, (k*31%200) as f32+55.0]; let s = 0.75 + 0.25*f.dot(vec3(0.3,0.8,0.5)); for j in 0..3 { px[i*4+j] = (c[j]*s) as u8; } } }
    let mut e = png::Encoder::new(std::fs::File::create("/tmp/fold.png").unwrap(), 1024, 1024);
    e.set_color(png::ColorType::Rgba); e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(&px).unwrap();
    let t = std::time::Instant::now(); let _ = u.seams(2048,2048); println!("seams {:?}", t.elapsed());
    let t = std::time::Instant::now(); let _ = u.places(2048,2048); println!("places {:?}", t.elapsed());
    let t = std::time::Instant::now(); let c = bake::creases(&u, 2048,2048, 0.35, &|_| {}); println!("creases {:?} min {}", t.elapsed(), c.iter().cloned().fold(1.0, f32::min));
    let g = glb::save(&u, &glb::Maps { color: vec![1,2,3], ..Default::default() }).unwrap();
    let b = glb::parse("x", &g, None).unwrap();
    assert_eq!(b.len(), u.len());
    for t in 0..b.len() { for c in 0..3 { assert!(b.uv[t][c].distance(u.uv[t][c]) < 1e-6); assert!(b.corners(t)[c].distance(u.corners(t)[c]) < 1e-5); } }
    println!("roundtrip ok {}", g.len());
}
