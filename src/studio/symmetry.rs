//! Canvas-space symmetry guides. Only explicit grips are interactive; the
//! guide lines themselves never steal a brush stroke.
use super::Studio;
use glam::{Vec2, vec2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Grip { X, Y, Pivot }

#[derive(Clone, Copy, Debug)]
pub struct Axis { pub line: [Vec2; 2], pub grip: Vec2 }

#[derive(Clone, Copy, Debug)]
pub struct Guides { pub x: Option<Axis>, pub y: Option<Axis>, pub pivot: Option<Vec2> }

/// Clip a segment in physical window coordinates before locating its grip.
/// A handle remains usable when one end of the canvas is offscreen.
fn clip(a: Vec2, b: Vec2, lo: Vec2, hi: Vec2) -> Option<[Vec2; 2]> {
    if !a.is_finite() || !b.is_finite() || lo.x > hi.x || lo.y > hi.y { return None; }
    let d = b - a;
    let (mut first, mut last) = (0.0f32, 1.0f32);
    for (p, d, l, h) in [(a.x,d.x,lo.x,hi.x),(a.y,d.y,lo.y,hi.y)] {
        if d.abs() < 1e-6 { if p < l || p > h { return None; } }
        else {
            let (u,v)=((l-p)/d,(h-p)/d);
            first=first.max(u.min(v)); last=last.min(u.max(v));
            if first > last { return None; }
        }
    }
    Some([a+d*first,a+d*last])
}

impl Guides {
    pub fn hit(self, at: Vec2, reach: f32) -> Option<Grip> {
        [(Grip::Pivot,self.pivot),(Grip::X,self.x.map(|a|a.grip)),(Grip::Y,self.y.map(|a|a.grip))]
            .into_iter().filter_map(|(g,p)|p.map(|p|(g,p.distance_squared(at))))
            .filter(|(_,d)|*d<=reach*reach).min_by(|a,b|a.1.total_cmp(&b.1)).map(|(g,_)|g)
    }
}

impl Studio {
    pub fn symmetry_guides(&self) -> Option<Guides> {
        if !self.paints() || self.doc.is_none() || self.class.is_some() { return None; }
        let m=self.engine.mirror;
        if !m.active() { return None; }
        let area=self.sheet_area?;
        let size=self.size();
        let c=m.center(size);
        let matrix=self.sheet.matrix(area,size);
        let from=|p|matrix.transform_point2(p);
        let center=from(c);
        let pad=12.0*self.scale;
        let lo=vec2(area[0],area[1])+Vec2::splat(pad);
        let hi=vec2(area[0]+area[2],area[1]+area[3])-Vec2::splat(pad);
        let axis=|a,b|{
            let line=[from(a),from(b)];
            let [u,v]=clip(line[0],line[1],lo,hi)?;
            let long=u.distance(v);
            if long<12.0*self.scale { return None; }
            // Close to the top/left in document coordinates, separate from the pivot.
            // If the pivot is very near that end, use the other end.
            let mut grip=u.lerp(v,0.14);
            if grip.distance(center)<24.0*self.scale { grip=u.lerp(v,0.86); }
            Some(Axis{line,grip})
        };
        let x=if m.x { axis(vec2(c.x,0.),vec2(c.x,size.y)) } else {None};
        let y=if m.y { axis(vec2(0.,c.y),vec2(size.x,c.y)) } else {None};
        let pivot=(m.turns>1 && center.cmpge(lo).all() && center.cmple(hi).all()).then_some(center);
        Some(Guides{x,y,pivot})
    }

    pub fn symmetry_grip(&self, at: Vec2) -> Option<Grip> {
        if self.hand.busy() || self.hand.space || self.hand.mods.alt || self.hand.mods.ctrl || self.hand.mods.shift || self.over_space(at) || !self.over_sheet(at) { return None; }
        self.symmetry_guides()?.hit(at, 11.0*self.scale)
    }

    /// Move in document coordinates, so zoom, translation, rotation, display
    /// scaling and horizontal view-flip all preserve the selected axis.
    pub fn shift_symmetry(&mut self, grip: Grip, at: Vec2, offset: Vec2) {
        let size=self.size();
        let p=self.to_sheet(at)+offset;
        let p=if self.crisp(){(p*2.).round()*0.5}else{p};
        let mut c=self.engine.mirror.center(size);
        match grip { Grip::X=>c.x=p.x, Grip::Y=>c.y=p.y, Grip::Pivot=>c=p }
        self.engine.mirror.set_center(size,c);
    }
}

#[cfg(test)]
mod test {
    use super::*;
    #[test]
    fn clipped_document_axes_are_still_grabbable() {
        assert_eq!(clip(vec2(-100.,20.),vec2(100.,20.),Vec2::ZERO,Vec2::splat(60.)),Some([vec2(0.,20.),vec2(60.,20.)]));
        assert!(clip(vec2(-100.,-20.),vec2(100.,-20.),Vec2::ZERO,Vec2::splat(60.)).is_none());
        let a=Axis{line:[Vec2::ZERO,vec2(0.,60.)],grip:vec2(0.,15.)};
        let g=Guides{x:Some(a),y:None,pivot:None};
        assert_eq!(g.hit(vec2(2.,16.),10.),Some(Grip::X));
        assert_eq!(g.hit(vec2(0.,50.),10.),None);
    }
    #[test]
    fn document_transform_round_trips_at_offset_pivot() {
        let size=vec2(128.,96.);
        for flip in [false,true] { for angle in [0.,0.8,-1.5] {
            let sheet=crate::view::Sheet{pan:vec2(130.,-40.),zoom:3.7,angle,flip};
            let matrix=sheet.matrix([30.,90.,640.,480.],size);
            let p=vec2(33.5,70.);
            let q=matrix.inverse().transform_point2(matrix.transform_point2(p));
            assert!(q.distance(p)<0.0001);
        }}
    }
}
