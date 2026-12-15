//! Props on screen (ADR-0014): which props show on which displays, and
//! how far each output has faded each one on or off.
//!
//! Pure state with no windowing or GPU code. A prop shows on every display
//! (but those it was taken off) or on the displays it was put on. It stays
//! through slide changes until taken off. A blacked-out display hides it
//! (the caller decides that, from `Show`).

use protocol::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Where a prop shows (shared with the operator, ADR-0014).
use protocol::PropPlace as Where;

/// A prop the operator put on screen (and maybe took off since).
#[derive(Debug, Clone)]
pub struct ShownProp {
    /// Its id in the library.
    pub id: i64,
    /// The prop, as last sent.
    pub design: Arc<model::Design>,
    /// Changes whenever the prop is sent changed, so its images are drawn
    /// again.
    pub version: u64,
    on: Where,
}

impl ShownProp {
    /// Whether it should show on display `label` (blacking out aside).
    pub fn on(&self, label: &str) -> bool {
        self.on.on(label)
    }

    /// How long it takes to fade on and off.
    pub fn fade(&self) -> Duration {
        Duration::from_millis(u64::from(
            self.design.fade_ms.unwrap_or(model::PROP_FADE_MS),
        ))
    }
}

/// The props put on screen, in the order they were first shown (later
/// ones on top).
#[derive(Debug, Default)]
pub struct Props {
    shown: Vec<ShownProp>,
    versions: u64,
}

impl Props {
    /// The props, bottom to top.
    pub fn iter(&self) -> impl Iterator<Item = &ShownProp> {
        self.shown.iter()
    }

    /// Every prop put on screen and where it shows, for the operator
    /// (ADR-0014).
    pub fn report(&self) -> Vec<protocol::PropShown> {
        self.shown
            .iter()
            .map(|shown| protocol::PropShown {
                prop: shown.id,
                place: shown.on.clone(),
            })
            .collect()
    }

    /// Applies a prop command. Returns true if anything changed.
    pub fn apply(&mut self, command: &Command) -> bool {
        match command {
            Command::ShowProp {
                prop,
                design,
                display,
            } => {
                self.versions += 1;
                let version = self.versions;
                let index = match self.shown.iter().position(|shown| shown.id == *prop) {
                    Some(index) => index,
                    None => {
                        self.shown.push(ShownProp {
                            id: *prop,
                            design: Arc::new((**design).clone()),
                            version,
                            on: Where::Only(Vec::new()),
                        });
                        self.shown.len() - 1
                    }
                };
                let shown = &mut self.shown[index];
                if *shown.design != **design {
                    shown.design = Arc::new((**design).clone());
                    shown.version = version;
                }
                shown.on = match (&shown.on, display) {
                    (_, None) => Where::Every { except: Vec::new() },
                    (Where::Every { except }, Some(display)) => Where::Every {
                        except: except
                            .iter()
                            .filter(|known| *known != display)
                            .cloned()
                            .collect(),
                    },
                    (Where::Only(displays), Some(display)) => {
                        let mut displays = displays.clone();
                        if !displays.contains(display) {
                            displays.push(display.clone());
                        }
                        Where::Only(displays)
                    }
                };
                true
            }
            Command::HideProp { prop, display } => {
                let Some(shown) = self.shown.iter_mut().find(|shown| shown.id == *prop) else {
                    return false;
                };
                let before = shown.on.clone();
                shown.on = match (&shown.on, display) {
                    (_, None) => Where::Only(Vec::new()),
                    (Where::Every { except }, Some(display)) => {
                        let mut except = except.clone();
                        if !except.contains(display) {
                            except.push(display.clone());
                        }
                        Where::Every { except }
                    }
                    (Where::Only(displays), Some(display)) => Where::Only(
                        displays
                            .iter()
                            .filter(|known| *known != display)
                            .cloned()
                            .collect(),
                    ),
                };
                shown.on != before
            }
            Command::HideAllProps => {
                let mut changed = false;
                for shown in &mut self.shown {
                    if shown.on != Where::Only(Vec::new()) {
                        shown.on = Where::Only(Vec::new());
                        changed = true;
                    }
                }
                changed
            }
            _ => false,
        }
    }
}

