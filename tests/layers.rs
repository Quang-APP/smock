use smock::{engine::{Engine, Ink, Mode, brush::{Brush, Tip, Touch}, doc::State, pool::Cel}, gpu::Gpu};
use glam::vec2;
use std::{rc::Rc, sync::Arc};

fn solid(s: &mut State, name: &str, rgba: [u8;4]) -> u32 {
    let n = s.count();
    let l = s.add(name);
    l.cels = Rc::new(vec![Cel::Solid(rgba);n]);
    l.id
}
fn order(s: &State) -> Vec<u32> { s.layers.iter().map(|l| l.id).collect() }

#[test]
fn group_and_mask_structure() {
    let mut s = State::new(128,128);
    let a = solid(&mut s,"skin",[255,0,0,255]);
    let b = solid(&mut s,"shirt",[0,0,255,255]);
    let c = solid(&mut s,"pattern",[0,255,0,255]);
    let g = s.new_group(b,"clothes").unwrap();
    s.assign_group(c,Some(g));
    let m = s.add_mask(c,"mask").unwrap();
    assert!(s.valid_structure());
    assert_eq!(order(&s),vec![a,b,c,m]);
    assert_eq!(s.layers[s.index(m).unwrap()].group,Some(g));
    assert_eq!(s.add_mask(c,"another").unwrap(),m);
    s.active = m;
    let d = s.add("seam").id;
    assert_eq!(order(&s),vec![a,b,c,m,d]);
    assert_eq!(s.layers[s.index(d).unwrap()].group,Some(g));
    s.duplicate(c,"copy");
    let cp=s.active;
    let mp=s.mask_for(cp).unwrap();
    assert_eq!(order(&s),vec![a,b,c,m,cp,mp,d]);
    assert!(s.valid_structure());
    s.assign_group(c,None);
    assert_eq!(order(&s),vec![a,b,cp,mp,d,c,m]);
    assert!(s.valid_structure());
    s.move_group(g,false);
    assert_eq!(order(&s),vec![b,cp,mp,d,a,c,m]);
    s.move_pair(c,0);
    assert_eq!(order(&s),vec![c,m,b,cp,mp,d,a]);
    assert_eq!(s.layers[s.index(c).unwrap()].group,Some(g));
    assert!(s.valid_structure());
    s.remove(cp);
    assert!(s.index(cp).is_none() && s.index(mp).is_none());
    s.remove(m);
    assert!(s.mask_for(c).is_none());
    s.ungroup(g);
    assert!(s.groups.is_empty() && s.valid_structure());
    assert_eq!(s.paint_count(),4);
    s.remove(c); s.remove(b); s.remove(d); s.remove(a);
    assert_eq!(s.paint_count(),1);
    assert!(s.valid_structure());
}

#[test]
fn group_invalidation_and_mask_association() {
    let mut s = State::new(256,128);
    let owner=solid(&mut s,"shape",[1,2,3,255]);
    let mask=s.add_mask(owner,"mask").unwrap();
    let mut t=s.clone();
    Rc::make_mut(&mut t.edit(mask).unwrap().cels)[0]=Cel::Solid([0,0,0,255]);
    assert_eq!(s.changed(&t),Some(vec![true,false]));
    s=t.clone();
    t.edit(mask).unwrap().visible=false;
    assert!(s.changed(&t).is_none());
    let g=t.new_group(owner,"group").unwrap();
    s=t.clone();
    t.group_mut(g).unwrap().opacity=0.2;
    assert_eq!(s.changed(&t),Some(vec![true,true]));
    assert!(t.valid_structure());
    // A malformed file may not associate its mask with an unrelated owner.
    t.edit(mask).unwrap().mask_of=Some(98765);
    assert!(!t.valid_structure());
}

