//! `Mascot/Expressions.cs`: every face as paths on a 240 x 64 grid. Path strings are copied word for word.

use std::rc::Rc;

use ti_ui::geometry::PathData;
use ti_ui::graphics::Color;
use ti_ui::theme::rgb;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reaction {
    Neutral,
    Happy,
    Laughing,
    Wink,
    Surprised,
    Curious,
    Sleepy,
    Thinking,
    Love,
    Excited,
    Focused,
    Sad,
}

impl Reaction {
    pub const ALL: [Self; 12] = [
        Self::Neutral,
        Self::Happy,
        Self::Laughing,
        Self::Wink,
        Self::Surprised,
        Self::Curious,
        Self::Sleepy,
        Self::Thinking,
        Self::Love,
        Self::Excited,
        Self::Focused,
        Self::Sad,
    ];

    /// `ReactionRules.Describe`: what a screen reader hears.
    pub fn describe(self) -> &'static str {
        match self {
            Self::Neutral => "TaskIsland",
            Self::Happy => "TaskIsland: task completed",
            Self::Laughing => "TaskIsland: laughing",
            Self::Wink => "TaskIsland: hello",
            Self::Surprised => "TaskIsland: important alert",
            Self::Curious => "TaskIsland: curious",
            Self::Sleepy => "TaskIsland: sleeping",
            Self::Thinking => "TaskIsland: working",
            Self::Love => "TaskIsland: well done",
            Self::Excited => "TaskIsland: all done",
            Self::Focused => "TaskIsland: focused",
            Self::Sad => "TaskIsland: something went wrong",
        }
    }

    /// The name the brain and the `--demo face:` option use; upper and lower case are the same.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|r| format!("{r:?}").eq_ignore_ascii_case(name))
    }
}

pub const LEFT_EYE: (f32, f32) = (86.0, 32.0);
pub const RIGHT_EYE: (f32, f32) = (154.0, 32.0);
pub const MOUTH: (f32, f32) = (120.0, 42.0);
pub const ACCESSORY: (f32, f32) = (220.0, 14.0);

pub const FEATURE: Color = rgb(0xEA, 0xF2, 0xFF);
pub const GLOW: Color = rgb(0x7F, 0xB6, 0xFF);
pub const HEART: Color = rgb(0x8F, 0xD3, 0xFF);
pub const ACCESSORY_OUTLINE: Color = rgb(0x3D, 0x5A, 0xFE);
pub const NOTCH: Color = rgb(0x0B, 0x0C, 0x16);

/// One part of a face: lines, a filled shape and dark notches on top.
#[derive(Debug, PartialEq)]
pub struct PartShape {
    pub stroke: Option<PathData>,
    pub fill: Option<PathData>,
    pub dark: Option<PathData>,
}

pub type Shape = Rc<PartShape>;

#[derive(Debug)]
pub struct Expression {
    pub left: Shape,
    pub right: Shape,
    pub mouth: Shape,
    pub accessory: Shape,
    /// Love has its own eye colour.
    pub eye_colour: Option<Color>,
}

/// All faces, parsed once.
pub struct Expressions {
    faces: Vec<Expression>,
    pub dot_left: Shape,
    pub dot_right: Shape,
    pub empty: Shape,
}

impl Expressions {
    pub fn get(&self, reaction: Reaction) -> &Expression {
        &self.faces[reaction as usize]
    }
}

fn path(data: &str) -> PathData {
    // The strings below are fixed; a test draws every one. The empty path always parses.
    PathData::parse(data).unwrap_or_else(|_| PathData::parse("").expect("the empty path"))
}

fn shape(stroke: Option<PathData>, fill: Option<PathData>, dark: Option<PathData>) -> Shape {
    Rc::new(PartShape { stroke, fill, dark })
}

fn line(data: &str) -> Shape {
    shape(Some(path(data)), None, None)
}

