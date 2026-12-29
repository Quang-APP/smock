use smock::{engine::{Engine,Ink,doc::{Adjustment,State},pool::Cel},gpu::Gpu};
use std::{rc::Rc,sync::Arc};

fn solid(s:&mut State,name:&str,p:[u8;4])->u32{
    let count=s.count();
    let l=s.add(name);l.cels=Rc::new(vec![Cel::Solid(p);count]);l.id
}
fn adjust(s:&mut State,a:Adjustment)->u32 { s.add_adjustment(a.name(),a) }
fn set_adjust(s:&mut State,id:u32,a:Adjustment){s.edit(id).unwrap().kind=smock::engine::doc::Kind::Adjustment(a);}
fn pixel(px:&[u8],w:usize,x:usize,y:usize)->[u8;4]{px[(y*w+x)*4..(y*w+x)*4+4].try_into().unwrap()}
fn near(p:[u8;4],want:[u8;4]){for (a,b) in p.into_iter().zip(want){assert!(a.abs_diff(b)<=2,"{p:?} != {want:?}");}}
fn gpu()->Option<Arc<Gpu>>{
    match Gpu::new(Gpu::instance(Gpu::ways()[0]),None){
        Ok(g)=>Some(g),
        Err(e) if std::env::var_os("SMOCK_REQUIRE_GPU_TESTS").is_none()=>{ eprintln!("GPU unavailable: {e}");None },
        Err(e)=>panic!("GPU test required: {e}"),
    }
}

#[test]
fn adjustments_are_valid_and_invalidate_only_occupied_tiles_below(){
    let mut s=State::new(256,128);
    let bottom=s.add("paint").id;
    Rc::make_mut(&mut s.edit(bottom).unwrap().cels)[0]=Cel::Solid([100,50,70,255]);
    let a=adjust(&mut s,Adjustment::HUE);
    assert!(s.valid_structure());
    assert!(!s.has_visible_adjustments());
    let upper=s.add("upper").id;
    Rc::make_mut(&mut s.edit(upper).unwrap().cels)[1]=Cel::Solid([30,120,55,255]);
    let mut next=s.clone();
    set_adjust(&mut next,a,Adjustment::HueSaturation{hue:180.0,saturation:0.0});
    assert!(next.has_visible_adjustments());
    assert_eq!(s.changed(&next),Some(vec![true,false]));
    let mut hide_paint = next.clone();
    hide_paint.edit(bottom).unwrap().visible = false;
    // Hiding a painted layer is not a stack reorder; the adjustment can only
    // change pixels where its lower input changed.
    assert_eq!(next.changed(&hide_paint),Some(vec![true,false]));
    s=next.clone();
    next.edit(a).unwrap().visible=false;
    assert!(!next.has_visible_adjustments());
    assert_eq!(s.changed(&next),Some(vec![true,false]));
    s.edit(a).unwrap().opacity=0.0;
    assert!(!s.has_visible_adjustments());
    s.edit(a).unwrap().opacity=1.0;
    let g=s.new_group(a,"adjustments").unwrap();
    assert!(s.has_visible_adjustments());
    next=s.clone();
    next.group_mut(g).unwrap().visible=false;
    assert!(!next.has_visible_adjustments());
    assert_eq!(s.changed(&next),Some(vec![true,false]));
    let m=s.add_mask(a,"mask").unwrap();
    next=s.clone();
    Rc::make_mut(&mut next.edit(m).unwrap().cels)[1]=Cel::Solid([0,0,0,255]);
    assert_eq!(s.changed(&next),Some(vec![false,true]));
    assert!(next.valid_structure());
    next.duplicate(a,"copy");
    let copy=next.active;
    assert_eq!(next.layers[next.index(copy).unwrap()].adjustment(),next.layers[next.index(a).unwrap()].adjustment());
    assert!(next.mask_for(copy).is_some() && next.valid_structure());
    next.remove(copy);
    assert!(next.index(copy).is_none() && next.valid_structure());
    set_adjust(&mut next,a,Adjustment::Levels{black:0.5,white:0.5,gamma:1.0});
    assert!(!next.valid_structure());
    assert!(!Adjustment::HueSaturation{hue:f32::NAN,saturation:0.0}.valid());
}

