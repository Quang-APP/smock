//! The line to Blender (filled in below).
use crate::studio::{News, Studio, Wake};
use std::sync::mpsc;
pub struct FromBlender;
pub struct Link { _t: mpsc::Sender<News>, _w: Wake }
impl Link { pub fn new(t: mpsc::Sender<News>, w: Wake) -> Self { Self { _t: t, _w: w } } pub fn stop(&mut self) {} pub fn linked(&self) -> bool { false } }
impl Studio { pub fn from_blender(&mut self, _: FromBlender) {} pub fn link_tick(&mut self) {} pub fn send_layout(&mut self) {} }