fn solid(data: &str) -> Shape {
    shape(None, Some(path(data)), None)
}

/// Several geometries in one, filled wherever any of them is (`GeometryGroup`, `Nonzero`).
fn group(parts: &[String]) -> String {
    format!("F1 {}", parts.join(" "))
}

fn capsule(x: f32, y: f32, w: f32, h: f32, r: f32) -> String {
    let (right, bottom) = (x + w, y + h);
    format!(
        "M{},{y} L{},{y} A{r},{r} 0 0 1 {right},{} L{right},{} A{r},{r} 0 0 1 {},{bottom} L{},{bottom} \
         A{r},{r} 0 0 1 {x},{} L{x},{} A{r},{r} 0 0 1 {},{y} Z",
        x + r,
        right - r,
        y + r,
        bottom - r,
        right - r,
        x + r,
        bottom - r,
        y + r,
        x + r,
    )
}

fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32, degrees: f32) -> String {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (ax, ay) = (rx * cos, rx * sin);
    format!(
        "M{},{} A{rx},{ry} {degrees} 1 1 {},{} A{rx},{ry} {degrees} 1 1 {},{} Z",
        cx - ax,
        cy - ay,
        cx + ax,
        cy + ay,
        cx - ax,
        cy - ay,
    )
}

fn circle(cx: f32, cy: f32, r: f32) -> String {
    ellipse(cx, cy, r, r, 0.0)
}

fn moved(data: &str, x: f32, y: f32, scale: f32) -> PathData {
    path(data).transformed(scale, x, y)
}

/// The parts of a group after each was parsed (and moved) by itself.
fn joined(parts: &[PathData]) -> PathData {
    PathData::joined(parts)
}

impl Default for Expressions {
    fn default() -> Self {
        Self::new()
    }
}

