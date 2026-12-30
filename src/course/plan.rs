//! The lessons. They are plain text (stage1.txt and so on), so that new ones need no code.
use super::say2;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Two(pub &'static str, pub &'static str);
impl Two { pub fn s(&self) -> &'static str { say2(self.0, self.1) } }
#[derive(Clone, Debug)]
pub struct Bag(Vec<(&'static str, &'static str)>);
impl Bag {
    pub fn get(&self, k: &str) -> Option<&'static str> { self.0.iter().find(|p| p.0 == k).map(|p| p.1) }
    pub fn text(&self, k: &str, or: &'static str) -> &'static str { self.get(k).unwrap_or(or) }
    pub fn num(&self, k: &str, or: f32) -> f32 { self.get(k).and_then(|v| v.parse().ok()).unwrap_or(or) }
    pub fn on(&self, k: &str) -> bool { self.get(k).is_some_and(|v| v != "0") }
}
#[derive(Clone, Debug)]
pub enum Step {
    /// A moving picture and a few words.
    Learn { scene: &'static str, with: Bag, text: Two },
    Drill { kind: &'static str, with: Bag, text: Two },
    /// A shortcut, learnt by using it.
    Key { key: &'static str, text: Two },
    /// Drawing something of one's own. Not judged; some questions to look at it with.
    Free { with: Bag, text: Two, ask: Vec<Two> },
}
#[derive(Clone, Debug)]
pub struct Lesson { pub id: &'static str, pub stage: usize, pub name: Two, pub goal: Two, pub art: &'static str, pub steps: Vec<Step>, pub minutes: u32, /// The drill that is brought back later.
    pub back: Option<usize> }
#[derive(Clone, Debug)]
pub struct Stage { pub name: Two, pub goal: Two, pub end: Two, /// What later lessons will be about, while they are not there yet.
    pub soon: Vec<Two> }
pub struct Plan { pub stages: Vec<Stage>, pub lessons: Vec<Lesson> }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Track { Fundamentals, Tools, Game }
impl Lesson {
    pub fn track(&self) -> Track {
        match self.id {
            "groupmask" | "softtransition" | "colourwithoutloss" => Track::Tools,
            "gameview" => Track::Game,
            _ if self.stage == 6 => Track::Game,
            _ => Track::Fundamentals,
        }
    }
}
pub fn next_in_track(i: usize) -> Option<usize> {
    let p = plan();
    let track = p.lessons.get(i)?.track();
    (i + 1..p.lessons.len()).find(|&j| !p.lessons[j].steps.is_empty() && p.lessons[j].track() == track)
}


pub fn plan() -> &'static Plan { static P: OnceLock<Plan> = OnceLock::new(); P.get_or_init(|| read(&[include_str!("stage1.txt"), include_str!("stage2.txt"), include_str!("stage3.txt"), include_str!("stage4.txt"), include_str!("stage5.txt"), include_str!("stage6.txt"), include_str!("stage7.txt"), include_str!("later.txt")])) }
fn two(s: &'static str) -> Two { match s.split_once(" | ") { Some((a, b)) => Two(a.trim(), b.trim()), None => Two(s.trim(), s.trim()) } }
pub fn bag(w: std::str::SplitWhitespace<'static>) -> Bag { Bag(w.map(|p| p.split_once('=').unwrap_or((p, "1"))).collect()) }
/// `word args | English | Vietnamese`, one step a line.
fn read(files: &[&'static str]) -> Plan {
    let mut p = Plan { stages: vec![], lessons: vec![] };
    for l in files.iter().flat_map(|f| f.lines()) {
        let l = l.trim();
        if l.is_empty() || l.starts_with('#') { continue; }
        let (word, rest) = l.split_once(' ').unwrap_or((l, ""));
        // A step without any settings begins with its words.
        let (args, text) = if let Some(t) = rest.strip_prefix("| ") { ("", two(t)) } else { rest.split_once(" | ").map_or((rest, Two("", "")), |(a, t)| (a, two(t))) };
        let mut w = args.split_whitespace();
        match word {
            "stage" => p.stages.push(Stage { name: two(rest), goal: Two("", ""), end: Two("", ""), soon: vec![] }),
            "aim" => p.stages.last_mut().unwrap().goal = two(rest),
            "end" => p.stages.last_mut().unwrap().end = two(rest),
            "soon" => p.stages.last_mut().unwrap().soon.push(two(rest)),
            "lesson" => { let id = w.next().unwrap(); let art = w.next().unwrap_or(id); p.lessons.push(Lesson { id, art, stage: p.stages.len() - 1, name: text, goal: Two("", ""), steps: vec![], minutes: 15, back: None }); }
            _ => {
                let n = p.lessons.last_mut().unwrap();
                match word {
                    "goal" => n.goal = two(rest),
                    "learn" => { let scene = w.next().unwrap(); n.steps.push(Step::Learn { scene, with: bag(w), text }) }
                    "drill" => { let kind = w.next().unwrap(); let with = bag(w); if with.on("back") { n.back = Some(n.steps.len()); } n.steps.push(Step::Drill { kind, with, text }) }
                    "key" => n.steps.push(Step::Key { key: w.next().unwrap(), text }),
                    "free" => n.steps.push(Step::Free { with: bag(w), text, ask: vec![] }),
                    "ask" => if let Some(Step::Free { ask, .. }) = n.steps.last_mut() { ask.push(two(rest)); },
                    _ => debug_assert!(false, "{l}"),
                }
            }
        }
    }
    p
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn optional_tracks_do_not_block_the_core() {
        let p = plan();
        assert_eq!(p.lessons.len(), 137);
        assert_eq!(p.lessons.iter().filter(|l| l.track() == Track::Tools).count(), 3);
        assert_eq!(p.lessons.iter().filter(|l| l.track() == Track::Game).count(), 16);
        assert_eq!(p.lessons.iter().filter(|l| l.track() == Track::Fundamentals).count(), 118);
        for track in [Track::Fundamentals, Track::Tools, Track::Game] {
            let mut i = p.lessons.iter().position(|l| l.track() == track).unwrap();
            let mut n = 1;
            while let Some(j) = next_in_track(i) {
                assert!(j > i && p.lessons[j].track() == track);
                i = j; n += 1;
            }
            assert_eq!(n, p.lessons.iter().filter(|l| l.track() == track).count());
        }
    }
    #[test] fn no_lesson_shares_its_name() { let mut v: Vec<_> = plan().lessons.iter().filter(|l| !l.steps.is_empty()).map(|l| l.id).collect(); let n = v.len(); v.sort(); v.dedup(); assert_eq!(v.len(), n); }
    #[test] fn every_word_is_there_twice() {
        let p = plan(); let mut ids: Vec<&str> = vec![];
        let ok = |t: &Two, id: &str| { assert!(!t.0.is_empty() && !t.1.is_empty() && t.0 != t.1, "{id}: {t:?}"); assert!(t.0.is_ascii(), "{id}: {}", t.0); assert!(!t.1.is_ascii() || t.1.len() < 14, "{id}: {}", t.1); assert!(![t.0, t.1].iter().any(|t| t.contains(" | ") || t.contains('—')), "{id}"); };
        for l in &p.lessons {
            assert!(!ids.contains(&l.id), "{} twice", l.id); ids.push(l.id); ok(&l.name, l.id); ok(&l.goal, l.id); assert!(l.steps.iter().any(|s| matches!(s, Step::Free { .. })), "{}", l.id);
            assert!(super::super::art::known(l.art), "no sign {}", l.art);
            for s in &l.steps { match s { Step::Learn { text, .. } | Step::Drill { text, .. } | Step::Key { text, .. } => ok(text, l.id), Step::Free { text, ask, .. } => { ok(text, l.id); assert!(!ask.is_empty()); for a in ask { ok(a, l.id); } } } if let Step::Key { key, .. } = s { assert!(super::super::room::KEYS.iter().any(|k| k.0 == *key), "{key}"); } }
        }
        for s in &p.stages { ok(&s.name, "stage"); ok(&s.goal, s.name.0); }
    }
}