#[test]
fn gpu_adjustment_color_alpha_masks_groups_and_history(){
    let Some(g)=gpu() else{return};
    let (w,h)=(256,128);
    let mut e=Engine::new(g.clone(),w,h);
    let base=e.state.add("red").id;
    Rc::make_mut(&mut e.state.edit(base).unwrap().cels)[0]=Cel::Solid([255,0,0,128]);
    e.state.edit(base).unwrap().mat.on=true;
    e.state.edit(base).unwrap().mat.metal=1.0;
    e.state.edit(base).unwrap().mat.raise=0.6;
    e.update();
    let original=e.picture();
    let material=g.read(&e.comp.mat,0,0,0,0,w,h);
    let height=g.read(&e.comp.height,0,0,0,0,w,h);
    // A neutral row must be bit-for-bit identical even with half alpha.
    let a=adjust(&mut e.state,Adjustment::HUE);
    assert_eq!(e.picture(),original);
    // Neutral adjustment rows use the original shader and must not reset
    // the clipping base as an empty ordinary layer would.
    let clip=e.state.add("clip while neutral").id;
    Rc::make_mut(&mut e.state.edit(clip).unwrap().cels)[0]=Cel::Solid([0,0,255,255]);
    e.state.edit(clip).unwrap().clip=true;
    near(pixel(&e.picture(),w as usize,10,10),[85,0,170,192]);
    e.state.remove(clip);
    e.state.active=a;
    let before=e.state.layers.len();
    let ink=Ink{color:[1.0,1.0,1.0],pattern:None};
    e.stroke_begin(smock::engine::brush::Brush::new(smock::engine::brush::Tip::Round,12.0),ink.clone(),smock::engine::Mode::Paint,None);
    assert!(!e.stroking());
    e.fill("No paint on adjustment",&vec![255;(w*h) as usize],&ink,1.0,false);
    assert_eq!(e.state.layers.len(),before);
    assert_eq!(e.state.active,a);
    assert!(e.state.layer().unwrap().is_blank());
    e.change("Hue",|s|set_adjust(s,a,Adjustment::HueSaturation{hue:120.0,saturation:0.0}));
    let dirty=e.update();
    assert!(dirty[0]);
    let p=e.picture();
    near(pixel(&p,w as usize,10,10),[0,255,0,128]);
    near(pixel(&p,w as usize,200,10),[0,0,0,0]);
    near(pixel(&g.read(&e.comp.color,0,0,0,0,w,h),w as usize,10,10),[0,128,0,128]);
    assert_eq!(material,g.read(&e.comp.mat,0,0,0,0,w,h));
    assert_eq!(height,g.read(&e.comp.height,0,0,0,0,w,h));
    assert!(matches!(e.state.layers[0].cels[0],Cel::Solid([255,0,0,128])));
    e.undo(); assert_eq!(e.picture(),original);
    e.redo(); near(pixel(&e.picture(),w as usize,10,10),[0,255,0,128]);
    e.change("Hide adjustment",|s|s.edit(a).unwrap().visible=false);
    assert_eq!(e.picture(),original);
    e.undo(); near(pixel(&e.picture(),w as usize,10,10),[0,255,0,128]);

    e.change("Adjustment opacity",|s|s.edit(a).unwrap().opacity=0.5);
    near(pixel(&e.picture(),w as usize,10,10),[128,128,0,128]);
    e.undo();
    let m=e.state.add_mask(a,"mask").unwrap();
    e.update();
    let selection=(0..h).flat_map(|_|(0..w).map(|x|if x<64{255}else{0})).collect::<Vec<u8>>();
    let black=Ink{color:[0.0;3],pattern:None};
    e.fill("Hide adjustment",&selection,&black,1.0,false);
    assert_eq!(e.state.active,m);
    let dirty=e.update();
    assert_eq!(dirty,vec![true,false]);
    near(pixel(&e.picture(),w as usize,10,10),[255,0,0,128]);
    near(pixel(&e.picture(),w as usize,90,10),[0,255,0,128]);
    e.change("Bypass mask",|s|s.edit(m).unwrap().visible=false);
    near(pixel(&e.picture(),w as usize,10,10),[0,255,0,128]);
    e.undo();
    e.fill("Erase mask",&selection,&black,1.0,true);
    near(pixel(&e.picture(),w as usize,10,10),[0,255,0,128]);

    // A group containing only an adjustment still affects colors that lie
    // below the group, and its aggregate opacity applies only once.
    let group=e.state.new_group(a,"effects").unwrap();
    e.update();
    e.change("Group opacity",|s|s.group_mut(group).unwrap().opacity=0.5);
    assert_eq!(e.update(),vec![true,false]);
    near(pixel(&e.picture(),w as usize,10,10),[128,128,0,128]);
    e.change("Group visibility",|s|s.group_mut(group).unwrap().visible=false);
    near(pixel(&e.picture(),w as usize,10,10),[255,0,0,128]);
    e.undo();e.undo();
    // Layer above the adjustment is unaffected. A clipped layer sees the
    // last paint layer's alpha, not an empty adjustment row.
    e.state.active=a;
    let above=e.state.add("blue clipped").id;
    Rc::make_mut(&mut e.state.edit(above).unwrap().cels)[0]=Cel::Solid([0,0,255,255]);
    e.state.edit(above).unwrap().clip=true;
    near(pixel(&e.picture(),w as usize,10,10),[0,85,170,192]);

    // All three operations and stacking, gamma, grayscale, and exact identity.
    e.load(State::new(8,8));
    solid(&mut e.state,"rgb",[64,128,192,255]);
    let b=adjust(&mut e.state,Adjustment::BrightnessContrast{brightness:0.1,contrast:0.0});
    near(pixel(&e.picture(),8,2,2),[90,154,218,255]);
    set_adjust(&mut e.state,b,Adjustment::BrightnessContrast{brightness:0.0,contrast:0.5});
    near(pixel(&e.picture(),8,2,2),[7,128,250,255]);
    set_adjust(&mut e.state,b,Adjustment::BRIGHTNESS);
    let levels=adjust(&mut e.state,Adjustment::Levels{black:0.25,white:0.75,gamma:2.0});
    near(pixel(&e.picture(),8,2,2),[11,181,255,255]);
    set_adjust(&mut e.state,levels,Adjustment::LEVELS);
    let hue=adjust(&mut e.state,Adjustment::HueSaturation{hue:60.0,saturation:-1.0});
    near(pixel(&e.picture(),8,2,2),[128,128,128,255]);
    adjust(&mut e.state,Adjustment::BrightnessContrast{brightness:0.1,contrast:0.0});
    near(pixel(&e.picture(),8,2,2),[154,154,154,255]);
    assert_eq!(e.state.layers[e.state.index(hue).unwrap()].cels.len(),e.state.count());
}

