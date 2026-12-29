//! A bounded preview mesh and two canvas handles. All document-space geometry
//! is projected through the sheet transform; there is no per-drag readback.
use super::{theme::*, widgets::*, icons::*, *};
use crate::{engine::{doc::Blend, gradient::{Gradient, GradientKind}}, studio::Studio};
use egui::{Color32, Pos2, Sense, Stroke};
use glam::Vec2;

fn color(p: [f32;4]) -> Color32 {
    let q = p.map(|v| (v.clamp(0.,1.) * 255. + 0.5) as u8);
    Color32::from_rgba_premultiplied(q[0],q[1],q[2],q[3])
}

fn percent(v: f32) -> String { format!("{:.0}%", v * 100.) }
pub fn options(ui: &mut Ui, st: &mut Studio) {
    let compact=ui.available_width()<435.0;
    pick(ui,&mut st.set.gradient_kind,&[(GradientKind::Linear,tr("Linear")),(GradientKind::Radial,tr("Radial"))],if compact{120.}else{142.});
    let (r,resp) = ui.allocate_exact_size(vec2(if compact{52.}else{96.},28.),Sense::hover());
    // Checkerboard so a transparent stop is visibly transparent.
    let p=ui.painter().with_clip_rect(r);
    for y in 0..4 { for x in 0..14 {
        let q=Rect::from_min_size(r.min+vec2(x as f32*7.,y as f32*7.),vec2(7.,7.));
        p.rect_filled(q,0.,Color32::from_gray(if (x+y)%2==0 {155} else {205}));
    }}
    let (first,last)=st.gradient_colors();
    let sample=Gradient {start:Vec2::ZERO,end:Vec2::X,first,last,kind:GradientKind::Linear};
    let mut mesh=egui::Mesh::default();
    for (q,t) in [(r.left_top(),0.),(r.right_top(),1.),(r.right_bottom(),1.),(r.left_bottom(),0.)] { mesh.colored_vertex(q,color(sample.premul(t))); }
    mesh.add_triangle(0,1,2); mesh.add_triangle(0,2,3);
    p.add(egui::Shape::mesh(mesh));
    resp.on_hover_text(tr("Gradient colors and transparency"));
    if shortcut(tool(ui,SWAP,false,32.,""),tr("Swap colors"),"X").clicked(){st.swap_gradient_colors();}
    let more=tool(ui,TUNE,false,32.,tr("Gradient settings"));
    popup(&more,270.,|ui|{
        let mut fade=st.set.gradient_fade;
        pick(ui,&mut fade,&[(false,tr("Two colors")),(true,tr("Fade to transparent"))],250.);
        st.set.gradient_fade=fade;
        if st.editing_mask() && !fade {
            slide(ui,&mut st.set.gradient_mask_end,Slide{name:tr("End gray"),min:0.,max:1.,curve:false,show:&percent},250.);
        }
        slide(ui,&mut st.set.gradient_start_alpha,Slide{name:tr("Start opacity"),min:0.,max:1.,curve:false,show:&percent},250.);
        if !fade { slide(ui,&mut st.set.gradient_end_alpha,Slide{name:tr("End opacity"),min:0.,max:1.,curve:false,show:&percent},250.); }
        note(ui,if st.editing_mask(){tr("Mask gradients: black hides, white reveals")}else{tr("Use the two colors in the palette for the stops")});
        if button(ui,Some(RESET),tr("Reset gradient"),false).clicked() {
            st.set.gradient_kind=GradientKind::Linear; st.set.gradient_fade=false;
            st.set.gradient_start_alpha=1.;st.set.gradient_end_alpha=1.;st.set.gradient_mask_end=1.;
        }
    });
    if st.draft().is_some() {
        let ready=st.preview_gradient().is_some() && !st.hand.busy();
        if ui.add_enabled_ui(ready,|ui|shortcut(button(ui,Some(CHECK),tr("Apply"),true),tr("Apply"),"Enter")).inner.clicked(){ st.apply_gradient(); }
        if shortcut(tool(ui,X,false,32.,""),tr("Cancel"),"Esc").clicked(){ st.cancel_gradient(); }
    } else {
        let r=ui.allocate_exact_size(vec2(28.,28.),Sense::hover()).0;
        QUESTION.paint(ui.painter(),r.center(),16.,false,theme().dim);
        ui.interact(r,ui.next_auto_id(),Sense::hover()).on_hover_text(tr("Drag to create a gradient, move its handles, then Enter to apply"));
    }
}