fn gpu() -> Option<Arc<Gpu>> {
    match Gpu::new(Gpu::instance(Gpu::ways()[0]),None) {
        Ok(g)=>Some(g),
        Err(e) if std::env::var_os("SMOCK_REQUIRE_GPU_TESTS").is_none()=>{eprintln!("GPU unavailable; skipping GPU layer checks: {e}");None},
        Err(e)=>panic!("GPU required: {e}"),
    }
}
fn pixel(px:&[u8],w:usize,x:usize,y:usize)->[u8;4] { px[(y*w+x)*4..(y*w+x)*4+4].try_into().unwrap() }
fn near(actual:[u8;4],expected:[u8;4]) { for (a,b) in actual.into_iter().zip(expected) { assert!(a.abs_diff(b)<=2,"{actual:?} differs from {expected:?}"); } }
#[test]
fn gpu_mask_group_blending_history_and_file_roundtrip() {
    let Some(gpu)=gpu() else {return};
    // Red base, blue and green fully overlapping children of one group.
    let (w,h)=(128,64);
    let mut e=Engine::new(gpu.clone(),w,h);
    solid(&mut e.state,"red",[255,0,0,255]);
    let blue=solid(&mut e.state,"blue",[0,0,255,255]);
    let group=e.state.new_group(blue,"clothes").unwrap();
    let green=solid(&mut e.state,"green",[0,255,0,255]);
    e.state.edit(green).unwrap().mat.on=true;
    e.state.edit(green).unwrap().mat.metal=1.0;
    e.state.edit(green).unwrap().mat.raise=1.0;
    e.state.group_mut(group).unwrap().opacity=0.5;
    e.update();
    let image=e.picture();
    near(pixel(&image,w as usize,2,2),[128,128,0,255]); // one aggregate opacity, not per-child
    let mat=gpu.read(&e.comp.mat,0,0,0,0,w,h);
    assert!(pixel(&mat,w as usize,2,2)[2].abs_diff(128)<3);
    let m=e.state.add_mask(green,"mask").unwrap();
    let selection=(0..h).flat_map(|_|(0..w).map(|x| if x<w/2 {255} else {0})).collect::<Vec<u8>>();
    let black=Ink {color:[0.0;3],pattern:None};
    let white=Ink {color:[1.0;3],pattern:None};
    e.fill("Hide with mask",&selection,&black,1.0,false);
    assert_eq!(e.state.active,m);
    e.update();
    let px=e.picture();
    near(pixel(&px,w as usize,10,10),[128,0,128,255]);
    near(pixel(&px,w as usize,100,10),[128,128,0,255]);
    let preview=gpu.read(&e.comp.color,0,0,0,0,w,h);
    assert_eq!(px,preview);
    let material=gpu.read(&e.comp.mat,0,0,0,0,w,h);
    assert_eq!(pixel(&material,w as usize,10,10)[2],0);
    assert!(pixel(&material,w as usize,100,10)[2].abs_diff(128)<3);
    assert!(e.state.edit(green).unwrap().cels.iter().all(|c| matches!(c,Cel::Solid([0,255,0,255]))));
    e.undo();
    near(pixel(&e.picture(),w as usize,10,10),[128,128,0,255]);
    e.redo();
    near(pixel(&e.picture(),w as usize,10,10),[128,0,128,255]);
    // Actual brush (not just direct fill) reveals a point of previously hidden paint.
    let mut brush=Brush::new(Tip::Round,20.0);
    brush.size=20.0; brush.opacity=1.0; brush.flow=1.0;
    e.stroke_begin(brush,white.clone(),Mode::Paint,None);
    e.stroke_flat(&[Touch{at:vec2(20.0,20.0),p:1.0,t:0.0}]);
    e.stroke_end();
    let px=e.picture();
    near(pixel(&px,w as usize,20,20),[128,128,0,255]);
    near(pixel(&px,w as usize,3,3),[128,0,128,255]);
    e.change("Bypass mask",|s|s.edit(m).unwrap().visible=false);
    near(pixel(&e.picture(),w as usize,3,3),[128,128,0,255]);
    e.undo();
    near(pixel(&e.picture(),w as usize,3,3),[128,0,128,255]);
    e.change("Hide group",|s|s.group_mut(group).unwrap().visible=false);
    near(pixel(&e.picture(),w as usize,100,10),[255,0,0,255]);
    e.undo();
    // Round trip actual GPU-painted mask tiles, group properties and alpha.
    e.settle();
    let original=e.picture();
    let path=std::env::temp_dir().join(format!("smock-layer-test-{}.smock",std::process::id()));
    let packed=smock::io::gather(&e.state,&mut Default::default(),serde_json::Value::Null);
    smock::io::write(&path,&packed).unwrap();
    let raw=std::fs::read(&path).unwrap();
    assert_eq!(&raw[..8],b"SMOCK\x02\0\0");
    let (next,_,_)=smock::io::read(&path,&e.pool).unwrap();
    assert!(next.valid_structure());
    assert_eq!(next.groups,e.state.groups);
    assert_eq!(next.mask_for(green),Some(m));
    e.load(next);
    assert_eq!(e.picture(),original);
    // A standalone mask can make transparent and partly transparent pixels;
    // the original straight color remains unchanged. Erasing a mask reveals it.
    e.load(State::new(16,16));
    let red = solid(&mut e.state,"red",[255,0,0,255]);
    let mask = e.state.add_mask(red,"mask").unwrap();
    let all=vec![255;16*16];
    e.fill("Hide all",&all,&black,1.0,false);
    near(pixel(&e.picture(),16,3,3),[0,0,0,0]);
    e.change("Mask strength",|s|s.edit(mask).unwrap().opacity=0.5);
    near(pixel(&e.picture(),16,3,3),[255,0,0,128]);
    e.change("Mask strength",|s|s.edit(mask).unwrap().opacity=1.0);
    let gray=Ink{color:[0.5;3],pattern:None};
    e.fill("Mask gray",&all,&gray,1.0,false);
    near(pixel(&e.picture(),16,3,3),[255,0,0,128]);
    e.fill("Erase mask",&all,&black,1.0,true);
    near(pixel(&e.picture(),16,3,3),[255,0,0,255]);
    // Save a genuinely legacy header/JSON that omits all new fields, then open.
    let mut legacy=State::new(4,4);
    solid(&mut legacy,"legacy",[200,100,30,255]);
    let packed=smock::io::gather(&legacy,&mut Default::default(),serde_json::Value::Null);
    smock::io::write(&path,&packed).unwrap();
    let raw=std::fs::read(&path).unwrap();
    assert_eq!(&raw[..8],b"SMOCK\x01\0\0");
    let n=u64::from_le_bytes(raw[8..16].try_into().unwrap()) as usize;
    let mut json:serde_json::Value=serde_json::from_slice(&raw[16..16+n]).unwrap();
    json.as_object_mut().unwrap().remove("groups");
    for item in json["layers"].as_array_mut().unwrap() { let obj=item.as_object_mut().unwrap();obj.remove("group");obj.remove("mask_of"); }
    let json=serde_json::to_vec(&json).unwrap();
    let mut legacy=raw[..8].to_vec();
    legacy.extend_from_slice(&(json.len() as u64).to_le_bytes());
    legacy.extend_from_slice(&json);
    legacy.extend_from_slice(&raw[16+n..]);
    std::fs::write(&path,legacy).unwrap();
    let (legacy,_,_)=smock::io::read(&path,&e.pool).unwrap();
    e.load(legacy);
    near(pixel(&e.picture(),4,1,1),[200,100,30,255]);
    std::fs::remove_file(path).unwrap();
}

