//! `guard` on a Quicksilver 1.20 server (C-068, docs/brain.md "Parties"): what one session
//! knows of its guarding, from the game's lines. The party coordinator reads it to decide when
//! a `guard <ward>` (or a plain `guard` to stop) goes; nothing is sent from here. Since 1.20.7
//! a guard lasts like a rank, through moves, rests and meditation, and ends only on a plain
//! `guard` or when either leaves the party or the game; the PARTY screen shows it (`Brannoc
//! Stone guards Mirelle`), and the session reads it from there, so it survives a reconnect
//! (1.20.0 ended it on a rest or a parting, with no state surviving).

use std::time::Duration;

use tokio::time::Instant;
use wayfarer_parse::typed::GameEvent;

/// Refusals in a row before the guard is held.
pub(crate) const REFUSALS: u32 = 3;
/// How long a guard refused that often is left alone.
pub(crate) const HOLD: Duration = Duration::from_secs(300);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Guard {
    /// The ward this character guards, as the game named it (`Mirelle`).
    pub guarding: Option<String>,
    /// Who guards this character, as the game named them.
    pub guarded_by: Option<String>,
    /// Refusals in a row since the last start.
    pub refusals: u32,
    /// The last refusal (`not_here`, `not_party`, `self`, `not_guarding`; 1.20.0 also
    /// `resting`).
    pub refused: Option<&'static str>,
    /// No `guard` before this: refused too often.
    pub held_until: Option<Instant>,
    /// A PARTY screen since the login has named a ward: the server writes guards there
    /// (1.20.7), so a row without one is a member guarding no one (C-147).
    pub screen_shows: bool,
}

impl Guard {
    /// One of the game's lines.
    pub fn event(&mut self, ev: &GameEvent, now: Instant) {
        match ev {
            GameEvent::Guarding {
                guard: None,
                ward: Some(ward),
                on,
            } => {
                if *on {
                    self.guarding = Some(ward.clone());
                    self.refusals = 0;
                    self.refused = None;
                    self.held_until = None;
                } else if self
                    .guarding
                    .as_deref()
                    .is_some_and(|w| w.eq_ignore_ascii_case(ward))
                {
                    self.guarding = None;
                }
            }
            GameEvent::Guarding {
                guard: Some(guard),
                ward: None,
                on,
            } => {
                if *on {
                    self.guarded_by = Some(guard.clone());
                } else if self
                    .guarded_by
                    .as_deref()
                    .is_some_and(|g| g.eq_ignore_ascii_case(guard))
                {
                    self.guarded_by = None;
                }
            }
            GameEvent::GuardRefused { why } => {
                self.refused = Some(why);
                // Not guarding anyone is the answer to a `guard` that stops: no refusal.
                if *why == "not_guarding" {
                    self.guarding = None;
                    return;
                }
                self.refusals += 1;
                if self.refusals >= REFUSALS {
                    self.refusals = 0;
                    self.held_until = Some(now + HOLD);
                }
            }
            // Dead: the game ends it (its stop lines may not come before the death's).
            GameEvent::YouKilled => {
                self.guarding = None;
                self.guarded_by = None;
            }
            _ => {}
        }
    }

    /// A new connection, or out of the realm: nothing survives.
    pub fn reset(&mut self) {
        *self = Guard::default();
    }

    /// Whether a `guard` may go now (not held).
    /// A row of a PARTY screen, `me` the character's own name (C-068, C-147): the character's
    /// own row names its ward, and another's row naming this character makes that one its
    /// guard. A row with no ward ends a guard once a screen has shown one; before that it says
    /// nothing (a 1.20.0 screen shows none). The game ends a guard without a word to the guard
    /// when it trains stats: Rocco's `train stats` dropped his guard of Sasha, and only her
    /// screen said so.
    pub fn row(&mut self, me: &str, name: &str, ward: Option<&str>) {
        let first = |n: &str| n.split_whitespace().next().unwrap_or(n).to_owned();
        let mine = first(name).eq_ignore_ascii_case(&first(me));
        match ward {
            Some(ward) => {
                self.screen_shows = true;
                if mine {
                    self.guarding = Some(ward.to_owned());
                } else if first(ward).eq_ignore_ascii_case(&first(me)) {
                    self.guarded_by = Some(first(name));
                }
            }
            None if self.screen_shows => {
                if mine {
                    self.guarding = None;
                } else if self
                    .guarded_by
                    .as_deref()
                    .is_some_and(|g| g.eq_ignore_ascii_case(&first(name)))
                {
                    self.guarded_by = None;
                }
            }
            None => {}
        }
    }

