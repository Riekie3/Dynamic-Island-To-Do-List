//! What the mouse and the timers do to the resting island (`IslandWindow.xaml.cs`: hover, click, tuck), as plain
//! decisions about a few facts, so that every case can be tested without a window.

use crate::island::host::IslandState;

/// The facts the decisions are made from.
#[derive(Clone, Copy, Debug)]
pub struct Facts {
    pub expanded: bool,
    pub hovering: bool,
    /// A reminder pill is on the island.
    pub alert: bool,
    /// Its seconds are over, but the mouse is on it.
    pub alert_held: bool,
    /// A focus session runs: the resting island is its pill.
    pub focus: bool,
    pub mascot: bool,
    pub state: IslandState,
    pub animating: bool,
    /// The face on the island, and whether it is only there for the mouse.
    pub face: Option<Face>,
    pub always_show: bool,
    pub peek_on_hover: bool,
    pub peeking: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Face {
    pub hover: bool,
    pub laughing: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    /// The notch was slid away: bring it back.
    Reveal,
    StopTuckTimer,
    StartTuckTimer,
    StopPeekTimer,
    /// Show the top task after this many milliseconds.
    PeekAfter(u32),
    /// The focus pill grows and shows its buttons.
    FocusHover,
    /// The curious face for the mouse.
    HoverFace,
    /// The classic pill lights up and its chevron moves down.
    Lift(bool),
    Rest,
    /// What follows a move to rest, without the move.
    Rested,
    EndAlert,
    /// Click: the panel, on the list of the reminder.
    OpenOnAlertList,
    Laugh,
    Open,
}

pub const INFO_PEEK_MS: u32 = 600;
pub const LEGACY_PEEK_MS: u32 = 400;

/// `OnHostMouseEnter`.
pub fn enter(f: Facts) -> Vec<Do> {
    if f.expanded {
        return Vec::new();
    }
    let mut out = vec![Do::StopTuckTimer, Do::Reveal];
    if f.alert {
        return out; // the mouse keeps the reminder pill open
    }
    if f.focus {
        // A face on the screen finishes first.
        if f.state != IslandState::Reaction {
            out.push(Do::FocusHover);
        }
    } else if !f.mascot {
        out.push(Do::Lift(true));
        if f.peek_on_hover {
            out.push(Do::PeekAfter(LEGACY_PEEK_MS));
        }
    } else if f.state == IslandState::Mini && f.face.is_none() {
        out.push(Do::HoverFace);
    }
    out
}

/// `OnHostMouseLeave`.
pub fn leave(f: Facts) -> Vec<Do> {
    if f.expanded {
        return Vec::new();
    }
    let mut out = vec![Do::StopPeekTimer];
    if !f.always_show && !f.alert {
        out.push(Do::StartTuckTimer);
    }
    if f.alert {
        if f.alert_held {
            out.push(Do::EndAlert);
        }
        return out;
    }
    if f.focus {
        if f.state != IslandState::Reaction {
            out.push(Do::Rest);
        }
    } else if !f.mascot {
        out.push(Do::Lift(false));
        out.push(if f.peeking { Do::Rest } else { Do::Rested });
    } else if f.state == IslandState::Info {
        out.push(Do::Rest);
    }
    out
}

/// `OnHostClick`.
pub fn click(f: Facts) -> Do {
    if f.alert {
        return Do::OpenOnAlertList;
    }
    // A face that popped up by itself laughs first; a second click opens.
    match f.face {
        Some(face)
            if f.mascot && f.state == IslandState::Reaction && !face.hover && !face.laughing =>
        {
            Do::Laugh
        }
        _ => Do::Open,
    }
}

/// `WantsTuck`: the notch may slide away.
pub fn wants_tuck(f: Facts) -> bool {
    !f.always_show
        && !f.expanded
        && !f.hovering
        && !f.alert
        && !f.focus
        && f.face.is_none()
        && matches!(f.state, IslandState::Mini | IslandState::Info)
        && !f.animating
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resting() -> Facts {
        Facts {
            expanded: false,
            hovering: false,
            alert: false,
            alert_held: false,
            focus: false,
            mascot: true,
            state: IslandState::Mini,
            animating: false,
            face: None,
            always_show: true,
            peek_on_hover: true,
            peeking: false,
        }
    }

    const POPPED: Face = Face {
        hover: false,
        laughing: false,
    };

    #[test]
    fn the_mouse_on_the_small_face_makes_it_curious() {
        assert_eq!(
            enter(resting()),
            [Do::StopTuckTimer, Do::Reveal, Do::HoverFace]
        );
        // A face already there stays; an open panel takes no notice.
        let busy = Facts {
            face: Some(POPPED),
            ..resting()
        };
        assert!(!enter(busy).contains(&Do::HoverFace));
        let open = Facts {
            expanded: true,
            ..resting()
        };
        assert!(enter(open).is_empty());
        assert!(leave(open).is_empty());
    }

    #[test]
    fn the_classic_pill_lifts_and_peeks() {
        let classic = Facts {
            mascot: false,
            state: IslandState::Info,
            ..resting()
        };
        assert_eq!(
            enter(classic)[2..],
            [Do::Lift(true), Do::PeekAfter(LEGACY_PEEK_MS)]
        );
        assert_eq!(
            leave(classic),
            [Do::StopPeekTimer, Do::Lift(false), Do::Rested]
        );
        let peeking = Facts {
            peeking: true,
            ..classic
        };
        assert!(leave(peeking).contains(&Do::Rest));
    }

    #[test]
    fn a_reminder_pill_stays_under_the_mouse() {
        let alert = Facts {
            alert: true,
            state: IslandState::Info,
            always_show: false,
            ..resting()
        };
        assert_eq!(enter(alert), [Do::StopTuckTimer, Do::Reveal]);
        assert_eq!(leave(alert), [Do::StopPeekTimer]);
        let held = Facts {
            alert_held: true,
            ..alert
        };
        assert_eq!(leave(held), [Do::StopPeekTimer, Do::EndAlert]);
        assert_eq!(click(alert), Do::OpenOnAlertList);
    }

    #[test]
    fn a_click_laughs_first_only_on_a_face_that_popped_up() {
        assert_eq!(click(resting()), Do::Open);
        let popped = Facts {
            state: IslandState::Reaction,
            face: Some(POPPED),
            ..resting()
        };
        assert_eq!(click(popped), Do::Laugh);
        for face in [
            Face {
                hover: true,
                laughing: false,
            },
            Face {
                hover: false,
                laughing: true,
            },
        ] {
            let f = Facts {
                face: Some(face),
                ..popped
            };
            assert_eq!(click(f), Do::Open);
        }
    }

    #[test]
    fn the_notch_slides_away_only_when_nothing_holds_it() {
        let hide = Facts {
            always_show: false,
            ..resting()
        };
        assert!(wants_tuck(hide));
        assert!(!wants_tuck(resting()));
        for held in [
            Facts {
                hovering: true,
                ..hide
            },
            Facts {
                alert: true,
                ..hide
            },
            Facts {
                face: Some(POPPED),
                ..hide
            },
            Facts {
                expanded: true,
                ..hide
            },
            Facts {
                animating: true,
                ..hide
            },
            Facts {
                state: IslandState::Reaction,
                ..hide
            },
        ] {
            assert!(!wants_tuck(held), "{held:?}");
        }
    }

    #[test]
    fn the_focus_pill_grows_under_the_mouse_and_never_tucks() {
        let f = Facts {
            focus: true,
            state: IslandState::Info,
            always_show: false,
            ..resting()
        };
        assert!(enter(f).contains(&Do::FocusHover));
        assert!(leave(f).contains(&Do::Rest));
        assert!(!wants_tuck(f));
        assert_eq!(click(f), Do::Open);
    }
}