#[test]
#[ignore = "manual GPU performance probe"]
fn layer_repaint_benchmark() {
    let Some(gpu)=gpu() else{return};
    let mut e=Engine::new(gpu.clone(),2048,2048);
    let mut ids=Vec::new();
    for i in 0..24 {
        let owner=solid(&mut e.state,"paint",[(i*9) as u8,120,150,210]);
        ids.push(owner);
    }
    fn run(e:&mut Engine,gpu:&Gpu,id:u32) -> (f64,f64) {
        e.update();gpu.wait();
        let mut times=vec![];
        for i in 0..45 {
            let start=std::time::Instant::now();
            Rc::make_mut(&mut e.state.edit(id).unwrap().cels)[0]=Cel::Solid([i as u8,130,160,200]);
            let dirty=e.update();
            assert_eq!(dirty.iter().filter(|v|**v).count(),1);
            gpu.wait();
            if i>=5 {times.push(start.elapsed().as_secs_f64()*1000.0);}
        }
        times.sort_by(f64::total_cmp);
        (times[times.len()/2],times[times.len()*95/100])
    }
    let plain=run(&mut e,&gpu,ids[23]);
    let group=e.state.new_group(ids[8],"group").unwrap();
    for id in &ids[9..] {e.state.assign_group(*id,Some(group));}
    let mask=e.state.add_mask(ids[23],"mask").unwrap();
    let count=e.state.count();
    e.state.edit(mask).unwrap().cels=Rc::new(vec![Cel::Solid([128,128,128,255]);count]);
    let extended=run(&mut e,&gpu,ids[23]);
    let repeat=run(&mut e,&gpu,ids[23]);
    e.state.remove(mask);e.state.ungroup(group);
    let plain2=run(&mut e,&gpu,ids[23]);
    println!("2048x2048, 24 layers, one dirty 128x128 tile, resident GPU synchronized: plain p50/p95={plain:?} and {plain2:?} ms; group + mask {extended:?} and {repeat:?} ms");
}

#[test]
fn studio_merge_preserves_alpha_and_hidden_fill_is_noop(){
    let Some(gpu)=gpu() else{return};
    let mut st=smock::studio::Studio::new(gpu,wgpu::TextureFormat::Rgba8Unorm,smock::studio::settings::Settings::default(),Arc::new(||{}));
    let mut s=State::new(8,8);let lower=solid(&mut s,"lower",[0,0,255,255]);s.edit(lower).unwrap().opacity=0.5;
    let upper=solid(&mut s,"upper",[255,0,0,255]);st.engine.load(s);
    let before=st.engine.picture();assert!(st.can_merge(upper));st.merge(upper);let after=st.engine.picture();
    near(pixel(&before,8,3,3),pixel(&after,8,3,3));assert_eq!(st.engine.state.layers.len(),1);
    st.engine.undo();st.engine.state.edit(upper).unwrap().visible=false;st.engine.state.active=upper;
    let old=st.engine.state.layer().unwrap().cels.clone();let edits=st.engine.edits;
    st.engine.fill("Fill",&vec![255;64],&smock::engine::Ink{color:[0.,1.,0.],pattern:None},1.,false);
    assert!(Rc::ptr_eq(&old,&st.engine.state.layer().unwrap().cels));assert_eq!(st.engine.edits,edits);
}
