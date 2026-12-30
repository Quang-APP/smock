//! What the course remembers: lessons done, how each skill goes, old drawings.
use super::judge::{Level, Stroke};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Skill { /// Day and the middle miss of each time; less is better.
    pub past: Vec<(u32, f32)>, /// Practised with success so often; decides how long until it comes back.
    pub sure: u32, pub due: u32, /// Good results, for how much is let pass.
    pub good: u32, pub weak: bool }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Progress { pub version: u32, pub done: BTreeMap<String, u32>, pub at: BTreeMap<String, usize>, pub skills: BTreeMap<String, Skill>, pub keys: BTreeMap<String, Skill>, pub days: BTreeMap<u32, f32>, pub free: u32, pub works: u32, pub width: f32, /// Per-free-step reflection, not an automatic art grade.
    pub reviews: BTreeMap<String, BTreeMap<usize, Vec<Option<bool>>>> }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Work { pub lesson: String, pub step: usize, pub kind: String, pub day: u32, pub miss: f32, pub strokes: Vec<Stroke>, /// What was painted, small.
    #[serde(default)] pub small: Option<(u32, u32, Vec<u8>)> }

pub struct Store { pub p: Progress, pub dir: PathBuf, pub quiet: bool }
/// Bounded drawing payloads: first/latest study per drill, last three free drawings.
/// The file history remains intact on disk; older records contribute only numeric statistics.
pub struct GalleryGroup {pub kind:String,pub examples:Vec<Work>,pub misses:Vec<f32>,pub count:usize}
pub struct Gallery {pub groups:Vec<GalleryGroup>,pub strokes:usize,pub unread:usize}
pub fn today() -> u32 { let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()); (s / 86400) as u32 }
impl Store {
    pub fn open(dir: PathBuf) -> Self { let mut p: Progress = std::fs::read(dir.join("progress.json")).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default(); p.version = 1; if p.width <= 0.0 { p.width = 5.0; } Self { p, dir, quiet: false } }
    pub fn save(&self) {
        if self.quiet { return; }
        let _ = std::fs::create_dir_all(&self.dir);
        let t = self.dir.join("progress.part");
        if std::fs::write(&t, serde_json::to_vec(&self.p).unwrap()).is_ok() { let _ = std::fs::rename(t, self.dir.join("progress.json")); }
    }
    /// How much is let pass: a lot at first, less as the hand gets better.
    pub fn band(&self, skill: &str) -> f32 { match self.p.skills.get(skill).map_or(0, |s| s.good) { 0..=1 => 1.5, 2..=4 => 1.25, 5..=8 => 1.1, _ => 1.0 } }
    pub fn note(&mut self, skill: &str, miss: f32, level: Level) {
        let d = today();
        let s = self.p.skills.entry(skill.into()).or_default();
        s.past.push((d, miss)); if s.past.len() > 200 { s.past.remove(1); }
        if level == Level::Good { s.good += 1; if s.due <= d { s.sure += 1; s.due = d + [1, 3, 7, 16, 35][(s.sure as usize - 1).min(4)]; } s.weak = false; }
        else { s.weak = level == Level::Off; s.sure = s.sure.saturating_sub(1); s.due = d + 1; }
    }
    pub fn key(&mut self, k: &str, right: bool) { let d = today(); let s = self.p.keys.entry(k.into()).or_default(); if right { s.sure += 1; s.due = d + [1, 3, 7, 16, 35][(s.sure as usize - 1).min(4)]; } else { s.sure = 0; s.due = d; } }
    pub fn due_keys(&self) -> Vec<String> { let d = today(); self.p.keys.iter().filter(|k| k.1.due <= d).map(|k| k.0.clone()).collect() }
    pub fn due_skills(&self) -> Vec<String> { let d = today(); let mut v: Vec<_> = self.p.skills.iter().filter(|k| k.1.due <= d && !k.1.past.is_empty()).collect(); v.sort_by_key(|k| (!k.1.weak, k.1.due)); v.into_iter().map(|k| k.0.clone()).collect() }
    pub fn review(&mut self, lesson: &str, step: usize, answers: &[Option<bool>]) {
        self.p.reviews.entry(lesson.into()).or_default().insert(step, answers.to_vec());
    }
    /// Counts explicitly marked revisit and unanswered prompts.
    pub fn review_summary(&self, lesson: &str) -> (usize, usize) {
        self.p.reviews.get(lesson).map_or((0,0), |v| {
            let mut needed=0; let mut missing=0;
            for answer in v.values().flatten() {
                if *answer == Some(false) { needed += 1; }
                if answer.is_none() { missing += 1; }
            }
            (needed,missing)
        })
    }
    pub fn keep(&mut self, mut w: Work) {
        for s in &mut w.strokes { for d in &mut s.dots { d.p = (d.p * 10.0).round() / 10.0; d.k = (d.k * 100.0).round() / 100.0; d.t = (d.t * 1000.0).round() / 1000.0; } }
        self.p.works += 1;
        if self.quiet { return; }
        let f = self.dir.join("works").join(format!("{:05}.bin", self.p.works));
        std::thread::spawn(move || { let _ = std::fs::create_dir_all(f.parent().unwrap()); let data=lz4_flex::compress_prepend_size(&serde_json::to_vec(&w).unwrap());let _=crate::io::atomic_output(&f,|out|std::io::Write::write_all(out,&data)); });
    }
    pub fn gallery(dir:&std::path::Path,expected:u32)->Gallery {
        // A just-completed drawing is written by a worker; allow it to publish before the index scan.
        if expected>0 {let last=dir.join("works").join(format!("{expected:05}.bin"));for _ in 0..10 {if last.exists(){break;}std::thread::sleep(std::time::Duration::from_millis(50));}}
        let mut paths:Vec<_>=std::fs::read_dir(dir.join("works")).into_iter().flatten().flatten().map(|e|e.path()).filter(|p|p.extension().is_some_and(|e|e=="bin")).collect();paths.sort();
        let mut g=Gallery{groups:vec![],strokes:0,unread:(expected as usize).saturating_sub(paths.len())};
        for p in paths {
            let work=(||{let data=std::fs::read(p).ok()?;let n=u32::from_le_bytes(data.get(..4)?.try_into().ok()?) as usize;if n>64*1024*1024{return None;}let raw=lz4_flex::decompress_size_prepended(&data).ok()?;serde_json::from_slice::<Work>(&raw).ok()})();
            let Some(work)=work else{g.unread+=1;continue};g.strokes+=work.strokes.len();
            let k=work.kind.clone();let index=g.groups.iter().position(|v|v.kind==k).unwrap_or_else(||{g.groups.push(GalleryGroup{kind:k,examples:vec![],misses:vec![],count:0});g.groups.len()-1});let v=&mut g.groups[index];v.count+=1;
            if v.kind=="free" {if v.examples.len()==3{v.examples.remove(0);}v.examples.push(work);}else{v.misses.push(work.miss);if v.misses.len()>200{v.misses.remove(1);}if v.examples.len()==2{v.examples.pop();}v.examples.push(work);}
        }g
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn old_progress_and_reflections_are_distinct() {
        let p: Progress = serde_json::from_str(r#"{"done":{"tablet":17},"at":{"straight":2}}"#).unwrap();
        assert_eq!(p.done["tablet"],17);
        assert_eq!(p.at["straight"],2);
        assert!(p.reviews.is_empty());
        let mut s = Store { p, dir: PathBuf::new(), quiet:true };
        s.review("tablet", 3, &[Some(true),Some(false),None]);
        assert_eq!(s.review_summary("tablet"),(1,1));
        s.review("tablet", 3, &[Some(true),Some(true),Some(true)]);
        assert_eq!(s.review_summary("tablet"),(0,0));
        assert_eq!(s.p.done["tablet"],17);
    }
    #[test] fn comes_back_later_each_time() { let mut s = Store { p: Progress::default(), dir: PathBuf::new(), quiet: true }; let d = today(); s.note("line", 0.8, Level::Good); assert_eq!(s.p.skills["line"].due, d + 1); s.note("line", 0.8, Level::Good); assert_eq!(s.p.skills["line"].due, d + 1); s.p.skills.get_mut("line").unwrap().due = d; s.note("line", 0.7, Level::Good); assert_eq!(s.p.skills["line"].due, d + 3); s.note("line", 3.0, Level::Off); assert_eq!(s.due_skills().len(), 0); assert!(s.p.skills["line"].weak && s.p.skills["line"].due == d + 1); }
}

#[cfg(test)]
mod gallery_tests {
    use super::*;
    #[test] fn bounded_history_preserves_files_and_statistics(){
        let dir=std::env::temp_dir().join(format!("smock-gallery-{}-{}",std::process::id(),crate::io::new_id()));
        std::fs::create_dir_all(dir.join("works")).unwrap();
        for n in 1..=20 {
            let w=Work{lesson:"tablet".into(),step:n,kind:if n<=10{"free".into()}else{"line".into()},day:1,miss:n as f32,strokes:vec![],small:None};
            std::fs::write(dir.join("works").join(format!("{n:05}.bin")),lz4_flex::compress_prepend_size(&serde_json::to_vec(&w).unwrap())).unwrap();
        }
        let g=Store::gallery(&dir,20);assert_eq!(g.unread,0);assert_eq!(g.groups[0].examples.len(),3);assert_eq!(g.groups[0].examples[0].step,8);assert_eq!(g.groups[1].examples.len(),2);assert_eq!(g.groups[1].examples[0].step,11);assert_eq!(g.groups[1].examples[1].step,20);assert_eq!(g.groups[1].misses.len(),10);
        assert_eq!(std::fs::read_dir(dir.join("works")).unwrap().count(),20);std::fs::remove_dir_all(dir).unwrap();
    }
}
