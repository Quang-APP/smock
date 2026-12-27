//! Looks at what was drawn and says where it went off and what to do about it. It only judges what can be
//! measured: how steady, how straight, how far off. Whether a drawing is beautiful is not its business.
use super::{geo::*, solid::{Line, Need, Part}, say2};
use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Dot { pub p: Vec2, pub k: f32, pub t: f32 }
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Stroke { pub dots: Vec<Dot>, pub mouse: bool, /// How often the hand went over the place before the pen came down.
    pub tries: u8, /// Light pencil under the drawing.
    #[serde(default)] pub soft: bool, /// Thickness of the pen on the page; nothing means the usual one.
    #[serde(default)] pub wide: f32, /// Paint instead of a line of ink: what it does, and its colour.
    #[serde(default)] pub paint: Option<(u8, [u8; 3])> }
impl Stroke {
    pub fn fat(&self) -> f32 { if self.wide > 0.0 { self.wide } else { 4.5 } }
    pub fn way(&self) -> Vec<Vec2> { self.dots.iter().map(|d| d.p).collect() }
    pub fn long(&self) -> f32 { self.dots.windows(2).map(|w| w[0].p.distance(w[1].p)).sum() }
    pub fn secs(&self) -> f32 { self.dots.last().map_or(0.0, |d| d.t) - self.dots.first().map_or(0.0, |d| d.t) }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Aim {
    Tap(Vec2),
    /// Follow a lane of this half width.
    Trail(Vec<Vec2>, f32),
    Line(Vec2, Vec2),
    /// Any line about this long in this direction, starting near a point.
    Loose(Vec2, Vec2),
    Curve(Vec<Vec2>),
    /// `true`: only the way it lies and its width count, not how open it is.
    Round(Ell, bool),
    /// 0: grows, 1: fades, 2: swells in the middle, 3: stays light.
    Weight(Vec2, Vec2, u8),
    /// The second arm of an angle: from here, that way.
    Angle(Vec2, Vec2, Vec2),
    /// From here towards that point, about this long.
    Toward(Vec2, Vec2, f32),
    /// How something leans: a line through these two points, a little longer or shorter.
    Tilt(Vec2, Vec2),
    /// A height to be found between these corners, and how far off it may be.
    Mark(f32, Vec2, Vec2, f32),
    /// The height of the eyes in a small picture.
    Level(f32, Vec2, Vec2),
    /// A point to find in a small picture.
    Find(Vec2, Vec2, Vec2),
    /// The right one of a few things, to be tapped: its corners, and those of the whole picture.
    Pick(Vec2, Vec2, Vec2, Vec2),
    /// A circle in space; its square is given.
    Wheel(Ell),
    /// Someone upright: from the ground to the top of the head.
    Tall(Vec2, Vec2),
    /// The way the light comes from, in a small picture.
    Ray(Vec2, Vec2, Vec2),
    /// The line where light turns into shadow, in a small picture.
    Edge(Vec<Vec2>, Vec2, Vec2),
}
impl Aim {
    pub fn points(&self) -> Vec<Vec2> { match self { Aim::Tap(p) => vec![*p], Aim::Trail(v, _) | Aim::Curve(v) => v.clone(), Aim::Line(a, b) | Aim::Loose(a, b) | Aim::Weight(a, b, _) | Aim::Angle(a, b, _) => vec![*a, *b], Aim::Round(e, _) | Aim::Wheel(e) => e.all(), Aim::Toward(a, v, l) => vec![*a, *a + (*v - *a).normalize() * *l], Aim::Level(y, lo, hi) => vec![vec2(lo.x + 14.0, *y), vec2(hi.x - 14.0, *y)], Aim::Tilt(a, b) => vec![*a, *b], Aim::Mark(y, lo, hi, _) => vec![vec2(lo.x + 14.0, *y), vec2(hi.x - 14.0, *y)], Aim::Find(p, ..) => vec![*p], Aim::Pick(a, z, ..) => vec![(*a + *z) * 0.5], Aim::Tall(a, b) => vec![*a, *b], Aim::Ray(d, lo, hi) => { let c = (*lo + *hi) * 0.5; vec![c + *d * 150.0, c + *d * 45.0] } Aim::Edge(v, ..) => v.clone() } }
    /// How badly a stroke fits it; less than about 1 can be meant for it.
    pub fn far(&self, s: &Stroke) -> f32 {
        let (Some(a), Some(b)) = (s.dots.first(), s.dots.last()) else { return 9.0 };
        let ends = |p: Vec2, q: Vec2, k: f32| { let r = (p.distance(q) * k).max(34.0); let f = |a: Vec2, b: Vec2| (a.distance(p) + b.distance(q)) / (2.0 * r); f(a.p, b.p).min(f(b.p, a.p)) };
        match self {
            Aim::Tap(p) => a.p.distance(*p) / 90.0,
            Aim::Trail(v, _) | Aim::Curve(v) => ends(v[0], *v.last().unwrap(), 0.3),
            Aim::Tilt(p, q) => { let m = (a.p + b.p) * 0.5; m.distance((*p + *q) * 0.5) / 60.0 + slant(*q - *p, b.p - a.p).abs() / 90.0 }
            Aim::Line(p, q) | Aim::Loose(p, q) | Aim::Weight(p, q, _) => ends(*p, *q, 0.3),
            Aim::Angle(p, q, _) => a.p.distance(*p).min(b.p.distance(*p)) / 60.0 + if s.long() < p.distance(*q) * 0.3 { 1.0 } else { 0.0 },
            Aim::Toward(p, v, l) => { let (a, b) = if a.p.distance(*p) < b.p.distance(*p) { (a.p, b.p) } else { (b.p, a.p) }; a.distance(*p) / 60.0 + turn(*v - *p, b - a).abs() / 50.0 + if a.distance(b) < l * 0.3 { 1.0 } else { 0.0 } }
            Aim::Level(_, lo, hi) | Aim::Mark(_, lo, hi, _) | Aim::Find(_, lo, hi) | Aim::Pick(_, _, lo, hi) | Aim::Ray(_, lo, hi) | Aim::Edge(_, lo, hi) => { let q = if matches!(self, Aim::Find(..) | Aim::Pick(..)) { a.p } else { (a.p + b.p) * 0.5 }; if q.cmpgt(*lo).all() && q.cmplt(*hi).all() { 0.2 } else { 5.0 } }
            Aim::Tall(p, q) => a.p.distance(*p).min(b.p.distance(*p)) / 55.0 + if s.long() < p.distance(*q) * 0.2 { 1.0 } else { 0.0 },
            Aim::Round(e, _) | Aim::Wheel(e) => { let (lo, hi) = bounds(s.way()); ((lo + hi) * 0.5).distance(e.c) / (e.a * 0.7).max(24.0) + if s.long() < e.a * 2.0 { 1.0 } else { 0.0 } }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fault {
    Slow, Shaky, Bow(f32), Hook, Start(f32), Short, Over, Veer(f32), Hasty, Lump, Shape, Off,
    Open, Point, Tilt(f32), Wide, Narrow, Lane, Once, Flat, Turned, Jump, Heavy,
    Angle(f32), Gap, Missing(u32), Lean(f32), Edge(f32), Fan, Long, Brief, Rim(f32), Rounder, FarEnd, Unread,
    Vanish(f32), Beside, High, Low, Away, Tall, Small, Stands(f32),
    Sun(f32), Grazing, Bare, Patch, Choice, Slope(f32), Aside, MarkHigh, MarkLow, MixLight, MixDark, MixLoud, MixGrey, MixHue, Against, Weak, TooDark, TooLight, Border, HardEdge, SoftEdge, NoShadow, ShadowOff,
}
/// What to say about it: what happened, and what to do next time.
pub fn words(f: Fault) -> (String, String) {
    let d = |v: f32| format!("{:.0}°", v.abs());
    let w = |a: &'static str, b: &'static str, c: &'static str, e: &'static str| (say2(a, b).to_string(), say2(c, e).to_string());
    match f {
        Fault::Slow => w("The line trembles because it was drawn slowly", "Nét bị run vì kéo chậm", "Hover over it two or three times, then draw it in one go, about twice as fast. Missing the end is fine.", "Lướt thử trên không hai ba lần, rồi kéo một hơi, nhanh gấp đôi. Trượt điểm cuối cũng không sao."),
        Fault::Shaky => w("The line trembles", "Nét bị run", "Loosen your grip and let the forearm move, not the fingers.", "Cầm bút lỏng hơn và để cẳng tay đi, đừng dùng ngón tay."),
        Fault::Bow(_) => w("The lines bend like a bow", "Nét bị cong như cánh cung", "Your hand is turning about the wrist. Keep the wrist still and push the whole forearm along the line.", "Tay đang xoay quanh cổ tay. Giữ yên cổ tay, đẩy cả cẳng tay đi dọc theo nét."),
        Fault::Hook => w("The end of the line has a hook", "Đuôi nét bị móc", "Lift the pen while the hand is still moving. Don't stop first.", "Nhấc bút khi tay còn đang đi, đừng dừng lại rồi mới nhấc."),
        Fault::Start(_) => w("The start missed the dot", "Điểm đầu chưa trúng chấm", "Take your time to put the pen down. Only the stroke itself has to be quick.", "Đặt bút xuống cứ từ từ. Chỉ lúc kéo mới cần nhanh."),
        Fault::Short => w("The line stops too early", "Nét dừng sớm quá", "Look at the end dot, not at the pen, and draw through it.", "Nhìn vào chấm cuối chứ đừng nhìn đầu bút, và kéo qua luôn chấm đó."),
        Fault::Over => w("The line runs past its end", "Nét chạy quá điểm cuối", "Good speed. On the hover, practise lifting off right above the end dot.", "Tốc độ vậy là tốt. Lúc lướt thử, tập nhấc tay ngay trên chấm cuối."),
        Fault::Veer(v) => (format!("{} {}", say2("The line went off by about", "Nét lệch hướng khoảng"), d(v)), say2("Keep your eyes on the end dot. The hand follows the eye.", "Mắt nhìn chấm cuối. Tay sẽ đi theo mắt.").into()),
        Fault::Hasty => w("Quick, but it lands far away", "Nhanh nhưng đáp xa chỗ cần tới", "Slow down a little, and hover twice before each stroke.", "Chậm lại một chút, và lướt thử hai lần trước mỗi nét."),
        Fault::Lump => w("The curve has flat spots or bumps", "Đường cong có chỗ gãy hoặc phẳng", "Draw it as one swing without stopping on the way.", "Vẽ như một cú vung, không dừng giữa đường."),
        Fault::Shape => w("The curve bends in another place", "Đường cong phình sai chỗ", "Before drawing, find the point where it bends most and hover through that point.", "Trước khi vẽ, tìm chỗ cong nhất rồi lướt thử đi qua đúng chỗ đó."),
        Fault::Off => w("It left the path", "Nét ra ngoài đường", "Look a little ahead of the pen, not at the pen itself.", "Nhìn trước đầu bút một đoạn, đừng nhìn ngay đầu bút."),
        Fault::Open => w("The round isn't closed", "Vòng chưa khép kín", "Go around twice without stopping, then lift.", "Đi liền hai vòng không dừng rồi mới nhấc bút."),
        Fault::Point => w("The round has corners or flat sides", "Vòng bị nhọn hoặc phẳng một bên", "Go a bit faster and keep the same speed all the way around, also at the narrow ends.", "Đi nhanh hơn một chút, đều tay suốt cả vòng, kể cả ở hai đầu hẹp."),
        Fault::Tilt(v) => (format!("{} {}", say2("It leans the wrong way by about", "Bị nghiêng sai khoảng"), d(v)), say2("The short width lies along the axis. Hover along the axis first, then across it.", "Chiều hẹp phải nằm dọc theo trục. Lướt thử dọc trục trước, rồi mới lướt ngang.").into()),
        Fault::Wide => w("It's too round", "Vẽ tròn quá", "Compare the short width with the long one before you start.", "Trước khi vẽ, so chiều hẹp với chiều dài."),
        Fault::Narrow => w("It's too flat", "Vẽ dẹt quá", "Compare the short width with the long one before you start.", "Trước khi vẽ, so chiều hẹp với chiều dài."),
        Fault::Lane => w("The size doesn't fit its place", "Cỡ chưa vừa chỗ", "Hover until your circle touches the marks, then put the pen down without stopping.", "Lướt thử tới khi vòng chạm các mốc, rồi hạ bút luôn mà không dừng."),
        Fault::Once => w("You went around only once", "Mới đi một vòng", "Go around twice. The second round evens out the first.", "Đi hai vòng liền. Vòng sau sẽ sửa vòng trước."),
        Fault::Flat => w("The line has the same width everywhere", "Nét đậm đều từ đầu tới cuối", "Start with almost no pressure and let the weight of the hand come in slowly.", "Bắt đầu gần như không nhấn, rồi để sức nặng của tay vào dần."),
        Fault::Turned => w("It gets thicker at the wrong end", "Nét đậm ở sai đầu", "Look which end is thick before you put the pen down.", "Xem đầu nào đậm rồi hãy đặt bút."),
        Fault::Jump => w("The width jumps", "Độ đậm bị nhảy", "Change the pressure over the whole line, not all at once.", "Đổi lực nhấn dần trên cả nét, đừng nhấn đột ngột."),
        Fault::Heavy => w("Too heavy for a light line", "Nhấn hơi mạnh so với nét nhẹ", "Let the pen barely touch. You should be able to draw over it later.", "Để bút chỉ chạm nhẹ. Nét này sau còn vẽ đè lên."),
        Fault::Angle(v) => (if v > 0.0 { format!("{} {}", say2("Your angles come out too wide, by about", "Góc của bạn rộng hơn thật khoảng"), d(v)) } else { format!("{} {}", say2("Your angles come out too narrow, by about", "Góc của bạn hẹp hơn thật khoảng"), d(v)) }, say2("The eye pulls every angle towards a right angle. Ask yourself: how far is this from upright?", "Mắt hay kéo mọi góc về phía góc vuông. Tự hỏi: cạnh này nghiêng bao xa so với đường thẳng đứng?").into()),
        Fault::Gap => w("Some corners don't meet", "Có góc chưa khép", "Mark the corner points first, then draw from point to point.", "Chấm các góc trước, rồi mới nối từ điểm này sang điểm kia."),
        Fault::Missing(n) => (format!("{} {n}", say2("Lines still missing:", "Số nét còn thiếu:")), say2("They are shown in red. Count the lines on the model before you start.", "Chúng được tô đỏ. Đếm số nét trên mẫu trước khi vẽ.").into()),
        Fault::Lean(v) => (format!("{} {}", say2("The whole drawing leans by about", "Cả hình bị nghiêng khoảng"), d(v)), say2("Draw the upright line first and check it against the edge of the page.", "Vẽ nét thẳng đứng trước, rồi so nó với mép giấy.").into()),
        Fault::Edge(v) => (format!("{} {}", say2("The red line is off by about", "Nét màu đỏ lệch khoảng"), d(v)), say2("Put a dot at both ends first, compare the slope with the model, then draw.", "Chấm hai đầu trước, so độ nghiêng với mẫu, rồi mới kéo.").into()),
        Fault::Fan => w("Lines that run away from you spread apart", "Các cạnh đi ra xa đang loe ra", "Such lines come closer to each other the farther they go. Make the far end a little narrower.", "Càng đi ra xa chúng càng chụm lại. Vẽ đầu ở xa hẹp hơn một chút."),
        Fault::Long => w("The red line is too long", "Nét màu đỏ dài quá", "Measure: how often does the shortest line fit into it?", "Đo thử: cạnh ngắn nhất nằm vừa trong nó mấy lần?"),
        Fault::Brief => w("The red line is too short", "Nét màu đỏ ngắn quá", "Measure: how often does the shortest line fit into it?", "Đo thử: cạnh ngắn nhất nằm vừa trong nó mấy lần?"),
        Fault::Rim(v) => (format!("{} {}", say2("The rim is turned by about", "Vành bị xoay lệch khoảng"), d(v)), say2("The short width of a rim always lies along the middle line of the form.", "Chiều hẹp của vành luôn nằm dọc theo đường tâm của khối.").into()),
        Fault::Rounder => w("The rim is too flat or too round", "Vành quá dẹt hoặc quá tròn", "The more you look into the opening, the rounder the rim.", "Càng nhìn thấy nhiều phần miệng thì vành càng tròn."),
        Fault::FarEnd => w("The two rims don't fit together", "Hai vành chưa ăn khớp nhau", "Of two rims on one form, the farther one is a little smaller and a little rounder.", "Trong hai vành của một khối, vành ở xa nhỏ hơn và tròn hơn một chút."),
        Fault::Vanish(v) => (format!("{} {}", say2("Lines miss the vanishing point, by about", "Nét chạy trượt điểm tụ, lệch khoảng"), d(v)), say2("Hover from the corner all the way to the point first. Then draw only the piece you need.", "Lướt thử từ góc tới tận điểm tụ trước. Rồi chỉ vẽ đoạn mình cần.").into()),
        Fault::Beside => w("The red line lies beside its place", "Nét màu đỏ nằm lệch chỗ", "Find both of its ends first. One comes from a mark, the other from where two lines cross.", "Tìm hai đầu của nó trước. Một đầu từ chấm cho sẵn, đầu kia từ chỗ hai đường cắt nhau."),
        Fault::High => w("You set the eyes too high", "Bạn đặt tầm mắt cao quá", "Look for a thing whose top you just can't see any more: your eyes are at that height.", "Tìm món đồ mà bạn vừa vặn không còn thấy mặt trên: tầm mắt nằm ngang chỗ đó."),
        Fault::Low => w("You set the eyes too low", "Bạn đặt tầm mắt thấp quá", "Whenever you see the top of a thing, your eyes are above it.", "Còn thấy mặt trên của món nào thì tầm mắt cao hơn món đó."),
        Fault::Away => w("The lines meet somewhere else", "Các đường gặp nhau ở chỗ khác", "Follow two long lines with the pen in the air. Where they cross, that's it.", "Đưa bút trên không theo hai đường dài. Chúng cắt nhau ở đâu thì chính là đó."),
        Fault::Tall => w("They come out too tall", "Người vẽ cao quá", "See where the horizon cuts the first person. It cuts everyone on this ground at the same place.", "Xem đường chân trời cắt người đầu tiên ở đâu. Ai đứng trên mặt đất này cũng bị cắt ở đúng chỗ đó."),
        Fault::Small => w("They come out too small", "Người vẽ thấp quá", "See where the horizon cuts the first person. It cuts everyone on this ground at the same place.", "Xem đường chân trời cắt người đầu tiên ở đâu. Ai đứng trên mặt đất này cũng bị cắt ở đúng chỗ đó."),
        Fault::Stands(v) => (format!("{} {}", say2("They lean by about", "Người bị nghiêng khoảng"), d(v)), say2("Compare with the edge of the page before you pull the line.", "So với mép giấy trước khi kéo nét.").into()),
        Fault::Sun(v) => (format!("{} {}", say2("The light comes from another side, off by about", "Ánh sáng tới từ phía khác, lệch khoảng"), d(v)), say2("Find the lightest side first, then the darkest. The light comes from the light one.", "Tìm mặt sáng nhất trước, rồi mặt tối nhất. Ánh sáng tới từ phía mặt sáng.").into()),
        Fault::Grazing => w("The edge of the light runs elsewhere", "Ranh giới sáng tối nằm chỗ khác", "It stands square to the light. Imagine cutting the form in half: one half looks at the light, one looks away.", "Nó vuông góc với hướng sáng. Tưởng tượng cắt đôi khối: một nửa nhìn về nguồn sáng, nửa kia quay đi."),
        Fault::Bare => w("There is hardly any tone yet", "Gần như chưa có độ xám nào", "Fill the dark sides first. They carry the picture.", "Tô các mặt tối trước. Chúng gánh cả bức tranh."),
        Fault::Against => w("Light and shadow are on the wrong sides", "Sáng tối bị ngược phía", "Look at the small form beside it: where is its light side? The same side is light on yours.", "Nhìn khối nhỏ bên cạnh: phía nào của nó sáng? Khối của bạn cũng sáng ở phía đó."),
        Fault::Choice => w("Not this one", "Không phải cái này", "Look again at the blue frame.", "Nhìn lại khung màu xanh."),
        Fault::Slope(v) => (say2("The lean is not right", "Độ nghiêng chưa đúng").into(), format!("{} {v:.0}°. {}", say2("On average it is off by", "Trung bình lệch"), say2("Hold the pen against the two points first, then draw.", "Áp thân bút vào hai điểm đó trước, rồi mới kéo."))),
        Fault::Aside => w("Right lean, wrong place", "Đúng độ nghiêng, sai chỗ", "The line has to go through both joints.", "Đường này phải đi qua cả hai khớp."),
        Fault::MarkHigh => w("Your marks sit too high", "Các mốc của bạn cao quá", "Measure: take one length and lay it down again and again.", "Hãy đo: lấy một độ dài rồi đặt xuống nhiều lần."),
        Fault::MarkLow => w("Your marks sit too low", "Các mốc của bạn thấp quá", "Measure: take one length and lay it down again and again.", "Hãy đo: lấy một độ dài rồi đặt xuống nhiều lần."),
        Fault::MixLight => w("Your colour is too light", "Màu của bạn sáng quá", "Lightness comes first. In the square, go straight down.", "Độ sáng quan trọng nhất. Trong ô vuông, kéo thẳng xuống."),
        Fault::MixDark => w("Your colour is too dark", "Màu của bạn tối quá", "Lightness comes first. In the square, go straight up.", "Độ sáng quan trọng nhất. Trong ô vuông, kéo thẳng lên."),
        Fault::MixLoud => w("Your colour is too strong", "Màu của bạn rực quá", "It holds more grey than it seems. In the square, go to the left.", "Nó xám hơn bạn tưởng. Trong ô vuông, kéo sang trái."),
        Fault::MixGrey => w("Your colour is too grey", "Màu của bạn xám quá", "In the square, go to the right.", "Trong ô vuông, kéo sang phải."),
        Fault::MixHue => w("The hue is off", "Sai sắc màu", "Light and strength are close. Turn the ring a little, and compare again.", "Độ sáng và độ rực gần đúng rồi. Xoay vòng màu một chút rồi so lại."),
        Fault::Patch => w("Not the same tone yet", "Chưa đúng độ", "The small squares show the right one. Squint and compare it with yours.", "Ô vuông nhỏ cho thấy độ đúng. Nheo mắt so với ô bạn đã tô."),
        Fault::Weak => w("Light and dark are too close to each other", "Sáng và tối quá gần nhau", "Use the whole range. The dark side may really be dark.", "Dùng hết dải độ xám. Mặt tối cứ mạnh dạn tối hẳn."),
        Fault::TooDark => w("The red part is lighter than you painted it", "Phần màu đỏ sáng hơn bạn tô", "Ask of each side: how squarely does the light hit it?", "Với từng mặt hãy tự hỏi: ánh sáng chiếu vào nó thẳng tới mức nào?"),
        Fault::TooLight => w("The red part is darker than you painted it", "Phần màu đỏ tối hơn bạn tô", "Squint at the model: small differences go away and the true dark stays.", "Nheo mắt nhìn mẫu: khác biệt nhỏ biến mất, chỉ còn chỗ thật sự tối."),
        Fault::Border => w("The tones are right, their border lies elsewhere", "Độ xám đúng rồi, nhưng ranh giới nằm chỗ khác", "Draw the border as one clean curve first, then fill.", "Vẽ đường ranh giới bằng một nét cong gọn trước, rồi mới tô."),
        Fault::HardEdge => w("On a round form the shadow begins softly", "Trên khối tròn, bóng bắt đầu từ từ", "Take the blender (S) and go along the border, not across it.", "Lấy cọ hòa màu (S) rồi đi dọc theo ranh giới, đừng đi ngang."),
        Fault::SoftEdge => w("An edge of a box stays sharp", "Cạnh của cái hộp thì phải sắc", "Where a form turns suddenly, the tone changes suddenly. Don't blend there.", "Chỗ khối gập đột ngột thì độ xám đổi đột ngột. Đừng hòa màu ở đó."),
        Fault::NoShadow => w("Part of the shadow on the ground is missing", "Còn thiếu một phần bóng trên mặt đất", "It begins where the form stands and runs away from the light.", "Bóng bắt đầu từ chân khối và chạy ra phía ngược với nguồn sáng."),
        Fault::ShadowOff => w("The shadow covers ground that is lit", "Bóng lấn sang chỗ đất có nắng", "Find the tip first: go from the top corner along the light down to the ground.", "Tìm đỉnh bóng trước: từ góc trên, đi theo hướng sáng xuống tới đất."),
        Fault::Unread => w("I can't make out the lines of this one", "Mình chưa đọc được hình này", "Compare it yourself with the blue lines. If it's close, go on.", "Bạn tự so với nét xanh nhé. Thấy gần đúng thì đi tiếp."),
    }
}

/// One stroke, judged. `miss`: 1 is just good enough, less is better.
#[derive(Clone, PartialEq, Debug)]
pub struct Look { pub miss: f32, pub fault: Option<Fault> }
impl Look { pub fn good(&self) -> bool { self.miss <= 1.0 } pub fn near(&self) -> bool { self.miss <= 1.8 } }
fn worst(v: Vec<(f32, Fault)>) -> Look { let m = v.into_iter().max_by(|a, b| a.0.total_cmp(&b.0)); match m { Some((m, f)) => Look { miss: m, fault: (m > 1.0).then_some(f) }, None => Look { miss: 0.0, fault: None } } }

/// How a line is, apart from where it should be.
pub struct Feel { pub long: f32, pub bow: f32, pub wobble: f32, pub hook: f32, pub speed: f32, pub dir: Vec2 }
pub fn feel(s: &Stroke) -> Feel {
    let v = even(&s.way(), 80);
    let (a, b) = (v[0], v[79]);
    let long = a.distance(b).max(1.0);
    let (c, d, _) = straight(&v);
    let q: Vec<(f32, f32)> = v.iter().map(|p| ((*p - c).dot(d) / long * 2.0, d.perp_dot(*p - c))).collect();
    let bow = { let f = poly(&q, 2); f[2] };
    let soft = poly(&q[4..76], 4);
    let wobble = (q[4..76].iter().map(|(x, y)| (y - worth(&soft, *x)).powi(2)).sum::<f32>() / 72.0).sqrt();
    // What the middle promises for the end, and what the end does.
    let mid = poly(&q[8..72], 2);
    let hook = [0, 1, 78, 79].iter().map(|i| (q[*i].1 - worth(&mid, q[*i].0)).abs()).fold(0.0, f32::max);
    Feel { long, bow, wobble, hook, speed: s.long() / s.secs().max(0.03), dir: d }
}
const SLOW: f32 = 420.0;
fn steady(f: &Feel, band: f32) -> Vec<(f32, Fault)> {
    let shake = f.wobble / (0.9 + f.long * 0.0032) / band;
    vec![(shake, if f.speed < SLOW { Fault::Slow } else { Fault::Shaky }), (f.bow.abs() / (2.5 + f.long * 0.016) / band, Fault::Bow(f.bow.signum())), (f.hook / (5.0 + f.long * 0.022) / band, Fault::Hook)]
}

/// `band`: how much is let pass; 1 for a sure hand, more for a beginner.
pub fn look(aim: &Aim, s: &Stroke, band: f32) -> Look {
    let w = s.way();
    match aim {
        Aim::Tap(p) => worst(vec![(w[0].distance(*p) / (15.0 * band), Fault::Start(0.0))]),
        Aim::Trail(v, half) => { let e = even(&w, 90); let out = e.iter().filter(|p| nearest(v, **p).0.distance(**p) > half * (0.7 + 0.3 * band)).count() as f32 / 90.0; let all = nearest(v, *w.last().unwrap()).1.max(nearest(v, w[0]).1); worst(vec![(out / 0.07, Fault::Off), (if all < 0.85 { 2.0 } else { 0.0 }, Fault::Short)]) }
        Aim::Loose(a, b) => { let f = feel(s); let mut o = steady(&f, band); let t = slant(*b - *a, f.dir).abs(); if t > 14.0 { o.push((t / 14.0, Fault::Veer(t))); } if f.long < a.distance(*b) * 0.55 { o.push((1.6, Fault::Short)); } worst(o) }
        Aim::Line(a, b) => {
            let (a, b) = if w[0].distance(*a) + w[w.len() - 1].distance(*b) > w[0].distance(*b) + w[w.len() - 1].distance(*a) { (*b, *a) } else { (*a, *b) };
            let f = feel(s);
            let long = a.distance(b);
            let d = (b - a) / long;
            let mut o = steady(&f, band);
            let (st, en) = (w[0].distance(a), (*w.last().unwrap() - b).dot(d));
            let side = d.perp_dot(*w.last().unwrap() - b).abs();
            let room = (13.0 + long * 0.016) * band;
            o.push((st / (13.0 * band), Fault::Start(st)));
            o.push((-en / room, Fault::Short));
            // Running past the dot a bit is what we want a beginner to do.
            o.push((en / (room * 2.2), Fault::Over));
            o.push((side / room, if f.speed > 3200.0 { Fault::Hasty } else { Fault::Veer(turn(d, *w.last().unwrap() - w[0])) }));
            worst(o)
        }
        Aim::Curve(t) => {
            let e = even(&w, 72); let mut t = even(t, 72);
            if e[0].distance(t[0]) + e[71].distance(t[71]) > e[0].distance(t[71]) + e[71].distance(t[0]) { t.reverse(); }
            let long = long(&t);
            let off = |e: &[Vec2]| e.iter().map(|p| nearest(&t, *p).0.distance(*p).powi(2)).sum::<f32>().sqrt() / 72f32.sqrt();
            // Bumps: what is left when a soft curve of low order is taken away.
            let x: Vec<f32> = (0..72).map(|i| i as f32 / 35.5 - 1.0).collect();
            let (px, py) = (poly(&x.iter().zip(&e).map(|(x, p)| (*x, p.x)).collect::<Vec<_>>(), 6), poly(&x.iter().zip(&e).map(|(x, p)| (*x, p.y)).collect::<Vec<_>>(), 6));
            let bump = (x.iter().zip(&e).map(|(x, p)| (vec2(worth(&px, *x), worth(&py, *x)) - *p).length_squared()).sum::<f32>() / 72.0).sqrt();
            let speed = s.long() / s.secs().max(0.03);
            worst(vec![(bump / (1.3 + long * 0.0036) / band, if speed < SLOW { Fault::Slow } else { Fault::Lump }), (off(&e) / (6.0 + long * 0.022) / band, Fault::Shape), (e[0].distance(t[0]).min(e[71].distance(t[71])) / (18.0 * band), Fault::Start(0.0)), ((e[71].distance(t[71]).max(e[0].distance(t[0])) - 18.0) / (16.0 + long * 0.03) / band, Fault::Short)])
        }
        Aim::Round(e, any) => round(e, *any, s, band),
        Aim::Wheel(e) => round(e, false, s, band),
        Aim::Ray(d, ..) => { let v = w[w.len() - 1] - w[0]; let t = turn(-*d, v).abs(); worst(vec![(t / (21.0 * band), Fault::Sun(t)), (if v.length() < 24.0 { 1.6 } else { 0.0 }, Fault::Short)]) }
        Aim::Edge(t, lo, hi) => { let e = even(&w, 60); let size = (hi.y - lo.y).max(1.0); let off = (e.iter().map(|p| nearest(t, *p).0.distance_squared(*p)).sum::<f32>() / 60.0).sqrt(); let back = (even(t, 40).iter().map(|p| nearest(&e, *p).0.distance_squared(*p)).sum::<f32>() / 40.0).sqrt(); worst(vec![(off.max(back) / (size * 0.036 * band), Fault::Grazing)]) }
        Aim::Toward(p, v, l) => {
            let (a, b) = if w[0].distance(*p) <= w[w.len() - 1].distance(*p) { (w[0], w[w.len() - 1]) } else { (w[w.len() - 1], w[0]) };
            let f = feel(s); let mut o = steady(&f, band); let t = slant(*v - *p, f.dir);
            o.push((t.abs() / (2.3 * band), Fault::Vanish(t))); o.push((a.distance(*p) / (15.0 * band), Fault::Start(0.0))); if a.distance(b) < l * 0.5 { o.push((1.6, Fault::Short)); }
            worst(o)
        }
        Aim::Level(y, lo, hi) => { let v = even(&w, 24); let m = v.iter().map(|p| p.y).sum::<f32>() / 24.0; let room = (hi.y - lo.y) * 0.042 * band; let t = slant(Vec2::X, feel(s).dir); worst(vec![((m - y).abs() / room, if m < *y { Fault::High } else { Fault::Low }), (t.abs() / (4.0 * band), Fault::Veer(t)), (if w[0].distance(w[w.len() - 1]) < (hi.x - lo.x) * 0.3 { 1.4 } else { 0.0 }, Fault::Short)]) }
        Aim::Tilt(a, b) => { let f = feel(s); let t = slant(*b - *a, f.dir); let d = (*b - *a).normalize_or_zero(); let m = (w[0] + w[w.len() - 1]) * 0.5; let off = (m - (*a + *b) * 0.5).dot(d.perp()).abs(); worst(vec![(t.abs() / (5.0 * band), Fault::Slope(t.abs())), (off / (18.0 * band), Fault::Aside), (if f.long < a.distance(*b) * 0.45 { 1.4 } else { 0.0 }, Fault::Short)]) }
        Aim::Mark(y, lo, hi, room) => { let v = even(&w, 24); let m = v.iter().map(|p| p.y).sum::<f32>() / 24.0; let t = slant(Vec2::X, feel(s).dir); worst(vec![((m - y).abs() / (room * band), if m < *y { Fault::MarkHigh } else { Fault::MarkLow }), (t.abs() / (6.0 * band), Fault::Veer(t)), (if w[0].distance(w[w.len() - 1]) < (hi.x - lo.x) * 0.2 { 1.4 } else { 0.0 }, Fault::Short)]) }
        Aim::Pick(a, z, ..) => if w[0].cmpge(*a).all() && w[0].cmple(*z).all() { Look { miss: 0.1, fault: None } } else { Look { miss: 2.2, fault: Some(Fault::Choice) } },
        Aim::Find(p, lo, hi) => worst(vec![(w[0].distance(*p) / ((hi.y - lo.y) * 0.055 * band), Fault::Away)]),
        Aim::Tall(p, q) => {
            let (a, b) = if w[0].distance(*p) <= w[w.len() - 1].distance(*p) { (w[0], w[w.len() - 1]) } else { (w[w.len() - 1], w[0]) };
            let h = p.distance(*q); let k = (p.y - b.y) / h - 1.0; let t = slant(-Vec2::Y, b - a); let mut o = steady(&feel(s), band * 1.3);
            o.push((k.abs() / ((0.06 + 5.0 / h) * band), if k > 0.0 { Fault::Tall } else { Fault::Small })); o.push((t.abs() / ((3.0 + 300.0 / h.max(60.0)) * band), Fault::Stands(t))); o.push((a.distance(*p) / (15.0 * band), Fault::Start(0.0)));
            worst(o)
        }
        Aim::Weight(a, b, kind) => {
            let f = feel(s);
            let n = s.dots.len();
            if n < 8 { return Look { miss: 2.0, fault: Some(Fault::Short) }; }
            // Pressure along the way, in ten parts.
            let all = s.long().max(1.0);
            let (mut k, mut c, mut done) = ([0f32; 10], [0f32; 10], 0.0);
            for i in 0..n { if i > 0 { done += s.dots[i].p.distance(s.dots[i - 1].p); } let j = ((done / all * 10.0) as usize).min(9); k[j] += s.dots[i].k; c[j] += 1.0; }
            for j in 0..10 { if c[j] > 0.0 { k[j] /= c[j]; } else if j > 0 { k[j] = k[j - 1]; } }
            if w[0].distance(*a) > w[0].distance(*b) { k.reverse(); }
            let (head, mid, tail) = ((k[0] + k[1]) / 2.0, (k[4] + k[5]) / 2.0, (k[8] + k[9]) / 2.0);
            let rise = match kind { 0 => tail - head, 1 => head - tail, 2 => mid - (head + tail) * 0.5, _ => 0.0 };
            let jump = k.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
            let mut o = steady(&f, band * 1.4);
            if *kind == 3 { let m = k.iter().sum::<f32>() / 10.0; o.push((m / (0.42 * band.sqrt()), Fault::Heavy)); o.push(((k.iter().cloned().fold(0.0, f32::max) - k[1..9].iter().cloned().fold(1.0, f32::min)) / 0.34, Fault::Jump)); }
            else if rise < -0.08 { o.push((2.4, Fault::Turned)); } else { o.push((0.26 / rise.max(0.05) / band.sqrt(), Fault::Flat)); o.push((jump / (rise.max(0.2) * 0.62), Fault::Jump)); }
            worst(o)
        }
        Aim::Angle(at, want, base) => {
            let v = if w[0].distance(*at) <= w[w.len() - 1].distance(*at) { *w.last().unwrap() - w[0] } else { w[0] - *w.last().unwrap() };
            let (a, b) = (turn(*base - *at, *want - *at), turn(*base - *at, v));
            let e = (b.abs() - a.abs()) * if a * b < 0.0 { 3.0 } else { 1.0 };
            worst(vec![(e.abs() / (5.0 * band), Fault::Angle(e))])
        }
    }
}
fn round(t: &Ell, any: bool, s: &Stroke, band: f32) -> Look {
    let w = even(&s.way(), 160);
    let Some(e) = Ell::fit(&w) else { return Look { miss: 3.0, fault: Some(Fault::Open) } };
    // How far around it goes.
    let c = e.c; let mut sum = 0.0;
    for p in w.windows(2) { sum += turn(p[0] - c, p[1] - c); }
    let turns = sum.abs() / 360.0;
    let size = (t.a + t.b) * 0.5;
    let rough = (w.iter().map(|p| e.off(*p).powi(2)).sum::<f32>() / 160.0).sqrt();
    let mut o = vec![];
    if turns < 0.93 { o.push((1.0 + (1.0 - turns) * 6.0, Fault::Open)); }
    o.push((rough / (1.6 + size * 0.036) / band, if s.long() / s.secs().max(0.03) < SLOW * 0.8 { Fault::Slow } else { Fault::Point }));
    if t.ratio() < 0.88 && e.ratio() < 0.93 { o.push((slant(t.long_way(), e.long_way()).abs() / ((5.0 + 5.0 * t.ratio()) * band), Fault::Tilt(slant(t.long_way(), e.long_way())))); }
    let r = e.ratio() - t.ratio();
    if !any { o.push((r.abs() / (0.1 * band), if r > 0.0 { Fault::Wide } else { Fault::Narrow })); }
    o.push((((e.c.distance(t.c)).max((e.a - t.a).abs())) / (7.0 + size * 0.1) / band, Fault::Lane));
    let mut l = worst(o);
    if l.good() && turns < 1.5 && size > 45.0 && !any { l.fault = Some(Fault::Once); }
    l
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, PartialOrd, Ord)]
pub enum Level { Off, Near, Good }
/// What is said about a whole page.
#[derive(Clone, Debug)]
pub struct Verdict { pub level: Level, pub good: usize, pub all: usize, pub fault: Option<Fault>, /// Drawn in blue: how it should be.
    pub right: Vec<Line>, /// Drawn in red: where it went off most.
    pub wrong: Vec<Line>, /// The strokes to draw once more.
    pub again: Vec<usize>, /// The middle of all misses, to compare with earlier days.
    pub miss: f32 }

/// Several strokes together: the fault that comes back most, not the single worst one.
pub fn sum(l: &[Option<Look>]) -> Verdict {
    let have: Vec<(usize, &Look)> = l.iter().enumerate().filter_map(|(i, l)| Some((i, l.as_ref()?))).collect();
    let all = l.len().max(1);
    let good = have.iter().filter(|l| l.1.good()).count();
    let near = have.iter().filter(|l| l.1.near()).count();
    let mut count: Vec<(Fault, f32, Vec<f32>)> = vec![];
    let val = |f: Fault| match f { Fault::Bow(v) | Fault::Veer(v) | Fault::Tilt(v) | Fault::Angle(v) | Fault::Vanish(v) | Fault::Stands(v) | Fault::Sun(v) | Fault::Slope(v) => v, _ => 0.0 };
    for (_, l) in &have { if let Some(f) = l.fault { let w = l.miss.clamp(0.4, 3.0); match count.iter_mut().find(|c| std::mem::discriminant(&c.0) == std::mem::discriminant(&f)) { Some(c) => { c.1 += w; c.2.push(val(f)); } None => count.push((f, w, vec![val(f)])) } } }
    let fault = count.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|(f, _, v)| { let m = v.iter().map(|v| v.abs()).sum::<f32>() / v.len() as f32; let s = v.iter().sum::<f32>(); match f { Fault::Veer(_) => Fault::Veer(m), Fault::Tilt(_) => Fault::Tilt(m), Fault::Vanish(_) => Fault::Vanish(m), Fault::Stands(_) => Fault::Stands(m), Fault::Sun(_) => Fault::Sun(m), Fault::Slope(_) => Fault::Slope(m), Fault::Angle(_) => Fault::Angle(if s >= 0.0 { m } else { -m }), f => f } });
    let level = if good * 10 >= all * 7 && near * 10 >= all * 8 { Level::Good } else if near * 2 >= all { Level::Near } else { Level::Off };
    let mut bad: Vec<_> = have.iter().filter(|l| !l.1.good()).collect();
    bad.sort_by(|a, b| b.1.miss.total_cmp(&a.1.miss));
    let mut m: Vec<f32> = have.iter().map(|l| l.1.miss).collect(); m.sort_by(f32::total_cmp);
    Verdict { level, good, all, fault: fault.filter(|_| level != Level::Good || good < all || matches!(have.iter().find_map(|l| l.1.fault), Some(Fault::Once))), right: vec![], wrong: vec![], again: bad.iter().take(3).map(|l| l.0).collect(), miss: m.get(m.len() / 2).copied().unwrap_or(3.0) }
}

// ---- drawings of a form ----

struct Piece { p: Vec<Vec2>, long: f32 }
fn dist(l: &Line, p: Vec2) -> (f32, Vec2) {
    match l {
        Line::Seg(a, b) => { let q = nearest(&[*a, *b], p).0; (q.distance(p), (*b - *a).normalize_or_zero()) }
        Line::Round(e, a, b) => {
            // Along the arc only; past its ends the distance to the end counts.
            let mut t = e.when(p); let m = (a + b) * 0.5; t = m + (t - m + PI).rem_euclid(TAU) - PI; let t = t.clamp(a.min(*b), a.max(*b));
            let d = e.ang; let q = e.at(t); (q.distance(p), Vec2::from_angle(d).rotate(vec2(-e.a * t.sin(), e.b * t.cos())).normalize_or_zero())
        }
        Line::Path(v) => { let (q, t) = nearest(v, p); let i = ((t * (v.len() - 1) as f32) as usize).min(v.len() - 2); (q.distance(p), (v[i + 1] - v[i]).normalize_or_zero()) }
    }
}
fn moved(l: &Line, s: &Sim) -> Line { match l { Line::Seg(a, b) => Line::Seg(s.on(*a), s.on(*b)), Line::Round(e, a, b) => Line::Round(e.moved(s), *a, *b), Line::Path(v) => Line::Path(v.iter().map(|p| s.on(*p)).collect()) } }
/// How badly a piece fits a line, in units of the page.
fn cost(l: &Line, p: &Piece, size: f32) -> f32 {
    let e = even(&p.p, 14);
    let mut c = 0.0;
    for i in 0..14 { let (d, t) = dist(l, e[i]); let v = (e[(i + 1).min(13)] - e[i.max(1) - 1]).normalize_or_zero(); c += d + size * 0.16 * v.perp_dot(t).abs(); }
    c / 14.0
}

/// Compares a free drawing with the right lines. `fixed`: it was drawn over them, so its place counts too.
pub fn figure(parts: &[Part], strokes: &[&Stroke], fixed: bool, band: f32) -> Verdict { compare(parts, strokes, fixed, false, band) }
/// A scene finished on the page itself: lines have their vanishing points, and helper lines are welcome.
pub fn scene(parts: &[Part], strokes: &[&Stroke], band: f32) -> Verdict { compare(parts, strokes, true, true, band) }
fn compare(parts: &[Part], strokes: &[&Stroke], fixed: bool, place: bool, band: f32) -> Verdict {
    let mut pieces: Vec<Piece> = strokes.iter().flat_map(|s| corners(&s.way())).map(|p| Piece { long: long(&p), p }).collect();
    let want: Vec<Vec2> = parts.iter().filter(|p| p.need == Need::Must).flat_map(|p| even(&p.line.points(), 24)).collect();
    let (lo, hi) = bounds(want.iter().copied());
    let size = (hi - lo).max_element().max(1.0);
    let none = |f: Fault, m: f32, right: Vec<Line>| Verdict { level: Level::Off, good: 0, all: 1, fault: Some(f), right, wrong: vec![], again: vec![], miss: m };
    let must: Vec<usize> = (0..parts.len()).filter(|i| parts[*i].need == Need::Must).collect();
    let drawn: Vec<Vec2> = pieces.iter().flat_map(|p| p.p.iter().copied()).collect();
    if drawn.len() < 4 { return none(Fault::Missing(must.len() as u32), 3.0, vec![]); }
    let (a, b) = bounds(drawn.iter().copied());
    let ink = (b - a).max_element().max(1.0);
    pieces.retain(|p| p.long > ink * 0.035);
    // Where the drawing lies and how large it is: from a few guesses, made better step by step.
    let all_lines: Vec<&Line> = parts.iter().filter(|p| p.need != Need::Extra).map(|p| &p.line).collect();
    let mut best = (Sim::default(), f32::MAX);
    if !fixed {
        let k = ((b - a).x.max(1.0) / (hi - lo).x.max(1.0) * (b - a).y.max(1.0) / (hi - lo).y.max(1.0)).sqrt();
        for z in [1.0, 0.86, 1.16, 0.74] {
            let mut s = Sim { s: k * z, r: 0.0, t: (a + b) * 0.5 - (lo + hi) * 0.5 * k * z };
            for step in 0..14 {
                let now: Vec<Line> = all_lines.iter().map(|l| moved(l, &s)).collect();
                let mut pairs = vec![];
                for p in &pieces {
                    let Some((i, _)) = now.iter().map(|l| cost(l, p, ink)).enumerate().min_by(|a, b| a.1.total_cmp(&b.1)) else { continue };
                    for q in even(&p.p, 12) { let t = match &now[i] { Line::Seg(a, b) => nearest(&[*a, *b], q).0, Line::Round(e, ..) => e.at(e.when(q)), Line::Path(v) => nearest(v, q).0 }; pairs.push((s.back(t), q, p.long.min(ink * 0.5))); }
                }
                // Lines nobody drew keep the drawing from shrinking onto one corner.
                for q in &want { let at = s.on(*q); let Some(n) = drawn.iter().min_by(|x, y| x.distance_squared(at).total_cmp(&y.distance_squared(at))) else { continue }; if n.distance(at) < ink * 0.22 { pairs.push((*q, *n, ink * 0.12)); } }
                let Some(n) = Sim::fit(&pairs, step > 5) else { break };
                let done = (n.s / s.s - 1.0).abs() < 1e-4 && n.t.distance(s.t) < 0.05;
                s = Sim { r: n.r.clamp(-0.3, 0.3), ..n };
                if done && step > 6 { break; }
            }
            let now: Vec<Line> = all_lines.iter().map(|l| moved(l, &s)).collect();
            let c = pieces.iter().map(|p| now.iter().map(|l| cost(l, p, ink)).fold(f32::MAX, f32::min) * p.long).sum::<f32>() / pieces.iter().map(|p| p.long).sum::<f32>()
                + want.iter().map(|q| { let q = s.on(*q); drawn.iter().map(|d| d.distance(q)).fold(f32::MAX, f32::min) }).sum::<f32>() / want.len() as f32;
            if c < best.1 { best = (s, c); }
        }
    }
    let s = best.0;
    let level_sim = Sim { r: 0.0, t: s.on((lo + hi) * 0.5) - (lo + hi) * 0.5 * s.s, ..s };
    let now: Vec<Line> = parts.iter().map(|p| moved(&p.line, &s)).collect();
    let right: Vec<Line> = parts.iter().filter(|p| p.need == Need::Must || !place && p.need != Need::Extra).map(|p| moved(&p.line, &level_sim)).collect();
    let unit = size * s.s;
    if !fixed && best.1 > unit * 0.13 { return none(Fault::Unread, 2.5, right); }
    // Which pieces belong to which line.
    let mut mine: Vec<Vec<&Piece>> = vec![vec![]; parts.len()];
    // Helper lines often lie along a line that counts; the length tells which of the two was meant.
    let far = if place { unit.min(500.0) * 0.12 } else { unit * 0.16 };
    for p in &pieces { if let Some((i, c)) = now.iter().enumerate().map(|(i, l)| cost(l, p, if place { unit.min(500.0) } else { unit }) + if place && parts[i].need == Need::Behind { 3.0 + (long(&l.points()) - p.long).abs() * 0.06 } else { 0.0 }).enumerate().min_by(|a, b| a.1.total_cmp(&b.1)) && c < far { mine[i].push(p); } }
    let mut found: Vec<(f32, Fault, Option<usize>)> = vec![];
    let cover = |i: usize| -> f32 { let e = even(&now[i].points(), 24); (0..24).filter(|j| { let (q, d) = (e[*j], (e[(j + 1).min(23)] - e[(*j).max(1) - 1]).normalize_or_zero()); mine[i].iter().any(|p| nearest(&p.p, q).0.distance(q) < unit * 0.1) || pieces.iter().any(|p| { let (n, u) = nearest(&p.p, q); if n.distance(q) > unit * 0.06 { return false; } let k = ((u * (p.p.len() - 1) as f32) as usize).min(p.p.len().max(2) - 2); (p.p[(k + 1).min(p.p.len() - 1)] - p.p[k]).normalize_or_zero().perp_dot(d).abs() < 0.42 }) }).count() as f32 / 24.0 };
    let missing: Vec<usize> = must.iter().copied().filter(|i| long(&now[*i].points()) > unit * 0.09 && cover(*i) < 0.38).collect();
    if missing.len() * 5 > must.len() * 2 { let mut v = none(if !place && missing.len() * 10 > must.len() * 7 { Fault::Unread } else { Fault::Missing(missing.len() as u32) }, 2.5, right); if let Some(Fault::Missing(_)) = v.fault { v.wrong = missing.iter().map(|i| moved(&parts[*i].line, &level_sim)).collect(); } return v; }
    if !missing.is_empty() { found.push((1.3 + 0.35 * missing.len() as f32, Fault::Missing(missing.len() as u32), None)); }
    // Straight lines as they were drawn: from end to end.
    let segs: Vec<Option<(Vec2, Vec2)>> = (0..parts.len()).map(|i| {
        let Line::Seg(a, b) = now[i] else { return None };
        let v: Vec<Vec2> = mine[i].iter().flat_map(|p| even(&p.p, ((p.long / 4.0) as usize).clamp(6, 80))).collect();
        if v.len() < 6 { return None; }
        let (c, mut d, _) = straight(&v); if d.dot(b - a) < 0.0 { d = -d; }
        let (x, y) = v.iter().map(|p| (*p - c).dot(d)).fold((f32::MAX, f32::MIN), |m, t| (m.0.min(t), m.1.max(t)));
        Some((c + d * x, c + d * y))
    }).collect();
    for (i, m) in mine.iter().enumerate() { if segs[i].is_some() { for p in m { let (_, _, r) = straight(&even(&p.p, 40)); if p.long > 60.0 { found.push((r / (2.6 + p.long * 0.013) / band, Fault::Bow(1.0), Some(i))); } } } }
    let mut lean = vec![];
    let mut off = vec![];
    for i in 0..parts.len() { if let (Some((a, b)), Line::Seg(p, q)) = (segs[i], &parts[i].line) { let l = p.distance(*q) * s.s; if l > unit * 0.09 { off.push((i, turn(*q - *p, b - a), l, a.distance(b) / l)); lean.push((turn(*q - *p, b - a), l)); } } }
    for i in 0..parts.len() { if let Line::Round(e, a, b) = &parts[i].line && (b - a).abs() > 2.4 && !mine[i].is_empty() {
        let v: Vec<Vec2> = mine[i].iter().flat_map(|p| even(&p.p, 60)).collect();
        // A half rim says too little about its whole ellipse: only the full ones are measured that way.
        let t = e.moved(&s);
        let whole = { let (mut seen, n) = ([false; 24], 24.0); for q in &v { seen[((t.when(*q).rem_euclid(TAU)) / TAU * n) as usize % 24] = true; } seen.iter().filter(|s| **s).count() } >= 19;
        if whole && let Some(f) = Ell::fit(&v) {
            if e.ratio() < 0.86 && f.ratio() < 0.93 { found.push((slant(t.long_way(), f.long_way()).abs() / ((5.0 + 6.0 * e.ratio()) * band), Fault::Rim(slant(t.long_way(), f.long_way())), Some(i))); }
            found.push(((f.ratio() - e.ratio()).abs() / (0.11 * band), Fault::Rounder, Some(i)));
            found.push(((f.a / t.a - 1.0).abs() / (0.15 * band), if f.a > t.a { Fault::Wide } else { Fault::Narrow }, Some(i)));
            let rough = (v.iter().map(|p| f.off(*p).powi(2)).sum::<f32>() / v.len() as f32).sqrt();
            found.push((rough / (2.0 + (f.a + f.b) * 0.015) / band, Fault::Point, Some(i)));
        } else { let d = v.iter().map(|p| dist(&now[i], *p).0).sum::<f32>() / v.len() as f32; found.push((d / (4.0 + unit * 0.026) / band, Fault::Shape, Some(i))); }
    } }
    for i in 0..parts.len() { if matches!(parts[i].line, Line::Path(_)) && !mine[i].is_empty() { let v: Vec<Vec2> = mine[i].iter().flat_map(|p| even(&p.p, 40)).collect(); let d = v.iter().map(|p| dist(&now[i], *p).0).sum::<f32>() / v.len() as f32; let want = even(&now[i].points(), 40); let miss = want.iter().map(|p| v.iter().map(|q| q.distance(*p)).fold(f32::MAX, f32::min)).sum::<f32>() / 40.0; let room = (4.0 + unit * 0.028).min(6.0 + long(&want) * 0.05); found.push((d.max(miss - 2.0) / room / band, Fault::Shape, Some(i))); } }
    // The whole drawing may lean; single lines are judged after taking that away.
    let mut tilt = 0.0;
    if off.len() > 3 && !fixed { lean.sort_by(|a, b| a.0.total_cmp(&b.0)); let half = lean.iter().map(|l| l.1).sum::<f32>() * 0.5; let mut run = 0.0; for (t, l) in &lean { run += l; if run >= half { tilt = *t; break; } } if tilt.abs() > 3.0 { found.push((tilt.abs() / (5.0 * band), Fault::Lean(tilt), None)); } }
    for (i, t, l, k) in &off {
        // Short lines can't be judged as finely.
        let room = (5.0 + 200.0 / l.max(20.0)) * band;
        if parts[*i].need == Need::Behind && place { continue; }
        found.push(((t - tilt).abs() / if place && matches!(parts[*i].family, 1 | 2) { (2.2 + 270.0 / l.max(20.0)) * band } else { room }, if place && matches!(parts[*i].family, 1 | 2) { Fault::Vanish(*t) } else { Fault::Edge(t - tilt) }, Some(*i)));
        // On its own place a line can also be right and yet lie next to where it belongs.
        if fixed && let (Some((a, b)), Line::Seg(p, q)) = (segs[*i], &now[*i]) { let d = (*q - *p).normalize_or_zero(); let m = (d.perp_dot((a + b) * 0.5 - *p)).abs(); found.push((m / ((6.5 + l.min(180.0) * 0.03) * band), Fault::Beside, Some(*i))); }
        // Running on towards the vanishing point is what a helper line does.
        if fixed && *k > 1.0 && matches!(parts[*i].family, 1 | 2) { continue; }
        if parts[*i].need == Need::Must { found.push(((k.ln()).abs() / (0.17 + 6.0 / l) / band, if *k > 1.0 { Fault::Long } else { Fault::Brief }, Some(*i))); }
    }
    // Edges that run the same way in space have to come together, never apart.
    if !place { for f in 1..=3u8 {
        let e: Vec<usize> = (0..parts.len()).filter(|i| parts[*i].family == f && parts[*i].need == Need::Must && segs[*i].is_some()).collect();
        for (n, &i) in e.iter().enumerate() { for &j in &e[n + 1..] {
            if parts[i].of != parts[j].of || off.iter().any(|o| (o.0 == i || o.0 == j) && o.2 < if fixed { 110.0 } else { unit * 0.2 }) { continue; }
            let (Line::Seg(a, b), Line::Seg(c, d)) = (&parts[i].line, &parts[j].line) else { continue };
            let (t, m) = (turn(*b - *a, *d - *c), { let (p, q) = (segs[i].unwrap(), segs[j].unwrap()); turn(p.1 - p.0, q.1 - q.0) });
            let short = off.iter().filter(|o| o.0 == i || o.0 == j).map(|o| o.2).fold(f32::MAX, f32::min);
            // Said only when the lines go clearly the other way.
            if t.abs() > 1.2 && t.abs() < 60.0 && m * t < 0.0 && m.abs() > (1.9 + 300.0 / short) * band { found.push((0.75 + m.abs() / (5.0 * band), Fault::Fan, Some(i))); }
        } }
    } }
    // Corners: where lines meet in the model, their ends have to meet in the drawing.
    let ends: Vec<(usize, Vec2, Vec2)> = (0..parts.len()).filter_map(|i| if let (Some((a, b)), Line::Seg(p, q)) = (segs[i], &parts[i].line) && parts[i].need == Need::Must { Some([(i, *p, a), (i, *q, b)]) } else { None }).flatten().collect();
    let mut gaps = 0;
    for (n, x) in ends.iter().enumerate() { for y in &ends[n + 1..] { if x.0 != y.0 && x.1.distance(y.1) < 0.5 {
        // Crossing a little is fine: only a real hole counts.
        let hole = nearest_line(segs[x.0].unwrap(), segs[y.0].unwrap());
        if hole > 9.0 * band + unit * 0.012 { gaps += 1; }
    } } }
    // The same where a side runs into a rim.
    for x in &ends { for i in 0..parts.len() { if let Line::Round(..) = &parts[i].line && parts[i].need == Need::Must && parts[i].of == parts[x.0].of && !mine[i].is_empty() && nearest(&parts[i].line.points(), x.1).0.distance(x.1) < 1.0 {
        let (p, q) = segs[x.0].unwrap(); let near = if x.2 == p { p } else { q }; let far = if x.2 == p { q } else { p };
        let hole = mine[i].iter().flat_map(|m| m.p.iter()).map(|m| nearest(&[near.lerp(far, 0.25), near], *m).0.distance(*m)).fold(f32::MAX, f32::min);
        if hole > 10.0 * band + unit * 0.015 { gaps += 1; }
    } } }
    if gaps > 0 { found.push((0.9 + 0.25 * gaps as f32, Fault::Gap, None)); }
    // A hand that trembles: how far the lines lie from their own smoothed way.
    let mut shake: Vec<f32> = strokes.iter().filter(|s| s.long() > 90.0).map(|s| { let w = s.way(); let e = even(&w, ((s.long() / 3.0) as usize).clamp(24, 900)); let k = 5; let n = e.len(); let r = (k..n - k).map(|i| (e[i] - e[i - k..=i + k].iter().copied().sum::<Vec2>() / (2 * k + 1) as f32).length_squared()).sum::<f32>() / (n - 2 * k) as f32; r.sqrt() }).collect();
    if !shake.is_empty() { shake.sort_by(f32::total_cmp); let pace = strokes.iter().map(|s| s.long()).sum::<f32>() / strokes.iter().map(|s| s.secs()).sum::<f32>().max(0.05); found.push((shake[shake.len() / 2] / (1.15 * band), if pace < SLOW { Fault::Slow } else { Fault::Shaky }, None)); }
    let bad: Vec<_> = found.iter().filter(|f| f.0 > 1.0).collect();
    let top = found.iter().map(|f| f.0).fold(0.0, f32::max);
    // The mean of the three worst says more about a drawing than one slip.
    let mut m: Vec<f32> = found.iter().map(|f| f.0).collect(); m.sort_by(|a, b| b.total_cmp(a));
    let miss = m.iter().take(3).sum::<f32>() / m.len().clamp(1, 3) as f32;
    let few = { let mut v: Vec<usize> = bad.iter().filter_map(|b| b.2).collect(); v.sort(); v.dedup(); v.len() * 4 <= parts.iter().filter(|p| p.need == Need::Must).count() };
    let level = if top <= 1.35 && miss <= 1.1 && few { Level::Good } else if miss <= 2.0 { Level::Near } else { Level::Off };
    let first = bad.iter().max_by(|a, b| { let w = |f: &(f32, Fault, Option<usize>)| f.0 * match f.1 { Fault::Fan => 1.35, Fault::Missing(_) => 1.5, Fault::Lean(_) | Fault::Rim(_) => 1.2, _ => 1.0 }; w(a).total_cmp(&w(b)) });
    let wrong = match first { Some((_, Fault::Missing(_), _)) => missing.iter().map(|i| moved(&parts[*i].line, &level_sim)).collect(), Some((_, _, Some(i))) => segs[*i].map(|(a, b)| vec![Line::Seg(a, b)]).unwrap_or_else(|| mine[*i].iter().map(|p| Line::Path(p.p.clone())).collect()), _ => vec![] };
    let lines = parts.iter().filter(|p| p.need == Need::Must).count();
    let mut off_lines: Vec<usize> = bad.iter().filter_map(|b| b.2).chain(missing.iter().copied()).collect(); off_lines.sort(); off_lines.dedup();
    Verdict { level, good: lines.saturating_sub(off_lines.len()), all: lines, fault: first.map(|f| f.1), right, wrong, again: vec![], miss }
}
/// The smallest way between two straight lines that should touch.
fn nearest_line(a: (Vec2, Vec2), b: (Vec2, Vec2)) -> f32 {
    let (d, e) = (a.1 - a.0, b.1 - b.0); let k = d.perp_dot(e);
    if k.abs() > 1e-3 { let (t, u) = ((b.0 - a.0).perp_dot(e) / k, (b.0 - a.0).perp_dot(d) / k); if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) { return 0.0; } }
    let n = |p: Vec2, l: (Vec2, Vec2)| nearest(&[l.0, l.1], p).0.distance(p);
    n(a.0, b).min(n(a.1, b)).min(n(b.0, a)).min(n(b.1, a))
}
/// Whether colour poured in at a point stays inside, or where it runs out. A coarse picture is enough.
pub fn pour(strokes: &[&Stroke], at: Vec2, page: Vec2) -> (Vec<[f32; 3]>, bool) {
    const S: f32 = 5.0;
    let (w, h) = ((page.x / S) as usize, (page.y / S) as usize);
    let mut wall = vec![false; w * h];
    for s in strokes { for d in s.dots.windows(2) { let n = (d[0].p.distance(d[1].p) / 2.0).ceil().max(1.0) as usize; for i in 0..=n { let p = d[0].p.lerp(d[1].p, i as f32 / n as f32) / S; let (x, y) = (p.x as usize, p.y as usize); if x < w && y < h { wall[y * w + x] = true; } } } }
    let (x, y) = ((at.x / S) as usize, (at.y / S) as usize);
    let mut out = vec![]; let mut leak = false;
    if x >= w || y >= h || wall[y * w + x] { return (out, false); }
    let mut q = std::collections::VecDeque::from([(x, y, 0f32)]); wall[y * w + x] = true;
    while let Some((x, y, d)) = q.pop_front() {
        out.push([x as f32 * S, y as f32 * S, d]);
        if x == 0 || y == 0 || x + 1 == w || y + 1 == h { leak = true; continue; }
        for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] { if !wall[ny * w + nx] { wall[ny * w + nx] = true; q.push_back((nx, ny, d + 1.0)); } }
    }
    (out, leak)
}
