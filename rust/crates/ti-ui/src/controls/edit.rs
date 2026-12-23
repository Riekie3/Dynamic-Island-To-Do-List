//! The text of an edit box: caret, selection, undo and the length limit. No drawing and no keys here.

use crate::text::cluster_boundaries;

/// Where a change came from: typed letters gather into one undo step, everything else is a step of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Typing,
    Other,
}

#[derive(Clone, Debug)]
struct Step {
    text: String,
    caret: usize,
    anchor: usize,
}

/// More than WPF keeps would only be memory.
const UNDO_STEPS: usize = 100;

#[derive(Debug, Default)]
pub struct Editor {
    text: String,
    caret: usize,
    anchor: usize,
    /// The most UTF-16 units (`MaxLength`).
    max_units: Option<usize>,
    /// Line breaks stay (as `\r\n`) instead of becoming spaces.
    multiline: bool,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// The caret where the running typing step ends.
    typing_at: Option<usize>,
}

impl Editor {
    pub fn new(text: impl Into<String>) -> Self {
        let mut editor = Self::default();
        editor.set_text(text);
        editor
    }

    pub fn set_limit(&mut self, max_units: usize) {
        self.max_units = Some(max_units);
    }

    pub fn set_multiline(&mut self) {
        self.multiline = true;
    }

    pub fn multiline(&self) -> bool {
        self.multiline
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// From outside: the history starts again. The text is kept as it is.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.caret = self.text.len();
        self.anchor = self.caret;
        self.undo.clear();
        self.redo.clear();
        self.typing_at = None;
    }

    pub fn caret(&self) -> usize {
        self.caret
    }

    /// Low and high end of the selection.
    pub fn selection(&self) -> (usize, usize) {
        (self.anchor.min(self.caret), self.anchor.max(self.caret))
    }

    pub fn selected(&self) -> &str {
        let (lo, hi) = self.selection();
        &self.text[lo..hi]
    }

    /// Moves the caret to a byte position, which is snapped to a cluster edge; `extend` keeps the other end.
    pub fn move_to(&mut self, at: usize, extend: bool) {
        let edges = cluster_boundaries(&self.text);
        self.caret = edges
            .iter()
            .copied()
            .take_while(|&e| e <= at)
            .last()
            .unwrap_or(0);
        if !extend {
            self.anchor = self.caret;
        }
        self.typing_at = None;
    }

    pub fn select_all(&mut self) {
        self.anchor = 0;
        self.caret = self.text.len();
        self.typing_at = None;
    }

    fn previous(&self, at: usize) -> usize {
        cluster_boundaries(&self.text)
            .into_iter()
            .take_while(|&e| e < at)
            .last()
            .unwrap_or(0)
    }

    fn next(&self, at: usize) -> usize {
        cluster_boundaries(&self.text)
            .into_iter()
            .find(|&e| e > at)
            .unwrap_or(self.text.len())
    }

    /// Start of the word left of `at`: spaces first, then the word.
    fn word_left(&self, at: usize) -> usize {
        let head = self.text[..at].trim_end_matches(char::is_whitespace);
        head.char_indices()
            .rev()
            .find(|(_, c)| c.is_whitespace())
            .map_or(0, |(i, c)| i + c.len_utf8())
    }

    /// Start of the next word: the rest of this one, then the spaces.
    fn word_right(&self, at: usize) -> usize {
        let rest = &self.text[at..];
        let after = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let tail = &rest[after..];
        let spaces = tail.len() - tail.trim_start_matches(char::is_whitespace).len();
        at + after + spaces
    }

    /// The word (or the run of spaces) around `at`.
    pub fn select_word(&mut self, at: usize) {
        let Some(c) = self.text[at..]
            .chars()
            .next()
            .or_else(|| self.text.chars().last())
        else {
            return;
        };
        let space = c.is_whitespace();
        let same = |c: char| c.is_whitespace() == space;
        let start = self.text[..at]
            .char_indices()
            .rev()
            .take_while(|&(_, c)| same(c))
            .last()
            .map_or(at, |(i, _)| i);
        let end = self.text[at..]
            .find(|c| !same(c))
            .map_or(self.text.len(), |i| at + i);
        (self.anchor, self.caret) = (start, end);
        self.typing_at = None;
    }

