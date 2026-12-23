//! Props on screen (ADR-0014): which props show on which displays, and
//! how far each output has brought each one on or taken it off.
//!
//! Pure state with no windowing or GPU code. A prop shows on every display
//! (but those it was taken off) or on the displays it was put on. It stays
//! through slide changes until taken off. A blacked-out display hides it
//! (the caller decides that, from `Show`).

use protocol::{Command, PropPlace as Where};
use std::sync::Arc;
use std::time::{Duration, Instant};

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

    /// How it comes on and goes off.
    pub fn transition(&self) -> model::Transition {
        self.design.prop_transition()
    }

    /// The prop as it looks while slide `live` of `slides` is on screen
    /// (`None`: no slide's words are), its song's details `song_info`
    /// (ADR-0010), with `shown_text` filled in (what
    /// macros changed by class, timers and the time), and a number for
    /// that look: the same look, the same number. Text boxes showing a
    /// slide's words (ADR-0010) show them; a prop with none of these
    /// always looks the same (`None`: its own slide), so it is drawn again
    /// only when it changes.
    pub fn view(
        &self,
        slides: &[model::Slide],
        live: Option<usize>,
        song_info: Option<&str>,
        shown_text: impl Fn(&model::Slide) -> Option<model::Slide>,
    ) -> (Option<model::Slide>, u64) {
        use std::hash::{Hash, Hasher};
        // What macros changed by class, timers and the time first
        // (`shown_text`): a box given text by class no longer shows a
        // slide's words.
        let changed = shown_text(&self.design.slide);
        let slide = changed.as_ref().unwrap_or(&self.design.slide);
        let sourced = match live {
            Some(index) => slide.with_text_sources(slides, index, song_info.unwrap_or_default()),
            None => slide.with_text_sources(&[], 0, ""),
        };
        let Some(shown) = sourced.or(changed) else {
            return (None, self.version);
        };
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        self.version.hash(&mut hasher);
        for element in &shown.elements {
            element.hidden().hash(&mut hasher);
            if let model::Element::Text(text_box) = element {
                text_box.text.hash(&mut hasher);
            }
        }
        (Some(shown), hasher.finish())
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

/// How far one output has brought one prop on (1.0) or taken it off
/// (0.0), and with which transition (ADR-0014).
#[derive(Debug, Clone, Copy)]
pub struct PropTransition {
    /// Which prop.
    pub id: i64,
    /// Coming on (or shown); otherwise going off (or gone).
    pub shown: bool,
    /// How it comes on and goes off: the prop's transition when it was
    /// last turned.
    pub transition: model::Transition,
    from: f32,
    started: Instant,
    duration: Duration,
}

impl PropTransition {
    /// A prop not on screen yet.
    pub fn new(id: i64, now: Instant) -> Self {
        Self {
            id,
            shown: false,
            transition: model::PROP_TRANSITION,
            from: 0.0,
            started: now,
            duration: Duration::ZERO,
        }
    }

    /// How far on it is at `now`: 0.0 off, 1.0 fully on. Going off runs
    /// the same transition backwards.
    pub fn amount(&self, now: Instant) -> f32 {
        let target = if self.shown { 1.0 } else { 0.0 };
        if self.duration.is_zero() {
            return target;
        }
        let progress = (now.saturating_duration_since(self.started).as_secs_f32()
            / self.duration.as_secs_f32())
        .min(1.0);
        self.from + (target - self.from) * progress
    }

    /// Whether it is still coming on or going off at `now`.
    pub fn running(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.started) < self.duration
    }

    /// Starts bringing it on (`shown`) or taking it off with `transition`,
    /// from wherever it is now. None cuts.
    pub fn turn(&mut self, shown: bool, transition: model::Transition, now: Instant) {
        if self.shown == shown {
            return;
        }
        self.from = self.amount(now);
        self.shown = shown;
        self.transition = transition;
        self.started = now;
        self.duration = Duration::from_millis(u64::from(transition.duration()));
    }
}

#[cfg(test)]
#[path = "../../tests/unit/slides/props.rs"]
mod tests;
