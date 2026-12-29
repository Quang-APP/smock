use glam::{vec2,Vec2};
use smock::{engine::{Engine,gradient::{Gradient,GradientKind},doc::Selection,pool::Cel},gpu::Gpu};
use std::{rc::Rc,sync::Arc};

fn gpu()->Option<Arc<Gpu>>{
    match Gpu::new(Gpu::instance(Gpu::ways()[0]),None){
        Ok(g)=>Some(g),
        Err(e) if std::env::var_os("SMOCK_REQUIRE_GPU_TESTS").is_none()=>{eprintln!("GPU unavailable, skipping gradient GPU checks: {e}");None},
        Err(e)=>panic!("GPU required: {e}"),
    }
}
fn pixel(px:&[u8],w:usize,x:usize,y:usize)->[u8;4]{px[(y*w+x)*4..(y*w+x)*4+4].try_into().unwrap()}
fn near(a:[u8;4],b:[u8;4]){for (x,y) in a.into_iter().zip(b){assert!(x.abs_diff(y)<=2,"{a:?} differs from {b:?}");}}
fn grad(start:Vec2,end:Vec2,first:[f32;4],last:[f32;4],kind:GradientKind)->Gradient{Gradient{start,end,first,last,kind}}

#[test]
fn gpu_gradient_linear_radial_alpha_selection_lock_mask_history() {
    let Some(gpu)=gpu() else{return};
    let (w,h)=(384,128);
    let mut e=Engine::new(gpu.clone(),w,h);
    let l=e.state.add("gradient").id;
    let g=grad(vec2(128.5,15.),vec2(256.5,15.),[1.,0.,0.,1.],[0.,0.,1.,1.],GradientKind::Linear);
    assert!(e.gradient(g));
    // Constant ends do not need GPU tiles.
    assert!(matches!(e.state.layer().unwrap().cels[0],Cel::Solid([255,0,0,255])));
    assert!(matches!(e.state.layer().unwrap().cels[2],Cel::Solid([0,0,255,255])));
    let p=e.picture();
    near(pixel(&p,w as usize,0,5),[255,0,0,255]);
    near(pixel(&p,w as usize,192,5),[128,0,128,255]);
    near(pixel(&p,w as usize,383,5),[0,0,255,255]);
    assert_eq!(e.steps(),(1,0)); e.undo(); assert!(e.state.layer().unwrap().is_blank()); e.redo(); assert_eq!(p,e.picture());
    // Selected area only. Fade from white into transparent; the rest stays unchanged.
    let mut select=vec![0;(w*h) as usize];
    for y in 0..h as usize{for x in 160..224{select[y*w as usize+x]=255;}}
    e.state.sel=Selection::new(w,h,select).map(Rc::new);
    let white=grad(vec2(160.5,0.),vec2(224.5,0.),[1.,1.,1.,1.],[0.,1.,0.,0.],GradientKind::Linear);
    assert!(e.gradient(white));
    let q=e.picture();
    near(pixel(&q,w as usize,160,5),[255,255,255,255]);
    near(pixel(&q,w as usize,191,5),[195,131,191,255]);
    assert_eq!(pixel(&q,w as usize,100,5),pixel(&p,w as usize,100,5));
    assert_eq!(pixel(&q,w as usize,250,5),pixel(&p,w as usize,250,5));
    // Radial transparent fade in a new layer; no RGB halos from a transparent stop.
    e.state.sel=None;
    let radial=e.state.add("radial").id;
    let r=grad(vec2(64.5,64.5),vec2(128.5,64.5),[0.,1.,0.,1.],[0.,0.,1.,0.],GradientKind::Radial);
    assert!(e.gradient(r));
    let raw=e.layer_pixels(&e.state.layers[e.state.index(radial).unwrap()]);
    near(pixel(&raw,w as usize,64,64),[0,255,0,255]);
    near(pixel(&raw,w as usize,96,64),[0,255,0,128]);
    assert_eq!(pixel(&raw,w as usize,200,64)[3],0);
    // Alpha lock retains coverage and leaves empty tiles empty.
    e.state.layer_mut().unwrap().lock=true;
    assert!(e.gradient(grad(vec2(0.,0.),vec2(10.,0.),[1.,0.,0.,1.],[1.,0.,0.,1.],GradientKind::Linear)));
    let raw=e.layer_pixels(&e.state.layers[e.state.index(radial).unwrap()]);
    near(pixel(&raw,w as usize,96,64),[255,0,0,128]);
    assert_eq!(pixel(&raw,w as usize,300,64)[3],0);
    // Grayscale mask is nondestructive, even if the engine receives colored stops.
    e.state.active=l;
    let mask=e.state.add_mask(l,"mask").unwrap();
    assert!(e.gradient(grad(vec2(0.5,0.),vec2(383.5,0.),[1.,0.,0.,1.],[0.,1.,0.,1.],GradientKind::Linear)));
    let gray=e.layer_pixels(&e.state.layers[e.state.index(mask).unwrap()]);
    near(pixel(&gray,w as usize,0,0),[77,77,77,255]);
    near(pixel(&gray,w as usize,383,0),[150,150,150,255]);
    assert!(e.gradient(grad(vec2(0.5,0.),vec2(383.5,0.),[0.,0.,0.,1.],[1.,1.,1.,1.],GradientKind::Linear)));
    let raw=e.layer_pixels(&e.state.layers[e.state.index(mask).unwrap()]);
    near(pixel(&raw,w as usize,0,0),[0,0,0,255]);
    near(pixel(&raw,w as usize,383,0),[255,255,255,255]);
    e.state.edit(mask).unwrap().visible=false;
    assert!(!e.gradient(g));
    e.state.edit(mask).unwrap().visible=true;
    e.undo(); e.redo();
    let before=e.edits;
    assert!(!e.gradient(grad(Vec2::ZERO,Vec2::ZERO,[1.;4],[0.;4],GradientKind::Linear)));
    assert_eq!(before,e.edits);
    // The raster result survives actual project serialization, with mask association.
    e.settle();
    let original=e.picture();
    let path=std::env::temp_dir().join(format!("smock-gradient-test-{}.smock",std::process::id()));
    let packed=smock::io::gather(&e.state,&mut Default::default(),serde_json::Value::Null);
    smock::io::write(&path,&packed).unwrap();
    let (next,_,_)=smock::io::read(&path,&e.pool).unwrap();
    assert!(next.valid_structure());e.load(next);
    assert_eq!(e.picture(),original);
    // The normal PNG export path encodes that exact composited raster.
    let png=smock::io::png(w,h,&original,true);
    let (pw,ph,decoded)=smock::io::picture(&png,16384).unwrap();
    assert_eq!((pw,ph),(w,h)); assert_eq!(decoded,original);
    std::fs::remove_file(path).unwrap();
}


#[test]
fn gpu_gradient_clipped_row_respects_compositor_coverage() {
    let Some(gpu)=gpu() else{return};
    let (w,h)=(256,64);
    let mut e=Engine::new(gpu,w,h);
    e.state.add("base").cels=Rc::new(vec![Cel::Solid([255,0,0,255]),Cel::Empty]);
    e.state.add("clipped").clip=true;
    let g=grad(vec2(0.5,0.),vec2(127.5,0.),[0.,0.,1.,1.],[0.,1.,0.,1.],GradientKind::Linear);
    assert!(e.gradient(g));
    let p=e.picture();
    near(pixel(&p,w as usize,0,10),[0,0,255,255]);
    near(pixel(&p,w as usize,127,10),[0,255,0,255]);
    assert_eq!(pixel(&p,w as usize,200,10)[3],0);
    e.undo();
    near(pixel(&e.picture(),w as usize,0,10),[255,0,0,255]);
}