    pub fn left(&mut self, word: bool, extend: bool) {
        let (lo, hi) = self.selection();
        let at = if !extend && lo != hi {
            lo
        } else if word {
            self.word_left(self.caret)
        } else {
            self.previous(self.caret)
        };
        self.move_to(at, extend);
    }

    pub fn right(&mut self, word: bool, extend: bool) {
        let (lo, hi) = self.selection();
        let at = if !extend && lo != hi {
            hi
        } else if word {
            self.word_right(self.caret)
        } else {
            self.next(self.caret)
        };
        self.move_to(at, extend);
    }

    fn snapshot(&self) -> Step {
        Step {
            text: self.text.clone(),
            caret: self.caret,
            anchor: self.anchor,
        }
    }

    fn remember(&mut self, step: Step) {
        self.undo.push(step);
        if self.undo.len() > UNDO_STEPS {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Control characters go; line breaks become `\r\n` or a space.
    fn clean(&self, incoming: &str) -> String {
        let unified = incoming.replace("\r\n", "\n").replace('\r', "\n");
        let line_break = if self.multiline { "\r\n" } else { " " };
        let mut out = String::new();
        for c in unified.chars() {
            match c {
                '\n' => out.push_str(line_break),
                '\t' => out.push(' '),
                c if c.is_control() => {}
                c => out.push(c),
            }
        }
        out
    }

    /// The front of `text` that fits in `room` UTF-16 units without cutting a cluster.
    fn fitting(text: &str, room: usize) -> &str {
        let end = cluster_boundaries(text)
            .into_iter()
            .take_while(|&e| text[..e].encode_utf16().count() <= room)
            .last()
            .unwrap_or(0);
        &text[..end]
    }

    /// Puts `incoming` in place of the selection. True when the text changed.
    pub fn insert(&mut self, incoming: &str, source: Source) -> bool {
        let cleaned = self.clean(incoming);
        if cleaned.is_empty() {
            return false;
        }
        let (lo, hi) = self.selection();
        let room = self.max_units.map_or(usize::MAX, |max| {
            let kept =
                self.text[..lo].encode_utf16().count() + self.text[hi..].encode_utf16().count();
            max.saturating_sub(kept)
        });
        let fits = if cleaned.encode_utf16().count() <= room {
            cleaned.as_str()
        } else {
            Self::fitting(&cleaned, room)
        };
        if fits.is_empty() {
            return false;
        }
        let joins = source == Source::Typing && lo == hi && self.typing_at == Some(self.caret);
        if !joins {
            let step = self.snapshot();
            self.remember(step);
        }
        self.text.replace_range(lo..hi, fits);
        self.caret = lo + fits.len();
        self.anchor = self.caret;
        self.typing_at = (source == Source::Typing).then_some(self.caret);
        true
    }

    fn remove(&mut self, from: usize, to: usize) -> bool {
        if from >= to {
            return false;
        }
        let step = self.snapshot();
        self.remember(step);
        self.text.replace_range(from..to, "");
        self.caret = from;
        self.anchor = from;
        self.typing_at = None;
        true
    }

    pub fn delete_selection(&mut self) -> bool {
        let (lo, hi) = self.selection();
        self.remove(lo, hi)
    }

    pub fn backspace(&mut self, word: bool) -> bool {
        if self.delete_selection() {
            return true;
        }
        let from = if word {
            self.word_left(self.caret)
        } else {
            self.previous(self.caret)
        };
        self.remove(from, self.caret)
    }

    pub fn delete(&mut self, word: bool) -> bool {
        if self.delete_selection() {
            return true;
        }
        let to = if word {
            self.word_right(self.caret)
        } else {
            self.next(self.caret)
        };
        self.remove(self.caret, to)
    }

    fn restore(&mut self, step: Step) {
        self.text = step.text;
        self.caret = step.caret;
        self.anchor = step.anchor;
        self.typing_at = None;
    }

    pub fn undo(&mut self) -> bool {
        let Some(step) = self.undo.pop() else {
            return false;
        };
        self.redo.push(self.snapshot());
        self.restore(step);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(step) = self.redo.pop() else {
            return false;
        };
        self.undo.push(self.snapshot());
        self.restore(step);
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
}