/// Small convex polygon, clipped against half planes without heap allocations.
#[derive(Clone,Copy)]
struct Poly { p:[Vec2;12], n:usize }
impl Poly {
    fn from(points:&[Vec2])->Self {
        let mut out=Self{p:[Vec2::ZERO;12],n:points.len()}; out.p[..points.len()].copy_from_slice(points); out
    }
    fn rect(size:Vec2)->Self { Self::from(&[Vec2::ZERO,Vec2::new(size.x,0.),size,Vec2::new(0.,size.y)]) }
    fn add(&mut self,p:Vec2) { if self.n<self.p.len(){self.p[self.n]=p;self.n+=1;} }
    fn clip(self,axis:Vec2,q:f32)->Self {
        let mut out=Self::from(&[]);
        if self.n==0{return out;}
        let mut a=self.p[self.n-1];let mut da=axis.dot(a)-q;
        for &b in &self.p[..self.n] {
            let db=axis.dot(b)-q;
            if (da<=0.)!=(db<=0.) { out.add(a.lerp(b,(da/(da-db)).clamp(0.,1.))); }
            if db<=0.{out.add(b);}
            a=b;da=db;
        }
        out
    }
    fn inside(self,size:Vec2)->Self { self.clip(Vec2::X,size.x).clip(-Vec2::X,0.).clip(Vec2::Y,size.y).clip(-Vec2::Y,0.) }
    fn mesh(self, mesh:&mut egui::Mesh, g:&Gradient, screen:&dyn Fn(Vec2)->Pos2){
        if self.n<3{return;}
        let base=mesh.vertices.len() as u32;
        for &p in &self.p[..self.n]{mesh.colored_vertex(screen(p),color(g.sample(p)));}
        for i in 1..self.n as u32-1{mesh.add_triangle(base,base+i,base+i+1);}
    }
}
fn preview_mesh(g:&Gradient,size:Vec2,screen:&dyn Fn(Vec2)->Pos2)->egui::Mesh {
    let mut mesh=egui::Mesh::default();
    let rect=Poly::rect(size);
    if g.kind==GradientKind::Linear{
        // Three polygons, with boundaries exactly at the two stops.
        let n=(g.end-g.start).normalize();let a=n.dot(g.start);let b=n.dot(g.end);
        rect.clip(n,a).mesh(&mut mesh,g,screen);
        rect.clip(-n,-a).clip(n,b).mesh(&mut mesh,g,screen);
        rect.clip(-n,-b).mesh(&mut mesh,g,screen);
    }else{
        // 64 bounded wedges: a disk and its exterior. No overlapping alpha;
        // the outside of the disk ends at the same color as the edge.
        const N:usize=64;
        let radius=(g.end-g.start).length();
        let far=rect.p[..rect.n].iter().map(|p|p.distance(g.start)).fold(0.,f32::max)*1.01/(std::f32::consts::PI/N as f32).cos();
        let ring=|i:usize,r:f32|g.start+Vec2::from_angle(i as f32*std::f32::consts::TAU/N as f32)*r;
        let mut last=ring(0,radius);let mut outside=ring(0,far);
        for i in 1..=N {
            let next=ring(i,radius); let far_next=ring(i,far);
            Poly::from(&[g.start,last,next]).inside(size).mesh(&mut mesh,g,screen);
            if far>radius { Poly::from(&[last,outside,far_next,next]).inside(size).mesh(&mut mesh,g,screen); }
            last=next;outside=far_next;
        }
    }
    mesh
}

