//! Bringing every display up to date with what is live.

use crate::app::content::image::Content;
use crate::app::running::Running;
use crate::app::transition::{Transition, same_slide, transition_into};
use crate::gpu::badge::Corner;
use crate::gpu::frame_stats::FrameStats;
use crate::slides::prerender;
use slide_render::SlideRenderer;
use std::sync::Arc;
use std::time::Instant;

/// Font size of the debug overlay, in logical pixels (scaled up on
/// high-density displays such as Retina screens).
pub(crate) const OVERLAY_FONT_SIZE: f32 = 22.0;

impl Running {
    /// Shows or hides the frame-time overlay on every output (Settings →
    /// Debug, ADR-0011).
    pub(crate) fn set_debug_overlay(&mut self, on: bool) {
        if on {
            self.label_renderer.get_or_insert_with(SlideRenderer::new);
        } else {
            self.label_renderer = None;
        }
        let now = Instant::now();
        for output in &mut self.outputs {
            output.stats = on.then(|| FrameStats::new(now));
            if !on && let Some(gpu) = &self.gpu {
                output.surface.set_badge(gpu, Corner::TopLeft, None);
            }
            output.window().request_redraw();
        }
    }

    /// Starts a transition on every output if what should be on screen
    /// changed and its image is ready everywhere, brings new or resized
    /// outputs up to date, then asks for nearby slides to be drawn.
    pub(crate) fn update(&mut self, now: Instant) {
        self.watch_clock();
        let target = self.target_content();
        // What each output should show (one blacked out on its own shows
        // black, ADR-0014).
        let wanted: Vec<Content> = self
            .outputs
            .iter()
            .map(|output| self.target_for(output, target))
            .collect();
        let changed =
            target != self.shown
                || self.outputs.iter().zip(&wanted).any(|(output, wanted)| {
                    output.showing.is_some_and(|showing| showing != *wanted)
                });

        if changed
            && self
                .outputs
                .iter()
                .zip(&wanted)
                .all(|(output, wanted)| self.ready(*wanted, output))
        {
            if target != self.shown {
                self.play_target_video(target);
            }
            for index in 0..self.outputs.len() {
                let wanted = wanted[index];
                if self.outputs[index].showing == Some(wanted) {
                    continue;
                }
                let Some(image) = self.output_image(wanted, index) else {
                    continue;
                };
                let Some(gpu) = &self.gpu else {
                    continue;
                };
                let edited = same_slide(self.outputs[index].showing, wanted, self.loaded_version);
                let slide_transition = match wanted {
                    Content::Slide { index, .. } => {
                        self.transitions.get(index).copied().unwrap_or_default()
                    }
                    Content::Black => model::Transition::default(),
                };
                let screen_transition = self
                    .look_of
                    .get(&self.outputs[index].label)
                    .and_then(|look| self.looks.get(*look))
                    .and_then(|screen| screen.transition);
                let (style, duration) =
                    transition_into(wanted, edited, slide_transition, screen_transition);
                let output = &mut self.outputs[index];
                // Mid-transition, the running one ends at once and the new
                // one starts from its last image, so quick clicks never
                // stack transitions.
                let from = output.surface.to_image();
                output.showing = Some(wanted);
                match style {
                    Some((kind, direction)) => {
                        output.surface.set_images(gpu, from, image);
                        output.surface.set_style(kind, direction);
                        output.transition = Some(Transition {
                            started: now,
                            duration,
                        });
                    }
                    // None: a cut to the new image.
                    None => {
                        output.surface.set_images(gpu, image.clone(), image);
                        output.transition = None;
                    }
                }
                output.window().request_redraw();
            }
            self.shown = target;
        }

        // A window opened while a slide was already live (a display
        // connected, or the first one opened): its videos start now.
        if !self.outputs.is_empty()
            && self.playing_for != Some(self.shown)
            && self
                .outputs
                .iter()
                .all(|output| self.ready(self.shown, output))
        {
            self.play_target_video(self.shown);
        }

        // New or resized outputs: cut straight to what they should show.
        for index in 0..self.outputs.len() {
            if self.outputs[index].showing.is_some() {
                continue;
            }
            let wanted = self.target_for(&self.outputs[index], self.shown);
            let Some(image) = self.output_image(wanted, index) else {
                continue;
            };
            let Some(gpu) = &self.gpu else {
                continue;
            };
            let output = &mut self.outputs[index];
            output.surface.set_images(gpu, image.clone(), image);
            output.showing = Some(wanted);
            output.window().request_redraw();
        }

        self.prepare_nearby_slides();
        self.update_props(now);
    }

    /// Props on screen (ADR-0014): each output brings each prop on or off
    /// as it should show there (not while that display is black), once its
    /// image is drawn at the output's size.
    fn update_props(&mut self, now: Instant) {
        // Each prop as it looks now: one showing a slide's words changes
        // with the live slide (ADR-0010).
        let live = self.show.live().visible_slide();
        let views: Vec<(Option<model::Slide>, u64)> = self
            .props
            .iter()
            .map(|prop| {
                let song_info = live.map(|index| self.song_info_at(index));
                prop.view(&self.slides, live, song_info.as_deref(), |slide| {
                    self.shown_slide(slide)
                })
            })
            .collect();
        for index in 0..self.outputs.len() {
            let label = self.outputs[index].label.clone();
            let size = self.outputs[index].surface.size();
            let black = self.show.display_black(&label);
            let mut changed = false;
            for (prop, (shown, version)) in self.props.iter().zip(&views) {
                let wanted = prop.on(&label) && !black;
                let drawn = self
                    .prop_images
                    .get(&(prop.id, size))
                    .map(|(version, _)| *version);
                if wanted
                    && drawn != Some(*version)
                    && self.pending_props.insert((prop.id, *version, size))
                {
                    let slide = shown.clone().unwrap_or_else(|| prop.design.slide.clone());
                    self.prerenderer.request(prerender::Request {
                        slides: Arc::from(vec![slide]),
                        slide_size: prop.design.slide_size,
                        presentation_version: *version,
                        slide_index: 0,
                        song_info: String::new(),
                        screen: None,
                        look: None,
                        width: size.0,
                        height: size.1,
                        generation: self.generation,
                        prop: Some(prop.id),
                    });
                }
                // An older image shows until the new one is drawn.
                let show = wanted && drawn.is_some();
                let turns = &mut self.outputs[index].prop_transitions;
                let turn = match turns.iter().position(|turn| turn.id == prop.id) {
                    Some(found) => &mut turns[found],
                    None => {
                        turns.push(crate::slides::props::PropTransition::new(prop.id, now));
                        let last = turns.len() - 1;
                        &mut turns[last]
                    }
                };
                if turn.shown != show {
                    turn.turn(show, prop.transition(), now);
                    changed = true;
                }
            }
            if changed {
                self.outputs[index].window().request_redraw();
            }
        }
    }
}
