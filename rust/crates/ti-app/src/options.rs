//! The command line, spelled as `LaunchOptions.Parse` has it. Everything but `--startup` exists only in Debug builds
//! and with the feature `dev-tools`.

use serde_json::{Value, json};

#[derive(Debug, Default, PartialEq)]
pub struct Options {
    pub startup: bool,
    pub demo: Option<String>,
    pub theme: Option<String>,
    pub no_mascot: bool,
    pub filter: Option<String>,
    pub companion: Option<String>,
    pub snap: Option<String>,
    /// Dev only, for pictures: words already typed in the add box of the panel.
    pub typed: Option<String>,
    pub snap_delay_ms: Option<u32>,
    pub settings: Option<String>,
    pub snap_settings: Option<String>,
    pub pop_seconds: Option<i32>,
    pub focus_seconds: Option<i32>,
    pub reduced_motion: bool,
    pub full_motion: bool,
}

pub const DEV: bool = cfg!(any(debug_assertions, feature = "dev-tools"));

impl Options {
    /// Unknown options are ignored, as in C#.
    pub fn parse(args: impl IntoIterator<Item = String>, dev: bool) -> Self {
        let mut o = Self::default();
        let mut args = args.into_iter().peekable();
        while let Some(a) = args.next() {
            if a.eq_ignore_ascii_case("--startup") {
                o.startup = true;
                continue;
            }
            if !dev {
                continue;
            }
            let number = |v: Option<String>| v.and_then(|s| s.parse::<i32>().ok());
            match a.as_str() {
                "--reduced-motion" => o.reduced_motion = true,
                "--full-motion" => o.full_motion = true,
                "--no-mascot" => o.no_mascot = true,
                "--demo" => o.demo = args.next(),
                "--theme" => o.theme = args.next(),
                "--filter" => o.filter = args.next(),
                "--snap" => o.snap = args.next(),
                "--type" => o.typed = args.next(),
                "--snap-delay" => {
                    o.snap_delay_ms = number(args.next()).and_then(|n| u32::try_from(n).ok());
                }
                "--companion" => o.companion = args.next(),
                "--settings" => o.settings = args.next(),
                "--snap-settings" => o.snap_settings = args.next(),
                "--pop-seconds" => o.pop_seconds = number(args.next()),
                "--focus-seconds" => o.focus_seconds = number(args.next()).filter(|n| *n > 0),
                _ => {}
            }
        }
        o
    }

    /// The `debug` part of the options of `ti_init`.
    pub fn debug(&self) -> Value {
        json!({
            "theme": self.theme, "no_mascot": self.no_mascot, "filter": self.filter, "companion": self.companion,
            "pop_seconds": self.pop_seconds, "focus_seconds": self.focus_seconds,
            "reduced_motion": self.reduced_motion, "full_motion": self.full_motion,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str, dev: bool) -> Options {
        Options::parse(line.split_whitespace().map(String::from), dev)
    }

    #[test]
    fn the_test_options_are_read_only_in_dev_builds() {
        let line = "--startup --demo face:Wink --theme light --no-mascot --snap a.png --snap-delay 900 --wat";
        let o = parse(line, true);
        assert_eq!(o.demo.as_deref(), Some("face:Wink"));
        assert_eq!(
            (o.startup, o.no_mascot, o.snap_delay_ms),
            (true, true, Some(900))
        );
        assert_eq!(o.snap.as_deref(), Some("a.png"));
        let release = parse(line, false);
        assert_eq!(
            release,
            Options {
                startup: true,
                ..Options::default()
            }
        );
    }
}