/// How far one output has faded one prop on (1.0) or off (0.0).
#[derive(Debug, Clone, Copy)]
pub struct PropFade {
    /// Which prop.
    pub id: i64,
    /// Fading on (or shown); otherwise fading off (or gone).
    pub shown: bool,
    from: f32,
    started: Instant,
    duration: Duration,
}

impl PropFade {
    /// A prop not on screen yet.
    pub fn new(id: i64, now: Instant) -> Self {
        Self {
            id,
            shown: false,
            from: 0.0,
            started: now,
            duration: Duration::ZERO,
        }
    }

    /// How opaque it is at `now`.
    pub fn opacity(&self, now: Instant) -> f32 {
        let target = if self.shown { 1.0 } else { 0.0 };
        if self.duration.is_zero() {
            return target;
        }
        let progress = (now.saturating_duration_since(self.started).as_secs_f32()
            / self.duration.as_secs_f32())
        .min(1.0);
        self.from + (target - self.from) * progress
    }

    /// Whether it is still fading at `now`.
    pub fn fading(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.started) < self.duration
    }

    /// Starts fading on (`shown`) or off over `duration`, from wherever it
    /// is now.
    pub fn turn(&mut self, shown: bool, duration: Duration, now: Instant) {
        if self.shown == shown {
            return;
        }
        self.from = self.opacity(now);
        self.shown = shown;
        self.started = now;
        self.duration = duration;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(prop: i64, display: Option<&str>) -> Command {
        Command::ShowProp {
            prop,
            design: Box::new(model::Design::new("Logo")),
            display: display.map(String::from),
        }
    }

    fn hide(prop: i64, display: Option<&str>) -> Command {
        Command::HideProp {
            prop,
            display: display.map(String::from),
        }
    }

    fn on(props: &Props, label: &str) -> bool {
        props.iter().next().is_some_and(|shown| shown.on(label))
    }

    #[test]
    fn a_prop_shows_where_it_was_put() {
        let mut props = Props::default();
        assert!(props.apply(&show(1, Some("Front"))));
        assert!(on(&props, "Front"));
        assert!(!on(&props, "Back"));
        props.apply(&show(1, None));
        assert!(on(&props, "Back"), "every display now");
        props.apply(&hide(1, Some("Back")));
        assert!(on(&props, "Front"));
        assert!(!on(&props, "Back"), "every display but that one");
        props.apply(&hide(1, None));
        assert!(!on(&props, "Front"));
        assert!(!props.apply(&hide(9, None)), "a prop never shown");
    }

    #[test]
    fn remove_all_props_takes_every_one_off() {
        let mut props = Props::default();
        props.apply(&show(1, None));
        props.apply(&show(2, Some("Front")));
        assert!(props.apply(&Command::HideAllProps));
        assert!(props.iter().all(|shown| !shown.on("Front")));
        assert!(
            !props.apply(&Command::HideAllProps),
            "nothing left to take off"
        );
    }

    #[test]
    fn a_prop_fades_on_and_off_from_where_it_is() {
        let start = Instant::now();
        let mut fade = PropFade::new(1, start);
        assert_eq!(fade.opacity(start), 0.0);
        fade.turn(true, Duration::from_millis(500), start);
        let half = start + Duration::from_millis(250);
        assert!((fade.opacity(half) - 0.5).abs() < 0.01);
        assert!(fade.fading(half));
        // Taken off halfway: it fades out from there.
        fade.turn(false, Duration::from_millis(500), half);
        assert!((fade.opacity(half) - 0.5).abs() < 0.01);
        assert_eq!(fade.opacity(half + Duration::from_secs(1)), 0.0);
    }
}
