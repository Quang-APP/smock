//! Between the painting side of the app and the drawing course.
use super::{hand::Button, *};
use crate::course::{Class, Wish};

impl Studio {
    pub fn class_open(&mut self) { self.class = Some(Box::new(Class::open(crate::desk::data().join("course")))); }
    pub(super) fn class_press(&mut self, at: Vec2, b: Button, p: f32, t: f64) {
        let (k, pen, press) = (self.scale, self.hand.pen, self.set.press);
        let kind = match b { Button::Main => 0, Button::Rubber => 2, _ => 1 };
        if let Some(c) = &mut self.class { c.press(egui::pos2(at.x / k, at.y / k), kind, if pen { p.clamp(0.0, 1.0).powf(press) } else { p }, !pen, t); }
    }
    pub fn class_show(&mut self, ui: &mut egui::Ui, area: egui::Rect) {
        let Some(c) = &mut self.class else { return };
        c.show(ui, area);
        match c.wish.take() {
            None => {}
            Some(Wish::Leave) => { c.store.save(); self.class = None; }
            // The lines go on a layer above, with an empty one below for the colours.
            Some(Wish::Paint(w, h, px, paint)) => {
                c.store.save(); self.class = None;
                let side = w.max(h) + 96;
                self.new_picture(side, side, false, false);
                if let Some(p) = &paint { self.paste(crate::course::say2("Colors", "Màu"), w, h, p); }
                if paint.is_none() || px.chunks(4).any(|p| p[3] > 0) { self.paste(tr("Lines"), w, h, &px); }
                self.go(Tool::Brush);
                if let Some(l) = self.engine.state.layers.get(paint.is_some() as usize).map(|l| l.id) { self.pick_layer(l); }
            }
            Some(Wish::Save(w, h, px)) => {
                let (tell, wake) = (self.tell.clone(), self.wake.clone());
                let ask = crate::desk::Ask { title: tr("Export").into(), save: true, kinds: vec![("PNG".into(), vec!["png"])], name: "drawing.png".into(), dir: None };
                std::thread::spawn(move || { if let Some(p) = crate::desk::choose(&ask) { let r = std::fs::write(&p, crate::io::png(w, h, &px, true)).map(|_| p).map_err(|e| e.to_string()); let _ = tell.send(News::Exported(r)); wake(); } });
            }
        }
    }
}