impl Expressions {
    pub fn new() -> Self {
        // Eyes
        let neutral_l = solid(&capsule(81.0, 21.0, 10.0, 22.0, 5.0));
        let neutral_r = solid(&capsule(149.0, 21.0, 10.0, 22.0, 5.0));
        let happy_l = line("M75,34 Q86,22 97,34");
        let happy_r = line("M143,34 Q154,22 165,34");
        let laugh_l = line("M79,23 L94,32 L79,41");
        let laugh_r = line("M161,23 L146,32 L161,41");
        let wink_r = line("M162,24 L148,32 L162,40");
        let surprised_l = solid(&circle(86.0, 30.0, 9.0));
        let surprised_r = solid(&circle(154.0, 30.0, 9.0));
        let curious_l = shape(
            None,
            Some(path(&ellipse(86.0, 33.0, 11.0, 7.5, -28.0))),
            Some(path(&circle(93.0, 29.0, 4.2))),
        );
        let curious_r = shape(
            None,
            Some(path(&ellipse(154.0, 33.0, 11.0, 7.5, -28.0))),
            Some(path(&circle(161.0, 29.0, 4.2))),
        );
        let sleepy_l = line("M75,30 Q86,41 97,30");
        let sleepy_r = line("M143,30 Q154,41 165,30");
        let think_l = solid(&capsule(95.0, 22.0, 9.0, 15.0, 4.5));
        let think_r = solid(&capsule(149.0, 17.0, 9.0, 15.0, 4.5));
        let heart = "M0,5 C-9,-2 -7,-10 0,-5.5 C7,-10 9,-2 0,5 z";
        let love_l = shape(None, Some(moved(heart, 86.0, 31.0, 1.45)), None);
        let love_r = shape(None, Some(moved(heart, 154.0, 31.0, 1.45)), None);
        let focus_l = shape(
            Some(path("M77,22 L94,28")),
            Some(path("M80,27 L93,31 v7 a6.5,6.5 0 0 1 -13,0 z")),
            None,
        );
        let focus_r = shape(
            Some(path("M163,22 L146,28")),
            Some(path("M160,27 L147,31 v7 a6.5,6.5 0 0 0 13,0 z")),
            None,
        );
        let sad_l = solid("M74,40 Q79,27 97,27 Q93,37 74,40 z");
        let sad_r = solid("M166,40 Q161,27 143,27 Q147,37 166,40 z");

        // Mouths
        let empty = shape(None, None, None);
        let open = solid("M111,38 h18 a9,9 0 0 1 -18,0 z");
        let smile = line("M113,40 Q120,46 127,40");
        let o = line(&circle(120.0, 44.0, 4.5));
        let think = line("M132,38 Q122,33 117,40 Q113,48 121,49 Q128,49 127,43");
        let frown = line("M112,46 Q120,38 128,46");

        // Accessories
        let lines = line(&group(&["M212,22 L221,7".into(), "M222,24 L233,11".into()]));
        let question = shape(
            Some(path("M216,9 q0,-6 7,-6 q7,0 7,6 q0,4 -6,7 v2.5")),
            Some(path(&circle(224.0, 23.5, 2.4))),
            None,
        );
        let zz = line(&group(&[
            "M205,14 h7 l-7,8 h7".into(),
            "M217,4 h12 l-12,13 h12".into(),
        ]));
        let bubbles = line(&group(&[
            circle(210.0, 21.0, 2.0),
            circle(218.0, 14.0, 3.5),
            circle(230.0, 7.0, 5.5),
        ]));
        let star10 = "M0,-10 Q1.6,-1.6 10,0 Q1.6,1.6 0,10 Q-1.6,1.6 -10,0 Q-1.6,-1.6 0,-10 z";
        let star5 = "M0,-5 Q0.8,-0.8 5,0 Q0.8,0.8 0,5 Q-0.8,0.8 -5,0 Q-0.8,-0.8 0,-5 z";
        let star9 = "M0,-9 Q1.4,-1.4 9,0 Q1.4,1.4 0,9 Q-1.4,1.4 -9,0 Q-1.4,-1.4 0,-9 z";
        let sparkles = shape(
            None,
            Some(joined(&[
                moved(star10, 219.0, 11.0, 1.0),
                moved(star5, 233.0, 24.0, 1.0),
            ])),
            None,
        );
        let sparkle = shape(None, Some(moved(star9, 224.0, 12.0, 1.0)), None);
        let drop = shape(
            None,
            Some(moved(
                "M0,-8 Q5.5,-1 5.5,2.5 a5.5,5.5 0 0 1 -11,0 Q-5.5,-1 0,-8 z",
                206.0,
                26.0,
                1.0,
            )),
            None,
        );

        let face = |left: &Shape, right: &Shape, mouth: &Shape, accessory: &Shape| Expression {
            left: left.clone(),
            right: right.clone(),
            mouth: mouth.clone(),
            accessory: accessory.clone(),
            eye_colour: None,
        };
        // In the order of `Reaction`.
        let faces = vec![
            face(&neutral_l, &neutral_r, &empty, &empty),
            face(&happy_l, &happy_r, &open, &empty),
            face(&laugh_l, &laugh_r, &open, &lines),
            face(&neutral_l, &wink_r, &smile, &empty),
            face(&surprised_l, &surprised_r, &o, &lines),
            face(&curious_l, &curious_r, &empty, &question),
            face(&sleepy_l, &sleepy_r, &empty, &zz),
            face(&think_l, &think_r, &think, &bubbles),
            Expression {
                eye_colour: Some(HEART),
                ..face(&love_l, &love_r, &smile, &empty)
            },
            face(&laugh_l, &laugh_r, &open, &sparkles),
            face(&focus_l, &focus_r, &empty, &sparkle),
            face(&sad_l, &sad_r, &frown, &drop),
        ];
        Self {
            faces,
            dot_left: solid(&circle(86.0, 32.0, 3.2)),
            dot_right: solid(&circle(154.0, 32.0, 3.2)),
            empty,
        }
    }
}