#[test]
fn gpu_adjustment_save_roundtrip_and_legacy_headers(){
    let Some(g)=gpu() else{return};
    let mut e=Engine::new(g,16,16);
    let base=solid(&mut e.state,"base",[128,64,32,220]);
    let group=e.state.new_group(base,"color").unwrap();
    let a=adjust(&mut e.state,Adjustment::Levels{black:0.15,white:0.9,gamma:1.4});
    e.state.group_mut(group).unwrap().opacity=0.8;
    let m=e.state.add_mask(a,"mask").unwrap();
    e.fill("mask",&vec![255;16*16],&Ink{color:[0.4;3],pattern:None},1.0,false);
    e.settle();
    let original=e.picture();
    let path=std::env::temp_dir().join(format!("smock-adjustment-test-{}.smock",std::process::id()));
    let packed=smock::io::gather(&e.state,&mut Default::default(),serde_json::Value::Null);
    smock::io::write(&path,&packed).unwrap();
    let raw=std::fs::read(&path).unwrap();assert_eq!(&raw[..8],b"SMOCK\x03\0\0");
    let (s,_,_)=smock::io::read(&path,&e.pool).unwrap();
    assert!(s.valid_structure()&&s.has_visible_adjustments());
    assert_eq!(s.mask_for(a),Some(m));
    assert_eq!(s.layers[s.index(a).unwrap()].adjustment(),e.state.layers[e.state.index(a).unwrap()].adjustment());
    e.load(s);assert_eq!(e.picture(),original);
    // An old file marker may not claim compatibility while carrying a new
    // adjustment operation that old versions would not know how to draw.
    let mut wrong=raw.clone();wrong[5]=2;std::fs::write(&path,&wrong).unwrap();
    assert!(smock::io::read(&path,&e.pool).is_err());
    // Removing the new adjustment+mask restores the v2 header; ordinary
    // v1 and grouped v2 round trips are also tested in layers.rs.
    e.state.remove(a);e.settle();
    let packed=smock::io::gather(&e.state,&mut Default::default(),serde_json::Value::Null);
    smock::io::write(&path,&packed).unwrap();assert_eq!(&std::fs::read(&path).unwrap()[..8],b"SMOCK\x02\0\0");
    assert!(smock::io::read(&path,&e.pool).is_ok());
    std::fs::remove_file(path).unwrap();
}