/// A composited overlay previews an ordinary topmost paint row. For masks,
/// clipping, selections, blend modes and layers above the target, show the
/// handles and color strip instead of a misleading fake composite.
fn full_preview(st:&Studio)->bool{
    let s=&st.engine.state;
    s.sel.is_none() && s.layer().is_some_and(|l|l.visible && !l.lock && !l.clip && l.opacity==1. && l.blend==Blend::Normal
        && l.group.is_none() && l.mask_of.is_none() && s.layers.last().is_some_and(|last|last.id==l.id))
}
pub fn overlay(p:&egui::Painter,st:&Studio,k:f32){
    if st.sheet_area.is_none(){return;}
    let Some(d)=st.draft() else{return};
    let at=|v:Vec2|{let q=st.from_sheet(v);pos2(q.x/k,q.y/k)};
    let a=at(d.start);let b=at(d.end);
    let full=full_preview(st);
    if full && let Some(g)=st.preview_gradient(){
        let mesh=preview_mesh(&g,st.size(),&at);
        if !mesh.is_empty(){p.add(egui::Shape::mesh(mesh));}
    }
    for (w,c) in [(3.4,Color32::from_black_alpha(190)),(1.5,Color32::WHITE)]{
        p.line_segment([a,b],Stroke::new(w,c));
        let r=a.distance(b);
        if st.set.gradient_kind==GradientKind::Radial && r>1. && r<5000. { p.circle_stroke(a,r,Stroke::new(w,c)); }
    }
    let (first,last)=st.gradient_colors();
    for (q,c) in [(a,first),(b,last)]{
        p.circle(q,7.,Color32::from_rgb((c[0]*255.) as u8,(c[1]*255.) as u8,(c[2]*255.) as u8),Stroke::new(2.,Color32::WHITE));
        p.circle_stroke(q,8.5,Stroke::new(1.5,Color32::from_black_alpha(190)));
    }
    let tag=if full {tr("Preview · Enter to apply · Esc to cancel")} else {tr("Color preview in toolbar · Enter to apply to layer")};
    let at=pos2(p.clip_rect().center().x,p.clip_rect().bottom()-22.);
    let galley=p.layout_no_wrap(tag.into(),font(12.),Color32::WHITE);
    let r=Rect::from_center_size(at,galley.size()+vec2(18.,10.));
    p.rect_filled(r,8.,Color32::from_black_alpha(175));
    p.galley(r.center()-galley.size()*0.5,galley,Color32::WHITE);
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn bounded_geometry_never_crosses_document(){
        let screen=|p:Vec2|pos2(p.x,p.y);
        for kind in [GradientKind::Linear,GradientKind::Radial] {
            let g=Gradient{start:Vec2::new(20.,30.),end:Vec2::new(45.,80.),first:[1.,0.,0.,1.],last:[0.,0.,0.,0.],kind};
            let m=preview_mesh(&g,Vec2::splat(100.),&screen);
            assert!(!m.is_empty() && m.vertices.len()<=1600);
            assert!(m.vertices.iter().all(|v|v.pos.x>=-0.01&&v.pos.x<=100.01&&v.pos.y>=-0.01&&v.pos.y<=100.01));
            let area: f32=m.indices.chunks_exact(3).map(|t|{
                let a=m.vertices[t[0] as usize].pos;
                let b=m.vertices[t[1] as usize].pos-a;
                let c=m.vertices[t[2] as usize].pos-a;
                (b.x*c.y-b.y*c.x).abs()*0.5
            }).sum();
            assert!((area-10000.).abs()<2.0,"preview must cover the sheet once, not overlap/translucent seams: {kind:?} area={area}");
        }
    }
}