    pub fn may_ask(&self, now: Instant) -> bool {
        self.held_until.is_none_or(|t| now >= t)
    }

    /// Whether it guards the member named `first` (an in-game first name, any case).
    pub fn guards(&self, first: &str) -> bool {
        self.guarding
            .as_deref()
            .and_then(|w| w.split_whitespace().next())
            .is_some_and(|w| w.eq_ignore_ascii_case(first))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guarding(guard: Option<&str>, ward: Option<&str>, on: bool) -> GameEvent {
        GameEvent::Guarding {
            guard: guard.map(Into::into),
            ward: ward.map(Into::into),
            on,
        }
    }

    #[tokio::test(start_paused = true)]
    async fn start_stop_and_the_wards_side() {
        let now = Instant::now();
        let mut g = Guard::default();
        g.event(&guarding(None, Some("Mirelle"), true), now);
        assert!(g.guards("mirelle"));
        // Another's stop changes nothing; its own does.
        g.event(&guarding(None, Some("Penny"), false), now);
        assert!(g.guards("Mirelle"));
        g.event(&guarding(None, Some("Mirelle"), false), now);
        assert_eq!(g.guarding, None);
        g.event(&guarding(Some("Brannoc"), None, true), now);
        assert_eq!(g.guarded_by.as_deref(), Some("Brannoc"));
        g.event(&guarding(Some("Brannoc"), None, false), now);
        assert_eq!(g.guarded_by, None);
    }

    #[tokio::test(start_paused = true)]
    async fn refusals_hold_it_after_three() {
        let now = Instant::now();
        let mut g = Guard::default();
        for _ in 0..REFUSALS - 1 {
            g.event(&GameEvent::GuardRefused { why: "not_here" }, now);
            assert!(g.may_ask(now));
        }
        g.event(&GameEvent::GuardRefused { why: "not_here" }, now);
        assert!(!g.may_ask(now));
        assert!(g.may_ask(now + HOLD));
        // A start clears it.
        g.event(&guarding(None, Some("Mirelle"), true), now);
        assert!(g.may_ask(now));
        // `You are not guarding anyone.` is no refusal.
        g.event(
            &GameEvent::GuardRefused {
                why: "not_guarding",
            },
            now,
        );
        assert_eq!((g.guarding.as_deref(), g.refusals), (None, 0));
    }

    #[test]
    fn a_party_screen_row_without_a_ward_ends_a_guard_once_screens_show_them() {
        let mut g = Guard {
            guarding: Some("Sasha".into()),
            guarded_by: Some("Riley".into()),
            ..Guard::default()
        };
        // No screen has shown a ward yet (1.20.0 shows none): a bare row says nothing.
        g.row("Rocco Ashvale", "Rocco Ashvale", None);
        g.row("Rocco Ashvale", "Riley Quillfen", None);
        assert_eq!(g.guarding.as_deref(), Some("Sasha"));
        assert_eq!(g.guarded_by.as_deref(), Some("Riley"));
        // The short guard row names the ward.
        g.row("Rocco Ashvale", "Rocco", Some("Sasha"));
        assert!(g.guards("Sasha") && g.screen_shows);
        // Rocco trained stats and the game dropped the guard without a word to him: his next
        // screen's row has no ward.
        g.row("Rocco Ashvale", "Sasha Thornwick", None);
        assert!(g.guards("Sasha"));
        g.row("Rocco Ashvale", "Rocco Ashvale", None);
        assert_eq!(g.guarding, None);
        g.row("Rocco Ashvale", "Riley Quillfen", None);
        assert_eq!(g.guarded_by, None);
        // Another's row naming this character is its guard.
        g.row("Rocco Ashvale", "Riley", Some("Rocco"));
        assert_eq!(g.guarded_by.as_deref(), Some("Riley"));
        // A login forgets what the screens showed.
        g.reset();
        assert!(!g.screen_shows);
    }

    #[tokio::test(start_paused = true)]
    async fn death_and_a_reconnect_end_it() {
        let now = Instant::now();
        let mut g = Guard::default();
        g.event(&guarding(None, Some("Mirelle"), true), now);
        g.event(&GameEvent::YouKilled, now);
        assert_eq!(g.guarding, None);
        g.event(&guarding(None, Some("Mirelle"), true), now);
        g.reset();
        assert_eq!(g, Guard::default());
    }
}