#[test]
#[ignore="manual GPU performance probe comparing original paths to adjustment path"]
fn adjustment_repaint_benchmark(){
    let Some(g)=gpu() else{return};
    let mut e=Engine::new(g.clone(),2048,2048);
    let ids=(0..24).map(|i|solid(&mut e.state,"paint",[(i*9) as u8,120,150,210])).collect::<Vec<_>>();
    fn run(e:&mut Engine,g:&Gpu,id:u32)->(f64,f64){
        e.update();g.wait();
        let mut times=vec![];
        for i in 0..45{
            let start=std::time::Instant::now();
            Rc::make_mut(&mut e.state.edit(id).unwrap().cels)[0]=Cel::Solid([i as u8,130,160,200]);
            assert_eq!(e.update().iter().filter(|&&v|v).count(),1);
            g.wait();
            if i>=5{times.push(start.elapsed().as_secs_f64()*1000.0);}
        }
        times.sort_by(f64::total_cmp);(times[times.len()/2],times[times.len()*95/100])
    }
    let plain=run(&mut e,&g,ids[23]);
    let group=e.state.new_group(ids[8],"group").unwrap();
    for id in &ids[9..]{e.state.assign_group(*id,Some(group));}
    let m=e.state.add_mask(ids[23],"mask").unwrap();
    let n=e.state.count();e.state.edit(m).unwrap().cels=Rc::new(vec![Cel::Solid([128,128,128,255]);n]);
    let grouped=run(&mut e,&g,ids[23]);
    let a=adjust(&mut e.state,Adjustment::HueSaturation{hue:45.0,saturation:0.3});
    let mask=e.state.add_mask(a,"adjustment mask").unwrap();
    e.state.edit(mask).unwrap().cels=Rc::new(vec![Cel::Solid([190,190,190,255]);n]);
    let with=run(&mut e,&g,ids[23]);
    let repeat=run(&mut e,&g,ids[23]);
    e.state.remove(a);
    let grouped_again=run(&mut e,&g,ids[23]);
    e.state.remove(m);e.state.ungroup(group);
    let plain_again=run(&mut e,&g,ids[23]);
    println!("2048²/24 painted layers/one 128² dirty tile, sync Vulkan: plain p50/p95 {plain:?}, {plain_again:?} ms; group/mask {grouped:?}, {grouped_again:?} ms; one masked adjustment {with:?}, {repeat:?} ms");
}
