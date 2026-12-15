//! The slide editor: the Edit tab (ADR-0009, ADR-0010).
//!
//! It edits what the Show grid shows: the presentation, or the library deck
//! opened from the library. The slide in the center is drawn by
//! `slide-render` on the preview thread, so it looks exactly like the
//! projector; the UI draws element outlines, handles and, while typing, a
//! text field on top.
//!
//! Dragging and typing change the slide at once and redraw it, but the
//! change is only *committed* when the drag or the typing ends: then a
//! library deck is saved to the database, or the presentation is marked
//! unsaved and sent to the output engine (so a live slide updates).

use super::{Controller, THUMBNAIL_SIZE, to_slint_image};
use crate::previews::{self, Drawn, Purpose};
use crate::{Editor, EditorElement};
use model::{
    Color, Element, Ellipse, Outline, Rectangle, Slide, SlideSize, StrokeStyle, TextAlignment,
    TextBox, TextStyle, VerticalAlignment,
};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::rc::Rc;

mod crop;
mod dragging;
mod live;
mod snapping;
mod typing;

/// The smallest an element can be resized to, in slide pixels.
const MIN_ELEMENT_SIZE: i32 = 20;

/// Which color of the selected elements a color field sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorTarget {
    /// A text box's text.
    Text,
    /// An element's fill (a text box's background).
    Fill,
    /// An element's outline.
    Stroke,
}

impl ColorTarget {
    /// From the UI's number: 0 text, 1 fill, 2 outline.
    pub fn from_index(index: i32) -> Option<Self> {
        match index {
            0 => Some(Self::Text),
            1 => Some(Self::Fill),
            2 => Some(Self::Stroke),
            _ => None,
        }
    }
}

/// A change to the selected element's place in the layer order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reorder {
    /// On top of everything.
    ToFront,
    /// One step up.
    Forward,
    /// One step down.
    Backward,
    /// Behind everything.
    ToBack,
}

impl Reorder {
    /// From the UI's number: 0 to front, 1 forward, 2 backward, 3 to back.
    pub fn from_index(index: i32) -> Option<Self> {
        match index {
            0 => Some(Self::ToFront),
            1 => Some(Self::Forward),
            2 => Some(Self::Backward),
            3 => Some(Self::ToBack),
            _ => None,
        }
    }
}

/// The editor's state.
pub(super) struct EditorState {
    /// The slide being edited: its number across what is being edited.
    slide: Option<usize>,
    /// The library deck being edited (`None`: the presentation). When this
    /// changes, editing starts again at the first slide.
    source: Option<database::DeckId>,
    /// True since the Overlays tab was opened (until the Edit tab is): the
    /// editor edits the selected prop's or theme's slide instead
    /// (ADR-0024, ADR-0025).
    overlays_mode: bool,
    /// The Edit tab's slide while the Overlays tab uses the editor, to go
    /// back to.
    edit_slide: Option<usize>,
    /// The selected elements, in order (several with ⌘-click, Shift-click
    /// or by dragging a box around them).
    pub(super) selected: Vec<usize>,
    /// The text box being typed into.
    typing: Option<usize>,
    /// While typing: the caret and where the selection starts, as byte
    /// offsets of the text (equal when nothing is selected).
    caret: (usize, usize),
    /// While typing: where the caret can stand in the drawn text.
    geometry: Option<slide_render::TextGeometry>,
    /// The last press on the typed text, to recognize double and triple
    /// clicks and drag by words or lines.
    last_press: Option<typing::Press>,
    /// An element being moved or resized, and how many drags there were.
    drag: Option<dragging::Drag>,
    drag_counter: u64,
    /// While dragging (and until the slide is drawn again): each dragged
    /// element drawn alone, moved by the window with the mouse.
    sprites: std::collections::HashMap<usize, slint::Image>,
    /// While the size field is being typed into: what it applies to, as
    /// selected when typing into it began.
    size_target: Option<SizeTarget>,
    /// Each shape's proportions for the Size lock, by element: the size it
    /// had when the lock last took its shape, and the size last set. While
    /// the shape is still the size last set, the other side follows these
    /// proportions, not the rounded current size (which would drift: one
    /// pixel wider might never add up to a pixel taller).
    shape_sizes: std::collections::HashMap<usize, ShapeSize>,
    /// The size of the slide on screen, in physical pixels.
    canvas: (u32, u32),
    /// Increases with every drawing request; older drawings are ignored.
    serial: u64,
    /// The font size each element was last drawn at, slide pixels.
    fitted: Vec<u32>,
    /// The elements shown. Rows are updated in place, so an element being
    /// dragged or typed into isn't rebuilt under the mouse.
    elements: Rc<VecModel<EditorElement>>,
    /// Every font family (bundled first, then the system's) with the
    /// weights it has, once listed on a background thread the first time
    /// the Edit tab opens.
    font_families: Option<Vec<slide_render::FontFamily>>,
    loading_fonts: bool,
    /// What's typed in the font search box.
    font_query: String,
    /// Video and sound names for the element list, looked up once each
    /// (the rows are rebuilt while dragging).
    media_names: std::cell::RefCell<std::collections::HashMap<model::MediaId, String>>,
    /// The cameras and sound inputs, as last listed (ADR-0073).
    live_inputs: live::LiveInputs,
    /// What the LIVE VIDEO section's menus choose.
    live_choices: std::cell::RefCell<live::LiveChoices>,
    /// The selected Live Input's preview (ADR-0079): what it shows, the
    /// running preview, and its number (older ones' pictures are
    /// ignored).
    live_preview: std::cell::RefCell<Option<(media::PreviewSource, media::LivePreview)>>,
    preview_serial: std::cell::Cell<u64>,
    /// The sound preview's wave: how loud (smoothed) and how far along,
    /// and how wide its box is for a height of 40.
    wave: std::cell::Cell<(f32, f32)>,
    wave_width: std::cell::Cell<f32>,
    /// The Edit or Overlays tab is open: only then do previews run.
    editor_open: std::cell::Cell<bool>,
    /// The element in crop mode (ADR-0077), its whole picture drawn
    /// (shown faintly around it), and that drawing's number.
    cropping: std::cell::Cell<Option<usize>>,
    crop_whole: std::cell::RefCell<Option<slint::Image>>,
    crop_serial: u64,
    /// True once the devices were listed for the Live Inputs
    /// selected now; listed again for the next selection.
    inputs_listed: std::cell::Cell<bool>,
}

/// A shape's proportions for the Size lock (see `shape_sizes`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ShapeSize {
    /// Width and height whose proportions the lock keeps.
    shape: (u32, u32),
    /// Width and height last set from the Size fields.
    last: (u32, u32),
}

/// Where a video being converted will go (ADR-0037): a slide of what was
/// being edited when it was added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct EditorPlace {
    overlays: bool,
    source: Option<database::DeckId>,
    /// In the Overlays tab: the section and the design.
    design: Option<(usize, usize)>,
    slide: usize,
}

/// An element's frame for snapping: an icon's frame, which is always the
/// same size (ADR-0055, ADR-0076); the upright box around a turned element
/// (ADR-0060).
fn snapped_frame(element: &Element) -> model::Frame {
    if element.is_icon() {
        element.shown_frame()
    } else {
        element.frame().bounds()
    }
}

/// A text's first line, cut to a few words, for the element list (`None`
/// if it has no text).
fn first_words(text: &str) -> Option<String> {
    const MOST: usize = 40;
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    if line.chars().count() <= MOST {
        return Some(line.into());
    }
    let cut: String = line.chars().take(MOST).collect();
    Some(format!("{}…", cut.trim_end()))
}

/// Whether `element` is drawn without corners (a circle, triangle, star or
/// heart), so the Corners field doesn't apply to it.
fn has_no_corners(element: &Element) -> bool {
    matches!(element, Element::Ellipse(_) | Element::Shape(_))
}

/// How close (in degrees) a turn dragged with the handle comes to a right
/// angle before it snaps to it (ADR-0060).
const RIGHT_ANGLE_SNAP: f32 = 4.0;

/// A turn dragged with the handle to `degrees`, in whole degrees from 0 to
/// 359: in 15° steps with `steps` (Shift held), otherwise snapped to a
/// right angle when within [`RIGHT_ANGLE_SNAP`] of one.
fn handle_rotation(degrees: f32, steps: bool) -> i32 {
    let turned = if steps {
        (degrees / 15.0).round() * 15.0
    } else {
        let right_angle = (degrees / 90.0).round() * 90.0;
        if (degrees - right_angle).abs() <= RIGHT_ANGLE_SNAP {
            right_angle
        } else {
            degrees.round()
        }
    };
    model::normalized_rotation(turned as i32)
}

/// What a size typed into the size field applies to.
#[derive(Debug, Clone, PartialEq, Eq)]
enum SizeTarget {
    /// Selected text (box, bytes) while typing in that box.
    Text(usize, std::ops::Range<usize>),
    /// The whole of these text boxes.
    Boxes(Vec<usize>),
}

/// The Overlays tab's number in the window's tab bar.
const OVERLAYS_TAB: i32 = 2;

impl Default for EditorState {
    fn default() -> Self {
        Self {
            slide: None,
            source: None,
            overlays_mode: false,
            edit_slide: None,
            selected: Vec::new(),
            typing: None,
            caret: (0, 0),
            geometry: None,
            last_press: None,
            drag: None,
            drag_counter: 0,
            sprites: std::collections::HashMap::new(),
            size_target: None,
            shape_sizes: std::collections::HashMap::new(),
            canvas: (0, 0),
            serial: 0,
            fitted: Vec::new(),
            elements: Rc::new(VecModel::default()),
            font_families: None,
            loading_fonts: false,
            font_query: String::new(),
            media_names: Default::default(),
            live_inputs: live::LiveInputs::default(),
            live_choices: Default::default(),
            inputs_listed: Default::default(),
            cropping: Default::default(),
            live_preview: Default::default(),
            preview_serial: Default::default(),
            wave: Default::default(),
            wave_width: std::cell::Cell::new(200.0),
            editor_open: Default::default(),
            crop_whole: Default::default(),
            crop_serial: 0,
        }
    }
}

impl Controller {
    // ---------------------------------------------------------------------
    // From the UI
    // ---------------------------------------------------------------------

    /// The Edit tab (`overlays` false) or the Overlays tab (true) was opened:
    /// they share the editor. Starts listing fonts and their weights
    /// (once).
    pub fn editor_opened(&mut self, overlays: bool) {
        if overlays != self.editor.overlays_mode {
            self.end_typing();
            self.editor.overlays_mode = overlays;
            self.editor.slide = if overlays {
                self.editor.edit_slide = self.editor.slide;
                None
            } else {
                self.editor.edit_slide.take()
            };
            self.editor.selected.clear();
            self.editor.typing = None;
        }
        if overlays {
            self.designs_opened();
        }
        if self.editor.font_families.is_none() && !self.editor.loading_fonts {
            self.editor.loading_fonts = true;
            let started = std::time::Instant::now();
            let spawned = std::thread::Builder::new()
                .name("system-fonts".into())
                .spawn(move || {
                    let families = slide_render::font_families();
                    // The bundled fonts for the font picker, read from the
                    // shared fonts folder here, off the UI thread (ADR-0021).
                    let bundled: Vec<Vec<u8>> = slide_render::bundled_font_files()
                        .iter()
                        .filter_map(|path| match std::fs::read(path) {
                            Ok(bytes) => Some(bytes),
                            Err(error) => {
                                tracing::warn!(file = %path.display(), %error, "couldn't read a bundled font");
                                None
                            }
                        })
                        .collect();
                    tracing::debug!(
                        families = families.len(),
                        elapsed_ms = started.elapsed().as_millis() as u64,
                        "listed fonts and their weights"
                    );
                    let _ = slint::invoke_from_event_loop(move || {
                        register_ui_fonts(bundled);
                        crate::with_controller(|controller| controller.fonts_listed(families));
                    });
                });
            if let Err(error) = spawned {
                tracing::error!(%error, "could not start listing system fonts");
                self.editor.font_families = Some(Vec::new());
                self.editor.loading_fonts = false;
            }
        }
        self.editor_refresh();
    }

    /// Gives the UI the editor's element list. Called once at startup, so
    /// the list is attached whenever the Edit tab is first shown.
    pub(super) fn attach_editor(&self) {
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<Editor>()
                .set_elements(ModelRc::from(self.editor.elements.clone()));
        }
    }

    fn fonts_listed(&mut self, families: Vec<slide_render::FontFamily>) {
        self.editor.font_families = Some(families);
        self.editor.loading_fonts = false;
        self.show_editor_elements();
        self.show_editor_toolbar();
    }

    /// Another prop or theme is being edited (or none): starts again with nothing
    /// selected.
    pub(super) fn editor_design_changed(&mut self) {
        if !self.editor.overlays_mode {
            return;
        }
        self.end_typing();
        self.editor.selected.clear();
        self.editor.typing = None;
        self.editor.slide = None;
        self.editor_refresh();
    }

    /// True while the Overlays tab is open (the menus' Undo and Delete then
    /// act on the prop or theme).
    pub(super) fn editing_overlays(&self) -> bool {
        self.editor.overlays_mode
            && self
                .ui
                .upgrade()
                .is_some_and(|ui| ui.get_current_tab() == OVERLAYS_TAB)
    }

    /// A slide was clicked in the editor's list.
    pub fn editor_select_slide(&mut self, index: usize) {
        if self.editor.overlays_mode {
            return;
        }
        self.end_typing();
        self.editor.slide = Some(index);
        self.editor.selected.clear();
        self.editor_refresh();
    }

    /// The slide's size on screen changed (window pixels).
    pub fn editor_canvas_resized(&mut self, width: f32, height: f32) {
        let scale = self
            .ui
            .upgrade()
            .map_or(1.0, |ui| ui.window().scale_factor());
        self.editor.canvas = (
            (width * scale).round().max(0.0) as u32,
            (height * scale).round().max(0.0) as u32,
        );
        self.request_editor_image();
    }

    /// An element was clicked without ⌘ or Shift (or -1: the background).
    /// It becomes the only selected element, unless it is already part of
    /// the selection (so dragging it moves them all).
    pub fn editor_select_element(&mut self, index: i32) {
        let count = self.editor_slide().map_or(0, |slide| slide.elements.len());
        // A hidden element can't be selected (ADR-0063).
        if usize::try_from(index).is_ok_and(|index| self.element_hidden(index)) {
            return;
        }
        match usize::try_from(index).ok().filter(|index| *index < count) {
            Some(index) if self.editor.selected.contains(&index) => {}
            Some(index) => self.editor.selected = vec![index],
            None => self.editor.selected.clear(),
        }
        self.show_editor_selection();
        self.show_editor_toolbar();
    }

    /// ⌘-click or Shift-click on an element: adds it to the selection, or
    /// takes it out.
    pub fn editor_toggle_element(&mut self, index: usize) {
        let count = self.editor_slide().map_or(0, |slide| slide.elements.len());
        if index >= count || self.element_hidden(index) {
            return;
        }
        match self
            .editor
            .selected
            .iter()
            .position(|selected| *selected == index)
        {
            Some(position) => {
                self.editor.selected.remove(position);
            }
            None => {
                self.editor.selected.push(index);
                self.editor.selected.sort_unstable();
            }
        }
        self.show_editor_selection();
        self.show_editor_toolbar();
    }

    /// A box was dragged on the slide from (`x1`, `y1`) to (`x2`, `y2`)
    /// (slide pixels): every element it touches is selected (added to the
    /// selection with `add`).
    pub fn editor_select_in_rect(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, add: bool) {
        let Some(slide) = self.editor_slide() else {
            return;
        };
        let touched = elements_touching(slide, (x1.min(x2), y1.min(y2), x1.max(x2), y1.max(y2)));
        if !add {
            self.editor.selected.clear();
        }
        for index in touched {
            if !self.editor.selected.contains(&index) {
                self.editor.selected.push(index);
            }
        }
        self.editor.selected.sort_unstable();
        self.show_editor_selection();
        self.show_editor_toolbar();
    }

    /// An element is being dragged to (`x`, `y`): where the mouse alone
    /// puts it. Every selected element moves by the same amount, then they
    /// snap together, unless `free` (⌘ held, ADR-0058).
    pub fn editor_move_element(&mut self, index: usize, x: i32, y: i32, free: bool) {
        let Some(frame) = self
            .editor_slide()
            .and_then(|slide| slide.elements.get(index))
        else {
            return;
        };
        let (dx, dy) = (x - frame.frame().x, y - frame.frame().y);
        if dx == 0 && dy == 0 {
            return;
        }
        let mut moving = self.editor.selected.clone();
        if !moving.contains(&index) {
            moving = vec![index];
        }
        // Hidden elements never move (ADR-0063).
        moving.retain(|index| !self.element_hidden(*index));
        if moving.is_empty() {
            return;
        }
        self.drag_step(&moving);
        if let Some(slide) = self.editor_slide_mut() {
            for &index in &moving {
                if let Some(element) = slide.elements.get_mut(index) {
                    let frame = element.frame_mut();
                    frame.x += dx;
                    frame.y += dy;
                }
            }
        }
        // Snap the box around everything moving, as one (ADR-0058).
        let mut guides = Vec::new();
        if !free
            && let Some((targets, distance)) = self.snap_targets(&moving)
            && let Some(slide) = self.editor_slide()
            && let Some(around) = snapping::bounding(
                moving
                    .iter()
                    .filter_map(|index| slide.elements.get(*index).map(snapped_frame)),
            )
        {
            let ((shift_x, shift_y), found) = snapping::snap_move(around, &targets, distance);
            guides = found;
            if (shift_x, shift_y) != (0, 0)
                && let Some(slide) = self.editor_slide_mut()
            {
                for &index in &moving {
                    if let Some(element) = slide.elements.get_mut(index) {
                        let frame = element.frame_mut();
                        frame.x += shift_x;
                        frame.y += shift_y;
                    }
                }
            }
        }
        self.show_guides(&guides);
        self.editor_slide_changed(false);
    }

    /// What dragged elements (`moving`) can snap to (ADR-0058): the slide's
    /// edges and centers and every other element's, and how close counts,
    /// in slide pixels. `None` before the editor knows its size.
    fn snap_targets(&self, moving: &[usize]) -> Option<(snapping::Targets, f32)> {
        let slide = self.editor_slide()?;
        let size = self.editor_slide_size();
        let scale = self
            .ui
            .upgrade()
            .map_or(1.0, |ui| ui.window().scale_factor());
        let shown_width = self.editor.canvas.0 as f32 / scale;
        if shown_width <= 0.0 {
            return None;
        }
        let distance = snapping::SNAP_DISTANCE * size.width as f32 / shown_width;
        // Hidden elements (ADR-0063) aren't there to line up with.
        let others = slide
            .elements
            .iter()
            .enumerate()
            .filter(|(index, element)| !moving.contains(index) && !element.hidden())
            .map(|(_, element)| snapped_frame(element));
        Some((
            snapping::Targets::new(size.width, size.height, others),
            distance,
        ))
    }

    /// Shows snapping guides on the slide (none: hides them).
    fn show_guides(&self, guides: &[snapping::Guide]) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let rows: Vec<crate::ui::GuideLine> = guides
            .iter()
            .map(|guide| crate::ui::GuideLine {
                vertical: guide.vertical,
                at: guide.at,
                from: guide.from,
                to: guide.to,
            })
            .collect();
        ui.global::<Editor>()
            .set_guides(slint::ModelRc::from(std::rc::Rc::new(
                slint::VecModel::from(rows),
            )));
    }

    /// An element is being resized by a handle (only shown when one
    /// element is selected) to `proposed` (`x`, `y`, `width`, `height`).
    ///
    /// With `keep_aspect` (Shift held), the element keeps the shape it had
    /// when the drag started. `edges` says which edges the handle moves
    /// (1 left, 2 right, 4 top, 8 bottom).
    pub fn editor_resize_element(
        &mut self,
        index: usize,
        proposed: (i32, i32, i32, i32),
        keep_aspect: bool,
        edges: i32,
        free: bool,
    ) {
        let (x, y, width, height) = proposed;
        self.drag_step(&[index]);
        let start = self.drag_start_frame(index);
        let locked = self.size_locked();
        // A turned element's sides aren't upright: they don't snap.
        let turned = self
            .editor_slide()
            .and_then(|slide| slide.elements.get(index))
            .is_some_and(|element| element.frame().is_rotated());
        // The edges being dragged snap (ADR-0058), unless ⌘ is held.
        let mut guides = Vec::new();
        let (x, y, width, height) = match self
            .snap_targets(&[index])
            .filter(|_| !free && !turned && width > 0 && height > 0)
        {
            Some((targets, distance)) => {
                let proposed = model::Frame {
                    x,
                    y,
                    width: width as u32,
                    height: height as u32,
                    rotation: 0,
                };
                let (snapped, found) = snapping::snap_resize(proposed, edges, &targets, distance);
                guides = found;
                (
                    snapped.x,
                    snapped.y,
                    snapped.width as i32,
                    snapped.height as i32,
                )
            }
            None => (x, y, width, height),
        };
        self.show_guides(&guides);
        if let Some(element) = self.editor_element_mut(index) {
            // The Size lock works like a held Shift for pictures and shapes
            // (text boxes have no Size section, so no lock).
            let keep_aspect = keep_aspect || (locked && !matches!(element, Element::Text(_)));
            let frame = element.frame_mut();
            let (x, y, width, height) = match start.filter(|_| keep_aspect) {
                Some(start) => dragging::keep_aspect(
                    start,
                    *frame,
                    (x, y, width, height),
                    dragging::Edges::from_bits(edges),
                ),
                None => (x, y, width, height),
            };
            (frame.x, frame.width) = clamp_edge(frame.x, frame.width, x, width);
            (frame.y, frame.height) = clamp_edge(frame.y, frame.height, y, height);
            // Turned (ADR-0060): the handle works along the element's own
            // sides; the side opposite it stays where it was on screen.
            if turned {
                let start = start.unwrap_or(*frame);
                (frame.x, frame.y) = dragging::turned_resize_origin(
                    start,
                    frame.width as i32,
                    frame.height as i32,
                    dragging::Edges::from_bits(edges),
                );
            }
            self.editor_slide_changed(false);
            self.show_size_fields();
        }
    }

    /// The turn handle of element `index` is being dragged to `degrees`
    /// clockwise (ADR-0060): in 15° steps with `steps` (Shift held),
    /// otherwise snapping to right angles. Saved when the drag ends.
    pub fn editor_rotate_element(&mut self, index: usize, degrees: f32, steps: bool) {
        let rotation = handle_rotation(degrees, steps);
        self.drag_step(&[index]);
        if let Some(element) = self.editor_element_mut(index)
            && !element.is_icon()
            && element.frame().rotation != rotation
        {
            element.frame_mut().rotation = rotation;
            self.editor_slide_changed(false);
            self.show_size_fields();
        }
    }

    /// The Angle field was typed in (applied on Enter or when left):
    /// every selected element (but sounds) turns to it. Something that
    /// isn't a number puts the old value back.
    pub fn editor_set_rotation_text(&mut self, text: &str) {
        let text = text.trim().trim_end_matches('°').trim();
        match text.parse::<i32>() {
            Ok(degrees) => self.set_rotation(|_| degrees),
            Err(_) => self.show_size_fields(),
        }
    }

    /// The Angle field's arrows: a degree more or less.
    pub fn editor_step_rotation(&mut self, step: i32) {
        self.set_rotation(|current| current + step);
    }

    /// Turns every selected element but sounds to `rotation(current)`
    /// degrees, and saves.
    fn set_rotation(&mut self, rotation: impl Fn(i32) -> i32) {
        let selected = self.editor.selected.clone();
        let mut changed = false;
        if let Some(slide) = self.editor_slide_mut() {
            for index in selected {
                let Some(element) = slide.elements.get_mut(index) else {
                    continue;
                };
                if element.is_icon() {
                    continue;
                }
                let frame = element.frame_mut();
                let turned = model::normalized_rotation(rotation(frame.rotation));
                if frame.rotation != turned {
                    frame.rotation = turned;
                    changed = true;
                }
            }
        }
        if changed {
            self.editor_slide_changed(true);
        }
        self.show_size_fields();
    }

    /// An arrow key (ADR-0058): the selected elements move by `dx`, `dy`
    /// slide pixels, without snapping (it is for fine-tuning). Saved, so
    /// each press can be undone.
    pub fn editor_nudge(&mut self, dx: i32, dy: i32) {
        if self.editor.selected.is_empty() || self.editor.typing.is_some() {
            return;
        }
        let selected = self.editor.selected.clone();
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        for index in selected {
            // Hidden elements never move (ADR-0063).
            if let Some(element) = slide.elements.get_mut(index)
                && !element.hidden()
            {
                let frame = element.frame_mut();
                frame.x += dx;
                frame.y += dy;
            }
        }
        self.editor_slide_changed(true);
        self.show_size_fields();
    }

    /// A drag ended: the slide is drawn whole again and saved.
    pub fn editor_finish_change(&mut self) {
        self.show_guides(&[]);
        self.drag_end();
        self.editor_slide_changed(true);
    }

    /// ⌘A in the editor (not while typing, where it selects the text):
    /// selects every element on the slide.
    pub fn editor_select_all(&mut self) {
        let count = self.editor_slide().map_or(0, |slide| slide.elements.len());
        self.editor.selected = (0..count)
            .filter(|index| !self.element_hidden(*index))
            .collect();
        self.show_editor_selection();
        self.show_editor_toolbar();
    }

    /// A text box was double-clicked at slide position (`x`, `y`): type
    /// into it, with the word there selected.
    pub fn editor_start_typing(&mut self, index: usize, x: f32, y: f32) {
        // A theme's import box shows "Text" placeholders and can't be typed
        // into (ADR-0027).
        if !matches!(
            self.editor_element_mut(index),
            Some(Element::Text(text_box))
                if text_box.import_lines.is_none() && text_box.text_source.is_none()
        ) {
            return;
        }
        self.editor.selected = vec![index];
        self.editor.typing = Some(index);
        self.editor.geometry = None;
        self.show_editor_selection();
        // The caret starts at the end of the text; the drawing that follows
        // brings where the letters are (ADR-0018), and then the word that
        // was double-clicked is selected.
        let end = self.typed_box().map_or(0, |text_box| text_box.text.len());
        self.set_caret(end, end);
        self.double_click_to_type(x, y);
        self.request_editor_image();
    }

    /// The text being typed changed.
    pub fn editor_text_edited(&mut self, index: usize, text: &str) {
        if let Some(Element::Text(text_box)) = self.editor_element_mut(index) {
            // Styled parts move with the typed text (ADR-0017).
            text_box.set_text(text.to_string());
            // Typing ends a run of clicks, and any click still waiting for
            // the text to be drawn.
            self.editor.last_press = None;
            self.editor_slide_changed(false);
        }
    }

    /// Typing ended (Esc, or a click elsewhere).
    pub fn editor_stop_typing(&mut self) {
        self.end_typing();
        self.show_editor_selection();
        self.request_editor_image();
    }

    /// "+ Add Element": Text Box (0), Rectangle (1), Circle (3), Triangle
    /// (6), Star (7), Heart (8) or Live Input (9); Image (2), Video (4) and
    /// Audio (5) ask for a file first. A new text box is ready to type into.
    pub fn editor_add_element(&mut self, kind: i32) {
        self.end_typing();
        if kind == 2 {
            self.editor_add_image();
            return;
        }
        if kind == 4 {
            self.editor_add_video();
            return;
        }
        if kind == 5 {
            self.editor_add_sound();
            return;
        }
        if kind == 9 {
            self.editor_add_live_input();
            return;
        }
        let size = self.editor_slide_size();
        let element = match kind {
            0 => {
                let mut text_box = TextBox::filling(size, "");
                text_box.frame = model::Frame::centered(size, size.width * 3 / 5, size.height / 4);
                Element::Text(text_box)
            }
            1 => Element::Rectangle(Rectangle::new_on(size)),
            3 => Element::Ellipse(Ellipse::new_on(size)),
            6 => Element::Shape(model::Shape::new_on(size, model::ShapeKind::Triangle)),
            7 => Element::Shape(model::Shape::new_on(size, model::ShapeKind::Star)),
            8 => Element::Shape(model::Shape::new_on(size, model::ShapeKind::Heart)),
            _ => return,
        };
        let is_text = matches!(element, Element::Text(_));
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        slide.elements.push(element);
        let index = slide.elements.len() - 1;
        self.editor.selected = vec![index];
        self.editor.typing = is_text.then_some(index);
        self.editor_slide_changed(true);
        self.show_editor_selection();
        self.show_editor_toolbar();
    }

    /// "+ Add Element" → Image…: a picture is chosen, converted on another
    /// thread (a large photo takes a moment), stored, and put in the middle
    /// of the slide (ADR-0023).
    /// Add Element → Video: chooses a video to add to the slide (ADR-0037).
    fn editor_add_video(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Add a video")
            .add_filter("Videos", media::VIDEO_EXTENSIONS)
            .pick_file()
        else {
            return;
        };
        self.editor_add_videos(vec![path]);
    }

    /// Adds video files to the slide being edited (Add Element → Video, or
    /// videos dropped on the window in the Edit tab): each is copied and put
    /// on the slide, then converted in the background (ADR-0039).
    pub(in crate::controller) fn editor_add_videos(&mut self, paths: Vec<std::path::PathBuf>) {
        self.end_typing();
        let Some(place) = self.editor_place() else {
            return;
        };
        self.add_videos(
            paths,
            super::show_drops::MediaTarget::Editor(place),
            model::MediaKind::Video,
        );
    }

    /// Add Element → Audio: chooses a sound to add to the slide (ADR-0055).
    fn editor_add_sound(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Add a sound")
            .add_filter("Sounds", media::AUDIO_EXTENSIONS)
            .pick_file()
        else {
            return;
        };
        self.editor_add_sounds(vec![path]);
    }

    /// Adds sound files to the slide being edited (Add Element → Audio, or
    /// sounds dropped on the window in the Edit tab), as videos are added
    /// (ADR-0055): each is copied and put on the slide as an icon, then
    /// converted to AAC in the background.
    pub(in crate::controller) fn editor_add_sounds(&mut self, paths: Vec<std::path::PathBuf>) {
        self.end_typing();
        let Some(place) = self.editor_place() else {
            return;
        };
        self.add_videos(
            paths,
            super::show_drops::MediaTarget::Editor(place),
            model::MediaKind::Audio,
        );
    }

    /// Where a video being added will go: the slide being edited, in what
    /// is being edited now.
    pub(super) fn editor_place(&self) -> Option<EditorPlace> {
        Some(EditorPlace {
            overlays: self.editor.overlays_mode,
            source: self.editor.source,
            design: if self.editor.overlays_mode {
                self.design_place()
            } else {
                None
            },
            slide: self.editor.slide?,
        })
    }

    /// Puts a converted video on the slide it was added to (`place`), if
    /// that deck (or design) is still the one being edited, even if another
    /// of its slides is shown now. Returns false if it couldn't be placed.
    pub(super) fn editor_put_video(
        &mut self,
        place: &EditorPlace,
        video: &model::StoredMedia,
    ) -> bool {
        let Some(here) = self.editor_place() else {
            return false;
        };
        if (here.overlays, here.source, here.design) != (place.overlays, place.source, place.design)
        {
            return false;
        }
        let shown = self.editor.slide;
        // The slide it was added to, briefly, so it is saved like any
        // change to it.
        self.editor.slide = Some(place.slide);
        let size = self.editor_slide_size();
        let element = match video.kind {
            model::MediaKind::Video => Element::Video(model::VideoBox::new_on(
                size,
                video.id.clone(),
                video.width,
                video.height,
            )),
            model::MediaKind::Audio => {
                Element::Audio(model::AudioBox::new_on(size, video.id.clone()))
            }
        };
        let Some(slide) = self.editor_slide_mut() else {
            self.editor.slide = shown;
            return false;
        };
        slide.elements.push(element);
        let index = slide.elements.len() - 1;
        self.editor_slide_changed(true);
        self.editor.slide = shown;
        if shown == Some(place.slide) {
            self.editor.selected = vec![index];
            self.show_editor_selection();
            self.show_editor_toolbar();
        } else {
            self.editor_refresh();
        }
        true
    }

    /// Changes the video or sound `element` of the slide at `place` with
    /// `change` (the Playback window's Done, ADR-0042, ADR-0044, ADR-0055),
    /// if that slide is still being edited and the element still plays
    /// `media`. Returns false if it couldn't be found.
    pub(super) fn editor_change_media(
        &mut self,
        place: &EditorPlace,
        element: usize,
        media: &model::MediaId,
        change: impl FnOnce(&mut Element),
    ) -> bool {
        let Some(here) = self.editor_place() else {
            return false;
        };
        if (here.overlays, here.source, here.design) != (place.overlays, place.source, place.design)
        {
            return false;
        }
        let shown = self.editor.slide;
        // The slide it is on, briefly, so it is saved like any change to
        // it.
        self.editor.slide = Some(place.slide);
        let mut found = false;
        let mut changed = false;
        if let Some(slide) = self.editor_slide_mut()
            && let Some(found_element) = slide.elements.get_mut(element)
            && found_element.media() == Some(media)
        {
            found = true;
            let before = found_element.clone();
            change(found_element);
            changed = *found_element != before;
        }
        if changed {
            self.editor_slide_changed(true);
        }
        self.editor.slide = shown;
        found
    }

    fn editor_add_image(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Add a picture")
            .add_filter("Pictures", media::EXTENSIONS)
            .pick_file()
        else {
            return;
        };
        self.editor_add_pictures(vec![path]);
    }

    /// Adds picture files to the slide being edited (Add Element → Image…,
    /// or pictures dropped on the window in the Edit tab), each converted
    /// on another thread.
    pub(in crate::controller) fn editor_add_pictures(&mut self, paths: Vec<std::path::PathBuf>) {
        self.end_typing();
        let slide = self.editor.slide;
        for path in paths {
            let spawned = std::thread::Builder::new()
                .name("add-picture".into())
                .spawn(move || {
                    let result = media::import_file(&path);
                    let _ = slint::invoke_from_event_loop(move || {
                        crate::with_controller(|controller| {
                            controller.editor_image_ready(slide, result);
                        });
                    });
                });
            if let Err(error) = spawned {
                tracing::error!(%error, "couldn't start converting a picture");
            }
        }
    }

    /// A picture chosen with Add Element is converted: stores it and adds
    /// it to the slide it was added to (if that is still being edited).
    fn editor_image_ready(
        &mut self,
        slide: Option<usize>,
        result: Result<model::StoredImage, media::MediaError>,
    ) {
        let image = match result {
            Ok(image) => image,
            Err(error) => {
                super::show_error("Couldn't add the picture", &error.to_string());
                return;
            }
        };
        if self.editor.slide != slide {
            return;
        }
        self.store_images(std::slice::from_ref(&image));
        let size = self.editor_slide_size();
        let element = Element::Image(model::ImageBox::new_on(
            size,
            image.id,
            image.width,
            image.height,
        ));
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        slide.elements.push(element);
        let index = slide.elements.len() - 1;
        self.editor.selected = vec![index];
        self.editor_slide_changed(true);
        self.show_editor_selection();
        self.show_editor_toolbar();
    }

    /// "Delete", or Delete/Backspace with elements selected.
    pub fn editor_delete_element(&mut self) {
        if self.editor.selected.is_empty() {
            return;
        }
        self.editor.typing = None;
        let selected = std::mem::take(&mut self.editor.selected);
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        for index in selected.into_iter().rev() {
            if index < slide.elements.len() {
                slide.elements.remove(index);
            }
        }
        self.editor.elements.set_vec(Vec::new());
        self.editor.fitted.clear();
        self.editor_slide_changed(true);
        self.show_editor_selection();
        self.show_editor_toolbar();
    }

    /// The layer buttons: moves the selected elements up or down the order
    /// (later elements are drawn on top), keeping their order among
    /// themselves.
    pub fn editor_reorder(&mut self, reorder: Reorder) {
        if self.editor.selected.is_empty() {
            return;
        }
        self.end_typing();
        let selected = self.editor.selected.clone();
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        let new_selection = reorder_elements(&mut slide.elements, &selected, reorder);
        if new_selection == selected {
            return;
        }
        self.editor.selected = new_selection;
        // The rows change places: rebuild them.
        self.editor.elements.set_vec(Vec::new());
        self.editor.fitted.clear();
        self.editor_slide_changed(true);
        self.show_editor_selection();
    }

    /// Whether element `index` of the edited slide is hidden (ADR-0063).
    fn element_hidden(&self, index: usize) -> bool {
        self.editor_slide()
            .and_then(|slide| slide.elements.get(index))
            .is_some_and(Element::hidden)
    }

    /// The eye of element `index` in the element list was clicked
    /// (ADR-0063): it is hidden (drawn nowhere, never played, and taken out
    /// of the selection) or shown again. Saved, so it can be undone.
    pub fn editor_toggle_hidden(&mut self, index: usize) {
        if self.editor.typing == Some(index) {
            self.end_typing();
        }
        let Some(element) = self.editor_element_mut(index) else {
            return;
        };
        let hidden = !element.hidden();
        element.set_hidden(hidden);
        if hidden {
            self.editor.selected.retain(|selected| *selected != index);
        }
        self.editor_slide_changed(true);
        self.show_editor_selection();
        self.show_editor_toolbar();
    }

    /// An element of the list was dragged to another place (ADR-0062):
    /// element `from` goes to `to` (both counted back to front), in front
    /// of or behind the others, and is selected.
    pub fn editor_move_layer(&mut self, from: usize, to: usize) {
        self.end_typing();
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        if from >= slide.elements.len() || from == to {
            return;
        }
        let to = to.min(slide.elements.len() - 1);
        let element = slide.elements.remove(from);
        slide.elements.insert(to, element);
        self.editor.selected = vec![to];
        // The rows change places: rebuild them.
        self.editor.elements.set_vec(Vec::new());
        self.editor.fitted.clear();
        self.editor_slide_changed(true);
        self.show_editor_selection();
        self.show_editor_toolbar();
    }

    /// Typing in the font search box.
    pub fn editor_search_fonts(&mut self, query: &str) {
        query.trim().clone_into(&mut self.editor.font_query);
        self.show_editor_fonts();
    }

    /// A font was chosen. A weight the new font doesn't have becomes the
    /// nearest one it does, so the text never falls back to another font.
    pub fn editor_set_font(&mut self, family: &str) {
        let weights = self.font_weights(family);
        let nearest = |weight: u16| {
            weights.as_ref().map_or(weight, |weights| {
                slide_render::nearest_weight(weights, weight)
            })
        };
        self.change_text(
            |text_box| {
                let style = &mut text_box.style;
                family.clone_into(&mut style.font_family);
                style.weight = nearest(style.weight);
                // Without a selection, the font of the whole box.
                text_box.clear_spans(|span| {
                    span.font_family = None;
                    span.weight = None;
                });
            },
            |span, style| {
                span.font_family = Some(family.to_string());
                span.weight = Some(nearest(span.weight.unwrap_or(style.weight)));
            },
        );
    }

    /// A font size was chosen: for the selected characters while typing
    /// with text selected, otherwise for the whole of every selected box
    /// (every part the same size, like the toolbar's other settings).
    pub fn editor_set_font_size(&mut self, size: i32) {
        let size = size.clamp(1, 10_000) as u32;
        self.change_text(
            |text_box| {
                text_box.style.font_size = size;
                text_box.clear_spans(|span| span.font_size = None);
            },
            |span, _| span.font_size = Some(size),
        );
    }

    /// Typing into the size field began: the size goes to the text
    /// selected now, even if the selection is gone by the time the field
    /// is left (a click on the slide ends typing first).
    pub fn editor_font_size_typing(&mut self) {
        self.editor.size_target = Some(match self.text_selection() {
            Some((index, range)) => SizeTarget::Text(index, range),
            None => SizeTarget::Boxes(self.editor.selected.clone()),
        });
    }

    /// The size field was left or Enter was pressed in it. Anything that
    /// isn't a size puts the field back.
    pub fn editor_set_font_size_text(&mut self, text: &str) {
        let target = self.editor.size_target.take();
        let size = match text.trim().parse::<i32>() {
            Ok(size) if size > 0 => size.clamp(1, 10_000) as u32,
            _ => {
                self.show_editor_toolbar();
                return;
            }
        };
        match target {
            // Selected text when typing began (it may be gone now).
            Some(SizeTarget::Text(index, range)) => {
                if let Some(Element::Text(text_box)) = self.editor_element_mut(index) {
                    text_box.style_range(range, |span, _| span.font_size = Some(size));
                    self.editor_slide_changed(true);
                }
                self.show_editor_toolbar();
            }
            // No text was selected: the whole of the boxes selected then.
            Some(SizeTarget::Boxes(indices)) => self.change_text_boxes_at(&indices, |text_box| {
                text_box.style.font_size = size;
                text_box.clear_spans(|span| span.font_size = None);
            }),
            None => self.editor_set_font_size(size as i32),
        }
    }

    /// The size field's − (−1) or + (+1). Nothing while the sizes differ.
    pub fn editor_step_font_size(&mut self, step: i32) {
        let size = self.ui.upgrade().and_then(|ui| {
            ui.global::<Editor>()
                .get_font_size_text()
                .trim()
                .parse::<i32>()
                .ok()
        });
        if let Some(size) = size {
            self.editor_set_font_size((size + step).max(1));
        }
    }

    /// "Autosize" was ticked or unticked. Turning it off keeps the size it
    /// had chosen, so the text doesn't jump.
    pub fn editor_set_autosize(&mut self, on: bool) {
        let fitted = self.editor.fitted.clone();
        let selected = self.editor.selected.clone();
        if let Some(slide) = self.editor_slide_mut() {
            for index in selected {
                if let Some(Element::Text(text_box)) = slide.elements.get_mut(index) {
                    if text_box.style.autosize
                        && !on
                        && let Some(size) = fitted.get(index).copied().filter(|size| *size > 0)
                    {
                        text_box.style.font_size = size;
                    }
                    text_box.style.autosize = on;
                }
            }
        }
        self.editor_slide_changed(true);
        self.show_editor_toolbar();
    }

    /// Autosize's Min (`side` 0) or Max (1) field was left or Enter was
    /// pressed in it (ADR-0028). Empty means no limit; anything else that
    /// isn't a size puts the field back.
    pub fn editor_set_autosize_limit_text(&mut self, side: i32, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            self.set_autosize_limit(side, |_, _| None);
            return;
        }
        match text.parse::<u32>() {
            Ok(size) if size > 0 => self.set_autosize_limit(side, |_, _| Some(size)),
            _ => self.show_editor_toolbar(),
        }
    }

    /// The Min or Max field's arrows: from the box's limit, or from the
    /// size it is drawn at when it has none.
    pub fn editor_step_autosize_limit(&mut self, side: i32, step: i32) {
        self.set_autosize_limit(side, |limit, fitted| {
            let from = limit.unwrap_or(fitted).max(1) as i32;
            Some((from + step).max(1) as u32)
        });
    }

    /// Sets every selected text box's Min or Max to `limit(current,
    /// fitted size)`.
    fn set_autosize_limit(&mut self, side: i32, limit: impl Fn(Option<u32>, u32) -> Option<u32>) {
        let fitted = self.editor.fitted.clone();
        let selected = self.editor.selected.clone();
        if let Some(slide) = self.editor_slide_mut() {
            for index in selected {
                if let Some(Element::Text(text_box)) = slide.elements.get_mut(index) {
                    let size = fitted
                        .get(index)
                        .copied()
                        .unwrap_or(text_box.style.font_size);
                    let style = &mut text_box.style;
                    if side == 0 {
                        style.autosize_min = limit(style.autosize_min, size);
                    } else {
                        style.autosize_max = limit(style.autosize_max, size);
                    }
                }
            }
        }
        self.editor_slide_changed(true);
        self.show_editor_toolbar();
    }

    /// A weight was chosen (100–900).
    pub fn editor_set_weight(&mut self, weight: i32) {
        let weight = weight.clamp(100, 900) as u16;
        self.change_text(
            |text_box| {
                text_box.style.weight = weight;
                text_box.clear_spans(|span| span.weight = None);
            },
            |span, _| span.weight = Some(weight),
        );
    }

    /// The I button.
    pub fn editor_set_italic(&mut self, on: bool) {
        self.change_text(
            |text_box| {
                text_box.style.italic = on;
                text_box.clear_spans(|span| span.italic = None);
            },
            |span, _| span.italic = Some(on),
        );
    }

    /// The U button.
    pub fn editor_set_underline(&mut self, on: bool) {
        self.change_text(
            |text_box| {
                text_box.style.underline = on;
                text_box.clear_spans(|span| span.underline = None);
            },
            |span, _| span.underline = Some(on),
        );
    }

    /// The S button.
    pub fn editor_set_strikethrough(&mut self, on: bool) {
        self.change_text(
            |text_box| {
                text_box.style.strikethrough = on;
                text_box.clear_spans(|span| span.strikethrough = None);
            },
            |span, _| span.strikethrough = Some(on),
        );
    }

    /// The "All caps" checkbox.
    pub fn editor_set_all_caps(&mut self, on: bool) {
        self.change_text_style(|style| style.all_caps = on);
    }

    /// Left (0), center (1), right (2) or justify (3).
    pub fn editor_set_alignment(&mut self, alignment: i32) {
        let alignment = match alignment {
            0 => TextAlignment::Left,
            2 => TextAlignment::Right,
            3 => TextAlignment::Justify,
            _ => TextAlignment::Center,
        };
        self.change_text_style(|style| style.alignment = alignment);
    }

    /// Top (0), middle (1) or bottom (2) of the box.
    pub fn editor_set_vertical_alignment(&mut self, alignment: i32) {
        let alignment = match alignment {
            0 => VerticalAlignment::Top,
            2 => VerticalAlignment::Bottom,
            _ => VerticalAlignment::Middle,
        };
        self.change_text_style(|style| style.vertical_alignment = alignment);
    }

    /// A color picked on the color wheel.
    pub fn editor_set_color(&mut self, target: ColorTarget, color: slint::Color) {
        let color = Color::rgba(color.red(), color.green(), color.blue(), color.alpha());
        self.apply_color(target, color);
    }

    /// The hex box of a color field changed. Applied once it is a whole
    /// color (`#RRGGBB` or `#RRGGBBAA`); anything else waits for more
    /// typing.
    pub fn editor_set_color_hex(&mut self, target: ColorTarget, hex: &str) {
        if let Some(color) = Color::from_hex(hex) {
            self.apply_color(target, color);
        }
    }

    fn apply_color(&mut self, target: ColorTarget, color: Color) {
        match target {
            ColorTarget::Text => self.change_text(
                |text_box| {
                    text_box.style.color = color;
                    text_box.clear_spans(|span| span.color = None);
                },
                |span, _| span.color = Some(color),
            ),
            ColorTarget::Fill => self.change_outline(|outline| outline.fill = color),
            ColorTarget::Stroke => self.change_outline(|outline| outline.stroke_color = color),
        }
    }

    /// The outline width field changed.
    pub fn editor_set_stroke_width(&mut self, width: i32) {
        let width = width.clamp(0, 10_000) as u32;
        self.change_outline(|outline| outline.stroke_width = width);
    }

    /// Solid (0), dashed (1) or dotted (2).
    pub fn editor_set_stroke_style(&mut self, style: i32) {
        let style = match style {
            1 => StrokeStyle::Dashed,
            2 => StrokeStyle::Dotted,
            _ => StrokeStyle::Solid,
        };
        self.change_outline(|outline| outline.stroke_style = style);
    }

    /// The corner radius field changed.
    pub fn editor_set_corner_radius(&mut self, radius: i32) {
        let radius = radius.clamp(0, 10_000) as u32;
        self.change_outline(|outline| outline.corner_radius = radius);
    }

    /// A picture's or rectangle's width (`side` 0) or height (1) was typed
    /// (applied on Enter or when the field is left). Anything that isn't a
    /// size puts the field back.
    pub fn editor_set_element_size_text(&mut self, side: i32, text: &str) {
        match text.trim().parse::<i32>() {
            Ok(size) if size > 0 => self.set_element_size(side, |_| size),
            _ => self.show_editor_toolbar(),
        }
    }

    /// A size field's arrows: one slide pixel smaller or larger.
    pub fn editor_step_element_size(&mut self, side: i32, step: i32) {
        self.set_element_size(side, |current| (current + step).max(1));
    }

    /// Sets the width (`side` 0) or height (1) of every selected picture,
    /// rectangle and circle to `size(current)`. With the lock on, the
    /// other side follows, so each keeps its shape. The top-left corner
    /// stays put.
    fn set_element_size(&mut self, side: i32, size: impl Fn(i32) -> i32) {
        let locked = self.size_locked();
        let selected = self.editor.selected.clone();
        let mut shape_sizes = std::mem::take(&mut self.editor.shape_sizes);
        let Some(slide) = self.editor_slide_mut() else {
            self.editor.shape_sizes = shape_sizes;
            return;
        };
        let mut changed = false;
        for index in selected {
            let Some(element) = slide.elements.get_mut(index) else {
                continue;
            };
            if matches!(element, Element::Text(_)) {
                continue;
            }
            let frame = element.frame_mut();
            let current = (frame.width, frame.height);
            // Resized some other way since (or never set here): the lock
            // takes the shape it has now.
            let shape = shape_sizes
                .get(&index)
                .filter(|known| known.last == current)
                .map_or(current, |known| known.shape);
            let (width, height) = resized(current, shape, side, &size, locked);
            shape_sizes.insert(
                index,
                ShapeSize {
                    shape: if locked { shape } else { (width, height) },
                    last: (width, height),
                },
            );
            if (width, height) != current {
                (frame.width, frame.height) = (width, height);
                changed = true;
            }
        }
        self.editor.shape_sizes = shape_sizes;
        if changed {
            self.editor_slide_changed(true);
        }
        self.show_editor_toolbar();
    }

    /// Shows the Size section and its Width and Height for the selection:
    /// only for pictures and shapes (text boxes size themselves on the
    /// slide). Also called on every step of a resize, so the fields follow
    /// the mouse; it only reads the selected frames.
    fn show_size_fields(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let editor = ui.global::<Editor>();
        let selected = self.selected_elements();
        let shapes: Vec<model::Frame> = selected
            .iter()
            .filter_map(|(_, element)| match element {
                Element::Text(_) => None,
                _ => Some(*element.frame()),
            })
            .collect();
        let size_shown = !selected.is_empty() && shapes.len() == selected.len();
        editor.set_size_shown(size_shown);
        // The Angle field (ADR-0060): every selected element but sounds.
        let turnable: Vec<i32> = selected
            .iter()
            .filter(|(_, element)| !element.is_icon())
            .map(|(_, element)| element.frame().rotation)
            .collect();
        editor.set_rotation_shown(!turnable.is_empty());
        editor.set_rotation_text(
            common(turnable.iter().copied())
                .map(|degrees| degrees.to_string())
                .unwrap_or_default()
                .into(),
        );
        if size_shown {
            // Empty shows the field's "Multiple" hint.
            let text = |size: Option<u32>| size.map(|size| size.to_string()).unwrap_or_default();
            editor.set_element_width_text(
                text(common(shapes.iter().map(|frame| frame.width))).into(),
            );
            editor.set_element_height_text(
                text(common(shapes.iter().map(|frame| frame.height))).into(),
            );
        }
    }

    /// True while the Size section's lock is on (it is on by default).
    fn size_locked(&self) -> bool {
        self.ui
            .upgrade()
            .is_none_or(|ui| ui.global::<Editor>().get_size_locked())
    }

    /// The VIDEO section's Brightness slider was let go (ADR-0041): every
    /// selected video plays at `brightness` percent (50 as recorded).
    pub fn editor_set_video_brightness(&mut self, brightness: i32) {
        let brightness = brightness.clamp(0, 100) as u32;
        let selected = self.editor.selected.clone();
        let mut changed = false;
        if let Some(slide) = self.editor_slide_mut() {
            for index in selected {
                if let Some(Element::Video(video)) = slide.elements.get_mut(index)
                    && video.brightness != brightness
                {
                    video.brightness = brightness;
                    changed = true;
                }
            }
        }
        if changed {
            self.editor_slide_changed(true);
        }
        self.show_editor_toolbar();
    }

    /// A screen's Config section → Text (ADR-0035): 0 the box's own text,
    /// 1 the current slide's, 2 the previous slide's, 3 the next slide's.
    /// A box showing a slide's text says which in the editor and can't be
    /// typed into.
    pub fn editor_set_text_source(&mut self, choice: i32) {
        let [index] = self.editor.selected[..] else {
            return;
        };
        let source = match choice {
            1 => Some(model::TextSource::CurrentSlide),
            2 => Some(model::TextSource::PreviousSlide),
            3 => Some(model::TextSource::NextSlide),
            _ => None,
        };
        self.end_typing();
        if let Some(Element::Text(text_box)) = self.editor_element_mut(index) {
            if text_box.text_source == source {
                return;
            }
            text_box.text_source = source;
            if let Some(source) = source {
                text_box.text = source.placeholder().to_string();
                text_box.spans.clear();
            }
            self.editor_slide_changed(true);
        }
        self.show_editor_toolbar();
    }

    /// A screen's Config section → Class (ADR-0035): the selected element's
    /// class name, for macros. Spaces around it are dropped.
    pub fn editor_set_element_class(&mut self, class: &str) {
        let [index] = self.editor.selected[..] else {
            return;
        };
        let class = class.trim().to_string();
        if let Some(element) = self.editor_element_mut(index)
            && element.class() != class
        {
            element.set_class(class);
            self.editor_slide_changed(true);
        }
        self.show_editor_toolbar();
    }

    /// The Config section's checkbox (ADR-0026): the selected text box
    /// receives imported text, or no longer does. Only one box of a theme
    /// can: turning it on turns it off on the others.
    pub fn editor_set_import_box(&mut self, on: bool) {
        let [index] = self.editor.selected[..] else {
            return;
        };
        self.end_typing();
        let lines = super::deck_defaults::DEFAULT_LINES_PER_SLIDE as u32;
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        for (position, element) in slide.elements.iter_mut().enumerate() {
            if let Element::Text(text_box) = element {
                match (position == index, on) {
                    (true, true) => {
                        let lines = text_box.import_lines.unwrap_or(lines);
                        text_box.set_import_lines(Some(lines));
                    }
                    _ if text_box.import_lines.is_some() => text_box.set_import_lines(None),
                    _ => {}
                }
            }
        }
        self.editor_slide_changed(true);
        self.show_editor_toolbar();
    }

    /// The Config section's Lines field was left or Enter was pressed in
    /// it. Anything that isn't 1 to 8 puts the field back.
    pub fn editor_set_import_lines_text(&mut self, text: &str) {
        match parse_count(text) {
            Some(lines) => self.set_import_lines(|_| lines),
            None => self.show_editor_toolbar(),
        }
    }

    /// The Lines field's arrows.
    pub fn editor_step_import_lines(&mut self, step: i32) {
        self.set_import_lines(|lines| lines + step);
    }

    fn set_import_lines(&mut self, lines: impl Fn(i32) -> i32) {
        let [index] = self.editor.selected[..] else {
            return;
        };
        if let Some(Element::Text(text_box)) = self.editor_element_mut(index)
            && let Some(current) = text_box.import_lines
        {
            let new = lines(current as i32)
                .clamp(1, super::deck_defaults::MAX_LINES_PER_SLIDE as i32)
                as u32;
            if new != current {
                text_box.set_import_lines(Some(new));
                self.editor_slide_changed(true);
            }
        }
        self.show_editor_toolbar();
    }

    /// The outline width field was left or Enter was pressed in it.
    /// Anything that isn't a width puts the field back.
    pub fn editor_set_stroke_width_text(&mut self, text: &str) {
        match parse_count(text) {
            Some(width) => self.editor_set_stroke_width(width),
            None => self.show_editor_toolbar(),
        }
    }

    /// The outline width field's arrows. Nothing while the widths differ.
    pub fn editor_step_stroke_width(&mut self, step: i32) {
        let width = self
            .ui
            .upgrade()
            .and_then(|ui| parse_count(&ui.global::<Editor>().get_stroke_width_text()));
        if let Some(width) = width {
            self.editor_set_stroke_width((width + step).max(0));
        }
    }

    /// The corner radius field was left or Enter was pressed in it.
    pub fn editor_set_corner_radius_text(&mut self, text: &str) {
        match parse_count(text) {
            Some(radius) => self.editor_set_corner_radius(radius),
            None => self.show_editor_toolbar(),
        }
    }

    /// The corner radius field's arrows. Nothing while the radii differ.
    pub fn editor_step_corner_radius(&mut self, step: i32) {
        let radius = self
            .ui
            .upgrade()
            .and_then(|ui| parse_count(&ui.global::<Editor>().get_corner_radius_text()));
        if let Some(radius) = radius {
            self.editor_set_corner_radius((radius + step).max(0));
        }
    }

    /// The Deck tab's slide size ([`SlideSize::PRESETS`] index): the
    /// edited deck's slides are scaled to it.
    pub fn editor_set_slide_size(&mut self, preset: usize) {
        let Some((_, size)) = SlideSize::PRESETS.get(preset).copied() else {
            return;
        };
        self.end_typing();
        let Some((slides, slide_size, _)) = self.editor_deck_mut() else {
            return;
        };
        let from = *slide_size;
        if from == size {
            return;
        }
        tracing::info!(
            width = size.width,
            height = size.height,
            "changed a deck's slide size"
        );
        *slides = slides
            .iter()
            .map(|slide| slide.scaled(from, size))
            .collect();
        *slide_size = size;
        self.save_edits();
        // Every thumbnail of the deck changes; this also refreshes the
        // editor.
        self.show_grid();
        if self.viewing.is_none() {
            self.show_preview();
        }
    }

    /// Seconds were typed into the Deck tab's fade time. Anything that
    /// isn't a number puts the field back.
    pub fn editor_set_deck_fade(&mut self, text: &str) {
        let Some(fade_ms) = super::deck_defaults::parse_seconds(text) else {
            self.show_editor_deck();
            return;
        };
        let Some((_, _, fade)) = self.editor_deck_mut() else {
            return;
        };
        if *fade != Some(fade_ms) {
            *fade = Some(fade_ms);
            self.save_edits();
        }
        self.show_editor_deck();
    }

    /// The fade field's arrows: a tenth of a second down (-1) or up (1),
    /// between 0 and the longest fade.
    pub fn editor_step_deck_fade(&mut self, step: i32) {
        let current = match (&self.viewing, self.editor_deck_index()) {
            (Some((_, deck)), _) => deck.fade_ms,
            (None, Some(item)) => self.presentation.items[item].fade_ms,
            (None, None) => return,
        }
        .unwrap_or(model::DEFAULT_FADE_MS);
        let fade = stepped_fade(current, step);
        self.editor_set_deck_fade(&super::deck_defaults::format_seconds(fade));
    }

    /// A song detail was typed into the Deck tab: 0 author, 1 copyright,
    /// 2 CCLI number (anything that isn't a number clears it).
    pub fn editor_set_deck_info(&mut self, field: i32, text: &str) {
        let text = text.trim();
        let Some(info) = self.editor_deck_info_mut() else {
            return;
        };
        let mut changed = info.clone();
        match field {
            0 => changed.author = text.to_string(),
            1 => changed.copyright = text.to_string(),
            2 => changed.ccli_number = text.parse().ok().filter(|number| *number > 0),
            _ => return,
        }
        if *info != changed {
            *info = changed;
            self.save_edits();
        }
        self.show_editor_deck();
    }

    /// The edited deck's song details, to change them.
    fn editor_deck_info_mut(&mut self) -> Option<&mut model::DeckInfo> {
        let item = self.editor_deck_index();
        match &mut self.viewing {
            Some((_, deck)) => Some(&mut deck.info),
            None => Some(&mut self.presentation.items.get_mut(item?)?.info),
        }
    }

    // ---------------------------------------------------------------------
    // Drawing finished
    // ---------------------------------------------------------------------

    /// The editor's slide image was drawn.
    pub(super) fn editor_drawn(&mut self, serial: u64, drawn: Drawn) {
        if serial != self.editor.serial {
            return;
        }
        self.editor.fitted = drawn.fitted_sizes;
        if let Some(ui) = self.ui.upgrade() {
            let editor = ui.global::<Editor>();
            editor.set_image(to_slint_image(&drawn.image));
            editor.set_has_image(true);
        }
        self.drop_sprites_after_drag();
        if let Some((index, geometry)) = drawn.geometry
            && Some(index) == self.editor.typing
        {
            self.editor.geometry = Some(geometry);
            self.show_caret();
            // A press that came before the text was drawn.
            self.select_pressed();
        }
        // The text field types at the fitted size, and with Autosize the
        // size field shows it.
        self.show_editor_elements();
        if self.selected_elements().iter().any(
            |(_, element)| matches!(element, Element::Text(text_box) if text_box.style.autosize),
        ) {
            self.show_editor_toolbar();
        }
    }

    // ---------------------------------------------------------------------
    // Keeping the editor up to date
    // ---------------------------------------------------------------------

    /// What is being edited may have changed (the grid was rebuilt): checks
    /// the slide and selection still exist and shows everything again.
    pub(super) fn editor_refresh(&mut self) {
        if self.editor.overlays_mode {
            self.editor.slide = self.current_design().map(|_| 0);
            self.editor_show_all(self.design_title());
            return;
        }
        let source = self.viewing.as_ref().map(|(id, _)| *id);
        if source != self.editor.source {
            self.editor.source = source;
            self.editor.slide = None;
            self.editor.selected.clear();
            self.editor.typing = None;
        }
        let count: usize = self.shown_items.iter().map(|item| item.slides.len()).sum();
        self.editor.slide = match (count, self.editor.slide) {
            (0, _) => None,
            (_, None) => Some(0),
            (_, Some(slide)) => Some(slide.min(count - 1)),
        };
        let title = match &self.viewing {
            Some((_, deck)) => format!(
                "Library deck: {}. Changes are saved to the library.",
                deck.title
            ),
            None => format!("Presentation: {}", self.file_display_name()),
        };
        self.editor_show_all(title);
    }

    /// Checks the selection still exists and shows everything again, with
    /// `title` saying what is being edited.
    fn editor_show_all(&mut self, title: String) {
        let element_count = self.editor_slide().map_or(0, |slide| slide.elements.len());
        self.editor.selected.retain(|index| *index < element_count);
        self.editor.typing = self.editor.typing.filter(|index| *index < element_count);

        let size = self.editor_slide_size();
        if let Some(ui) = self.ui.upgrade() {
            let editor = ui.global::<Editor>();
            editor.set_title(title.into());
            editor.set_slide_width(size.width as i32);
            editor.set_slide_height(size.height as i32);
            editor.set_current_slide(self.editor.slide.map_or(-1, |slide| slide as i32));
            if self.editor.slide.is_none() {
                editor.set_has_image(false);
            }
        }
        self.editor.fitted.clear();
        self.show_editor_deck();
        self.show_editor_label();
        self.show_editor_selection();
        self.show_editor_elements();
        self.show_editor_toolbar();
        self.request_editor_image();
    }

    /// The edited slide changed. Redraws it and, with `commit`, saves the
    /// change and updates its thumbnail.
    fn editor_slide_changed(&mut self, commit: bool) {
        self.show_editor_elements();
        // While dragging, the slide behind the dragged elements doesn't
        // change: the window moves their sprites.
        if self.editor.drag.is_some() && !commit {
            return;
        }
        self.request_editor_image();
        if commit {
            self.save_edits();
            self.update_edited_thumbnail();
        }
    }

    /// Saves what is being edited (and records it for undo): a library
    /// deck to the database; the presentation is marked unsaved and sent to
    /// the output engine.
    fn save_edits(&mut self) {
        if self.editor.overlays_mode {
            self.save_design();
            return;
        }
        match &self.viewing {
            Some(_) => self.save_viewed_deck(),
            None => {
                self.mark_presentation_edited();
                self.send_presentation(true);
                self.show_title();
            }
        }
    }

    /// Ends typing (saving what was typed), for actions that change the
    /// slide list or undo.
    pub(super) fn editor_end_typing(&mut self) {
        self.end_typing();
        self.show_editor_selection();
    }

    /// Makes slide `index` the editor's slide, without redrawing (the
    /// caller rebuilds the grid, which refreshes the editor).
    pub(super) fn editor_select_slide_quietly(&mut self, index: Option<usize>) {
        if index.is_some() {
            self.editor.slide = index;
            self.editor.selected.clear();
        }
    }

    /// The editor's slide number.
    pub(super) fn editor_current_slide(&self) -> Option<usize> {
        self.editor.slide
    }

    /// Copies of the selected elements, back to front.
    pub(super) fn editor_selected_elements(&self) -> Vec<Element> {
        self.selected_elements()
            .into_iter()
            .map(|(_, element)| element.clone())
            .collect()
    }

    /// Adds copies of `elements` to the editor's slide, moved a little so
    /// they don't hide on top of the originals, and selects them.
    pub(super) fn paste_elements(&mut self, elements: Vec<Element>) {
        if elements.is_empty() {
            return;
        }
        self.end_typing();
        let theme = self.editing_theme();
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        // Only a theme has an import box, and only one (ADR-0026): pasted
        // boxes stop being one unless the theme has none yet.
        let free = theme && !has_import_box(&slide.elements);
        let first = slide.elements.len();
        let copies = elements.iter().map(super::slides::offset_copy);
        slide.elements.extend(with_one_import_box(copies, free));
        let count = slide.elements.len();
        self.editor.selected = (first..count).collect();
        self.editor_slide_changed(true);
        self.show_editor_selection();
        self.show_editor_toolbar();
    }

    /// Copies the edited slide into the grid and asks for its thumbnail
    /// (and the output preview, if it's live).
    fn update_edited_thumbnail(&mut self) {
        // A prop's or theme's thumbnail is redrawn when it is saved.
        if self.editor.overlays_mode {
            return;
        }
        let Some(index) = self.editor.slide else {
            return;
        };
        let Some(slide) = self.editor_slide().cloned() else {
            return;
        };
        let size = self.editor_slide_size();
        let mut remaining = index;
        for item in &mut self.shown_items {
            if remaining < item.slides.len() {
                item.slides[remaining] = slide.clone();
                break;
            }
            remaining -= item.slides.len();
        }
        // The Reflow tab shows the new text too.
        self.show_reflow();
        if let Some((model, row)) = self.locate(index)
            && let Some(mut data) = model.row_data(row)
        {
            data.text = slide.text().into();
            model.set_row_data(row, data);
        }
        self.previews.request(previews::Job {
            purpose: Purpose::Thumbnail {
                version: self.version,
                index,
            },
            slide,
            slide_size: size,
            caret_box: None,
            width: THUMBNAIL_SIZE.0,
            height: THUMBNAIL_SIZE.1,
        });
        if self.viewing.is_none() && self.live.visible_slide() == Some(index) {
            self.show_preview();
        }
    }

    fn request_editor_image(&mut self) {
        let (width, height) = self.editor.canvas;
        if width == 0 || height == 0 {
            return;
        }
        let Some(slide) = self.editor_slide().map(|slide| self.slide_to_draw(slide)) else {
            return;
        };
        self.editor.serial += 1;
        self.previews.request(previews::Job {
            purpose: Purpose::Editor {
                serial: self.editor.serial,
            },
            slide,
            slide_size: self.editor_slide_size(),
            caret_box: self.editor.typing,
            width,
            height,
        });
    }

    /// Ends typing, saving what was typed.
    fn end_typing(&mut self) {
        if self.editor.typing.take().is_some() {
            self.editor.geometry = None;
            self.editor.last_press = None;
            self.show_caret();
            self.editor_slide_changed(true);
        }
    }

    /// Changes the style of every selected text box and saves at once.
    fn change_text_style(&mut self, change: impl Fn(&mut TextStyle)) {
        self.change_text_boxes(|text_box| change(&mut text_box.style));
    }

    /// Changes a text setting: for the selected characters while typing
    /// with text selected (`part`, ADR-0018), otherwise for the whole of
    /// every selected text box (`whole`). Saves at once.
    fn change_text(
        &mut self,
        whole: impl Fn(&mut TextBox),
        part: impl Fn(&mut model::TextSpan, &TextStyle),
    ) {
        let Some((index, range)) = self.text_selection() else {
            self.change_text_boxes(whole);
            return;
        };
        if let Some(Element::Text(text_box)) = self.editor_element_mut(index) {
            text_box.style_range(range, part);
            self.editor_slide_changed(true);
            self.show_editor_toolbar();
        }
    }

    /// Changes every selected text box and saves at once.
    fn change_text_boxes(&mut self, change: impl Fn(&mut TextBox)) {
        let selected = self.editor.selected.clone();
        self.change_text_boxes_at(&selected, change);
    }

    /// Changes the text boxes at `indices` and saves at once.
    fn change_text_boxes_at(&mut self, indices: &[usize], change: impl Fn(&mut TextBox)) {
        let selected = indices.to_vec();
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        let mut changed = false;
        for index in selected {
            if let Some(Element::Text(text_box)) = slide.elements.get_mut(index) {
                change(text_box);
                changed = true;
            }
        }
        if changed {
            self.editor_slide_changed(true);
            self.show_editor_toolbar();
        }
    }

    /// Changes the background and outline of every selected element and
    /// saves at once.
    fn change_outline(&mut self, change: impl Fn(&mut Outline)) {
        let selected = self.editor.selected.clone();
        let Some(slide) = self.editor_slide_mut() else {
            return;
        };
        let mut changed = false;
        for index in selected {
            if let Some(element) = slide.elements.get_mut(index) {
                let mut outline = element.outline();
                change(&mut outline);
                element.set_outline(outline);
                changed = true;
            }
        }
        if changed {
            self.editor_slide_changed(true);
            self.show_editor_toolbar();
        }
    }

    fn show_editor_selection(&self) {
        if let Some(ui) = self.ui.upgrade() {
            let editor = ui.global::<Editor>();
            editor.set_selected_count(self.editor.selected.len() as i32);
            editor.set_typing(self.editor.typing.map_or(-1, |index| index as i32));
        }
        self.show_editor_elements();
    }

    /// Updates the element outlines (in place when the count is unchanged).
    fn show_editor_elements(&self) {
        let rows: Vec<EditorElement> = self
            .editor_slide()
            .map(|slide| {
                slide
                    .elements
                    .iter()
                    .enumerate()
                    .map(|(index, element)| {
                        let mut row = self
                            .editor_element_row(element, self.editor.fitted.get(index).copied());
                        row.selected = self.editor.selected.contains(&index);
                        if let Some(sprite) = self.editor.sprites.get(&index) {
                            row.sprite = sprite.clone();
                            row.has_sprite = true;
                        }
                        row
                    })
                    .collect()
            })
            .unwrap_or_default();
        let model = &self.editor.elements;
        if model.row_count() == rows.len() {
            for (index, row) in rows.into_iter().enumerate() {
                if model.row_data(index).as_ref() != Some(&row) {
                    model.set_row_data(index, row);
                }
            }
        } else {
            model.set_vec(rows);
        }
    }

    /// What the element list calls `element`: a text box's first words, a
    /// video's or sound's name, otherwise what it is.
    fn element_label(&self, element: &Element) -> String {
        match element {
            Element::Text(text_box) => {
                first_words(&text_box.text).unwrap_or_else(|| "Text Box".into())
            }
            Element::Rectangle(_) => "Rectangle".into(),
            Element::Ellipse(_) => "Circle".into(),
            Element::Shape(shape) => match shape.kind {
                model::ShapeKind::Triangle => "Triangle".into(),
                model::ShapeKind::Star => "Star".into(),
                model::ShapeKind::Heart => "Heart".into(),
            },
            // Pictures keep no file name.
            Element::Image(_) => "Image".into(),
            Element::Video(video) => self.media_label(&video.media, "Video"),
            Element::Audio(audio) => self.media_label(&audio.media, "Audio"),
            Element::LiveInput(live) => live
                .source
                .as_ref()
                .map_or_else(|| "Live Input".into(), |source| source.name.clone()),
        }
    }

    /// A video's or sound's name (its file's, if it has none), or
    /// `fallback` if it isn't known.
    fn media_label(&self, id: &model::MediaId, fallback: &str) -> String {
        if let Some(name) = self.editor.media_names.borrow().get(id) {
            return name.clone();
        }
        let Some(stored) = self
            .database()
            .and_then(|database| database.media(id).ok().flatten())
        else {
            return fallback.into();
        };
        let name = if stored.name.is_empty() {
            stored.file
        } else {
            stored.name
        };
        self.editor
            .media_names
            .borrow_mut()
            .insert(id.clone(), name.clone());
        name
    }

    fn editor_element_row(&self, element: &Element, fitted_size: Option<u32>) -> EditorElement {
        // An icon is always the same size (ADR-0055, ADR-0076).
        let shown = element.shown_frame();
        let frame = &shown;
        let mut row = EditorElement {
            kind: match element {
                Element::Text(_) => 0,
                Element::Rectangle(_) => 1,
                Element::Image(_) => 2,
                Element::Ellipse(_) => 3,
                Element::Shape(shape) => match shape.kind {
                    model::ShapeKind::Triangle => 6,
                    model::ShapeKind::Star => 7,
                    model::ShapeKind::Heart => 8,
                },
                Element::Video(_) => 4,
                Element::Audio(_) => 5,
                Element::LiveInput(live) => match live.kind {
                    model::LiveKind::None | model::LiveKind::Video => 9,
                    model::LiveKind::Audio => 10,
                    model::LiveKind::Display => 11,
                },
            },
            x: frame.x,
            y: frame.y,
            width: frame.width as i32,
            height: frame.height as i32,
            rotation: frame.rotation as f32,
            label: self.element_label(element).into(),
            hidden: element.hidden(),
            ..EditorElement::default()
        };
        if let Element::Text(text_box) = element {
            let style = &text_box.style;
            row.text = text_box.text.clone().into();
            row.font_family = self.drawn_family(&style.font_family).into();
            row.font_size = fitted_size
                .filter(|size| *size > 0)
                .unwrap_or(style.font_size) as i32;
            row.weight = i32::from(style.weight);
            row.italic = style.italic;
            row.color = to_slint_color(style.color);
            row.alignment = alignment_index(style.alignment);
            row.vertical_alignment = vertical_alignment_index(style.vertical_alignment);
        }
        row
    }

    /// Shows the edited deck's settings on the Deck tab.
    fn show_editor_deck(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let editor = ui.global::<Editor>();
        let (title, size, fade, info) = match (&self.viewing, self.editor_deck_index()) {
            (Some((_, deck)), _) => (
                deck.title.clone(),
                deck.slide_size,
                deck.fade_ms,
                deck.info.clone(),
            ),
            (None, Some(item)) => {
                let item = &self.presentation.items[item];
                (
                    item.title.clone(),
                    item.slide_size,
                    item.fade_ms,
                    item.info.clone(),
                )
            }
            (None, None) => (
                String::new(),
                SlideSize::default(),
                None,
                model::DeckInfo::default(),
            ),
        };
        editor.set_deck_author(info.author.into());
        editor.set_deck_copyright(info.copyright.into());
        editor.set_deck_ccli(
            info.ccli_number
                .map(|number| number.to_string())
                .unwrap_or_default()
                .into(),
        );
        editor.set_deck_title(title.into());
        editor.set_slide_size_index(super::deck_defaults::preset_index(size));
        let fade = fade
            .unwrap_or(model::DEFAULT_FADE_MS)
            .min(model::MAX_FADE_MS);
        editor.set_deck_fade(super::deck_defaults::format_seconds(fade).into());
    }

    /// Shows the selected elements' settings in the toolbar. Settings that
    /// differ between them are shown empty, and listed in a note.
    fn show_editor_toolbar(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let editor = ui.global::<Editor>();
        let selected = self.selected_elements();
        let mut mixed: Vec<&str> = Vec::new();

        let texts: Vec<(usize, &TextBox)> = selected
            .iter()
            .filter_map(|(index, element)| match element {
                Element::Text(text_box) => Some((*index, text_box)),
                Element::Rectangle(_)
                | Element::Image(_)
                | Element::Ellipse(_)
                | Element::Shape(_)
                | Element::Video(_)
                | Element::Audio(_)
                | Element::LiveInput(_) => None,
            })
            .collect();
        let kind = if selected.is_empty() {
            -1
        } else if texts.len() == selected.len() {
            0
        } else if texts.is_empty() {
            1
        } else {
            2
        };
        editor.set_selected_kind(kind);
        // A theme's text box: whether it receives imported text.
        let import_box = match selected.as_slice() {
            [(_, Element::Text(text_box))] if self.editor.overlays_mode && self.editing_theme() => {
                Some(text_box.import_lines)
            }
            _ => None,
        };
        editor.set_import_config_shown(import_box.is_some());
        if let Some(lines) = import_box {
            editor.set_import_box(lines.is_some());
            editor.set_import_lines_text(
                lines
                    .map(|lines| lines.to_string())
                    .unwrap_or_default()
                    .into(),
            );
        }
        // A screen's element: its text source (text boxes) and class.
        let screen_element = match selected.as_slice() {
            [(_, element)] if self.editor.overlays_mode && self.editing_screen() => Some(*element),
            _ => None,
        };
        editor.set_screen_config_shown(screen_element.is_some());
        if let Some(element) = screen_element {
            editor.set_element_class(element.class().into());
            let source = match element {
                Element::Text(text_box) => Some(text_box.text_source),
                _ => None,
            };
            editor.set_text_source_shown(source.is_some());
            editor.set_text_source(match source.flatten() {
                None => 0,
                Some(model::TextSource::CurrentSlide) => 1,
                Some(model::TextSource::PreviousSlide) => 2,
                Some(model::TextSource::NextSlide) => 3,
            });
        }
        // Only videos: the VIDEO section; only sounds: the AUDIO section
        // (ADR-0055), the same without Brightness.
        let videos: Vec<&model::VideoBox> = selected
            .iter()
            .filter_map(|(_, element)| match element {
                Element::Video(video) => Some(video),
                _ => None,
            })
            .collect();
        let sounds: Vec<&model::MediaId> = selected
            .iter()
            .filter_map(|(_, element)| match element {
                Element::Audio(audio) => Some(&audio.media),
                _ => None,
            })
            .collect();
        let all_sounds = !sounds.is_empty() && sounds.len() == selected.len();
        let video_shown = all_sounds || (!videos.is_empty() && videos.len() == selected.len());
        editor.set_video_shown(video_shown);
        self.show_live_section();
        self.show_crop_section();
        editor.set_media_is_audio(all_sounds);
        if video_shown {
            let media: Vec<&model::MediaId> = if all_sounds {
                sounds
            } else {
                // Several: the first one's (changing it sets them all).
                editor.set_video_brightness(videos[0].brightness as f32);
                videos.iter().map(|video| &video.media).collect()
            };
            editor.set_video_playback_enabled(media.len() == 1);
            // Which file it is: the one it was added from (ADR-0044).
            let missing = if all_sounds {
                "Audio File Missing"
            } else {
                "Video File Missing"
            };
            let name = match &media[..] {
                [media] => match self
                    .database()
                    .and_then(|database| database.media(media).ok().flatten())
                {
                    Some(stored) if !stored.name.is_empty() => stored.name,
                    Some(stored) => stored.file,
                    None => missing.into(),
                },
                several if all_sounds => format!("{} sounds", several.len()),
                several => format!("{} videos", several.len()),
            };
            editor.set_video_name(name.into());
        }
        // What the Delete button names.
        editor.set_selected_name(
            match selected.as_slice() {
                [(_, Element::Text(_))] => "text box",
                [(_, Element::Rectangle(_))] => "rectangle",
                [(_, Element::Ellipse(_))] => "circle",
                [(_, Element::Shape(shape))] => match shape.kind {
                    model::ShapeKind::Triangle => "triangle",
                    model::ShapeKind::Star => "star",
                    model::ShapeKind::Heart => "heart",
                },
                [(_, Element::Image(_))] => "picture",
                [(_, Element::Video(_))] => "video",
                [(_, Element::Audio(_))] => "sound",
                [(_, Element::LiveInput(_))] => "live input",
                _ => "",
            }
            .into(),
        );
        // Circles, triangles, stars and hearts have no corners.
        editor.set_corners_shown(selected.iter().any(|(_, element)| !has_no_corners(element)));
        self.show_size_fields();

        if kind == 0 {
            // Every style used: while typing with text selected, the
            // selected text's (the toolbar changes only it); otherwise
            // every styled part of every selected box. A setting that
            // differs shows as "Multiple".
            let selection = self.text_selection();
            let styles: Vec<TextStyle> = texts
                .iter()
                .flat_map(|(index, text_box)| match &selection {
                    Some((typed, range)) if typed == index => text_box.styles_in(range.clone()),
                    _ => text_box.styles_in(0..text_box.text.len()),
                })
                .collect();
            let family = common(styles.iter().map(|style| style.font_family.clone()));
            match &family {
                Some(family) => {
                    editor.set_font_family(family.clone().into());
                    editor.set_font_missing(!self.font_installed(family));
                }
                None => {
                    mixed.push("font");
                    editor.set_font_family(MULTIPLE.into());
                    editor.set_font_missing(false);
                }
            }
            let autosize = common(texts.iter().map(|text| text.1.style.autosize));
            let shown_size = |(index, text_box): &(usize, &TextBox)| {
                if text_box.style.autosize {
                    self.editor
                        .fitted
                        .get(*index)
                        .copied()
                        .filter(|size| *size > 0)
                        .unwrap_or(text_box.style.font_size)
                } else {
                    text_box.style.font_size
                }
            };
            let size = if texts.iter().any(|text| text.1.style.autosize) {
                common(texts.iter().map(shown_size))
            } else {
                common(styles.iter().map(|style| style.font_size))
            };
            if size.is_none() {
                mixed.push("size");
            }
            // Empty shows the field's "Multiple" hint.
            editor.set_font_size_text(size.map(|size| size.to_string()).unwrap_or_default().into());
            if autosize.is_none() {
                mixed.push("autosize");
            }
            editor.set_autosize(autosize.unwrap_or(false));
            // Autosize's smallest and largest sizes (ADR-0028): empty shows
            // "None" (no limit), or "Multiple" when the boxes differ.
            for (side, limit) in [
                common(texts.iter().map(|text| text.1.style.autosize_min)),
                common(texts.iter().map(|text| text.1.style.autosize_max)),
            ]
            .into_iter()
            .enumerate()
            {
                let text: slint::SharedString = limit
                    .flatten()
                    .map(|size| size.to_string())
                    .unwrap_or_default()
                    .into();
                if side == 0 {
                    editor.set_autosize_min_text(text);
                    editor.set_autosize_min_mixed(limit.is_none());
                } else {
                    editor.set_autosize_max_text(text);
                    editor.set_autosize_max_mixed(limit.is_none());
                }
            }
            let weight = common(styles.iter().map(|style| style.weight));
            if weight.is_none() {
                mixed.push("weight");
            }
            editor.set_weight_index(
                weight.map_or(-1, |weight| (i32::from(weight) / 100 - 1).clamp(0, 8)),
            );
            // Weights every selected box's font has; the others are grayed
            // out. Until the fonts are listed, all of them.
            let available: Vec<bool> = (1..=9u16)
                .map(|step| {
                    texts.iter().all(|(_, text_box)| {
                        self.font_weights(&text_box.style.font_family)
                            .is_none_or(|weights| weights.contains(&(step * 100)))
                    })
                })
                .collect();
            editor.set_weights_available(ModelRc::new(VecModel::from(available)));
            let flag = |name: &'static str, value: Option<bool>, mixed: &mut Vec<&str>| {
                if value.is_none() {
                    mixed.push(name);
                }
                value.unwrap_or(false)
            };
            editor.set_italic(flag(
                "italic",
                common(styles.iter().map(|style| style.italic)),
                &mut mixed,
            ));
            editor.set_underline(flag(
                "underline",
                common(styles.iter().map(|style| style.underline)),
                &mut mixed,
            ));
            editor.set_strikethrough(flag(
                "strikethrough",
                common(styles.iter().map(|style| style.strikethrough)),
                &mut mixed,
            ));
            editor.set_all_caps(flag(
                "all caps",
                common(texts.iter().map(|text| text.1.style.all_caps)),
                &mut mixed,
            ));
            let alignment = common(texts.iter().map(|text| text.1.style.alignment));
            if alignment.is_none() {
                mixed.push("alignment");
            }
            editor.set_alignment(alignment.map_or(-1, alignment_index));
            let vertical = common(texts.iter().map(|text| text.1.style.vertical_alignment));
            if vertical.is_none() {
                mixed.push("vertical alignment");
            }
            editor.set_vertical_alignment(vertical.map_or(-1, vertical_alignment_index));
            let color = common(styles.iter().map(|style| style.color));
            if color.is_none() {
                mixed.push("text color");
            }
            editor.set_text_color_mixed(color.is_none());
            show_color(color, |color, hex| {
                editor.set_text_color(color);
                editor.set_text_color_hex(hex);
            });
        }

        if kind >= 0 {
            let outlines: Vec<Outline> = selected
                .iter()
                .map(|(_, element)| element.outline())
                .collect();
            let fill = common(outlines.iter().map(|outline| outline.fill));
            if fill.is_none() {
                mixed.push("fill");
            }
            editor.set_fill_mixed(fill.is_none());
            show_color(fill, |color, hex| {
                editor.set_fill_color(color);
                editor.set_fill_hex(hex);
            });
            let width = common(outlines.iter().map(|outline| outline.stroke_width));
            if width.is_none() {
                mixed.push("outline width");
            }
            // Empty shows the field's "Multiple" hint.
            editor.set_stroke_width_text(
                width
                    .map(|width| width.to_string())
                    .unwrap_or_default()
                    .into(),
            );
            let style = common(outlines.iter().map(|outline| outline.stroke_style));
            if style.is_none() {
                mixed.push("outline style");
            }
            editor.set_stroke_style_index(style.map_or(-1, |style| match style {
                StrokeStyle::Solid => 0,
                StrokeStyle::Dashed => 1,
                StrokeStyle::Dotted => 2,
            }));
            let stroke_color = common(outlines.iter().map(|outline| outline.stroke_color));
            if stroke_color.is_none() {
                mixed.push("outline color");
            }
            editor.set_stroke_color_mixed(stroke_color.is_none());
            show_color(stroke_color, |color, hex| {
                editor.set_stroke_color(color);
                editor.set_stroke_hex(hex);
            });
            // Circles and other drawn shapes have no corners to compare.
            let radius = common(
                selected
                    .iter()
                    .filter(|(_, element)| !has_no_corners(element))
                    .map(|(_, element)| element.outline().corner_radius),
            );
            if radius.is_none() && editor.get_corners_shown() {
                mixed.push("corner radius");
            }
            editor.set_corner_radius_text(
                radius
                    .map(|radius| radius.to_string())
                    .unwrap_or_default()
                    .into(),
            );
        }

        editor.set_mixed_note(if mixed.is_empty() {
            Default::default()
        } else {
            format!(
                "Different between the selected elements: {}.",
                mixed.join(", ")
            )
            .into()
        });
        self.show_editor_fonts();
    }

    /// The font list: bundled families first, then the system's, filtered
    /// by the search box.
    fn show_editor_fonts(&self) {
        let Some(ui) = self.ui.upgrade() else {
            return;
        };
        let editor = ui.global::<Editor>();
        let query = self.editor.font_query.to_lowercase();
        // Until the fonts are listed, only the bundled ones are offered.
        let names: Vec<&str> = match &self.editor.font_families {
            Some(families) => families.iter().map(|family| family.name.as_str()).collect(),
            None => slide_render::BUNDLED_FAMILIES.to_vec(),
        };
        let fonts: Vec<slint::SharedString> = names
            .into_iter()
            .filter(|family| query.is_empty() || family.to_lowercase().contains(&query))
            .map(Into::into)
            .collect();
        editor.set_fonts(ModelRc::new(VecModel::from(fonts)));
        editor.set_fonts_status(
            if self.editor.loading_fonts {
                "Loading this computer's fonts…"
            } else {
                ""
            }
            .into(),
        );
    }

    /// True if `family` is bundled or installed. Until the fonts are
    /// listed, every family counts as installed.
    fn font_installed(&self, family: &str) -> bool {
        slide_render::is_bundled(family)
            || self.editor.font_families.as_ref().is_none_or(|families| {
                families
                    .iter()
                    .any(|installed| installed.name.eq_ignore_ascii_case(family))
            })
    }

    /// The weights `family` has (a missing font is drawn in the default
    /// one, so it has the default's). `None` until the fonts are listed.
    fn font_weights(&self, family: &str) -> Option<Vec<u16>> {
        let families = self.editor.font_families.as_ref()?;
        let find = |name: &str| {
            families
                .iter()
                .find(|installed| installed.name.eq_ignore_ascii_case(name))
                .map(|installed| installed.weights.clone())
        };
        find(family).or_else(|| find(slide_render::DEFAULT_FAMILY))
    }

    /// The family a box is drawn in: its own, or the default if missing.
    fn drawn_family(&self, family: &str) -> String {
        if self.font_installed(family) {
            family.to_string()
        } else {
            slide_render::DEFAULT_FAMILY.to_string()
        }
    }

    /// The slide being edited.
    pub(super) fn editor_slide(&self) -> Option<&Slide> {
        let index = self.editor.slide?;
        if self.editor.overlays_mode {
            return self.current_design().map(|design| &design.slide);
        }
        match &self.viewing {
            Some((_, deck)) => deck.slides.get(index),
            None => self.presentation.slides().nth(index),
        }
    }

    fn editor_slide_mut(&mut self) -> Option<&mut Slide> {
        let index = self.editor.slide?;
        if self.editor.overlays_mode {
            return self.current_design_mut().map(|design| &mut design.slide);
        }
        match &mut self.viewing {
            Some((_, deck)) => deck.slides.get_mut(index),
            None => self
                .presentation
                .items
                .iter_mut()
                .flat_map(|item| item.slides.iter_mut())
                .nth(index),
        }
    }

    /// The size of the edited slide's deck.
    fn editor_slide_size(&self) -> SlideSize {
        if self.editor.overlays_mode {
            return self
                .current_design()
                .map(|design| design.slide_size)
                .unwrap_or_default();
        }
        match &self.viewing {
            Some((_, deck)) => deck.slide_size,
            None => self
                .editor
                .slide
                .map(|index| self.slide_size_at(index))
                .unwrap_or_default(),
        }
    }

    /// The playlist item holding the edited slide.
    fn editor_deck_index(&self) -> Option<usize> {
        super::slides::locate_slide(&self.presentation.items, self.editor.slide?)
            .map(|(item, _)| item)
    }

    /// The edited deck's slides, slide size and fade time, to change them.
    fn editor_deck_mut(&mut self) -> Option<(&mut Vec<Slide>, &mut SlideSize, &mut Option<u32>)> {
        // A prop or theme has no deck (its toolbar has no Deck tab).
        if self.editor.overlays_mode {
            return None;
        }
        let item = self.editor_deck_index();
        match &mut self.viewing {
            Some((_, deck)) => Some((&mut deck.slides, &mut deck.slide_size, &mut deck.fade_ms)),
            None => {
                let item = self.presentation.items.get_mut(item?)?;
                Some((&mut item.slides, &mut item.slide_size, &mut item.fade_ms))
            }
        }
    }

    fn editor_element_mut(&mut self, index: usize) -> Option<&mut Element> {
        self.editor_slide_mut()?.elements.get_mut(index)
    }

    /// The selected elements with their indexes, back to front.
    fn selected_elements(&self) -> Vec<(usize, &Element)> {
        let Some(slide) = self.editor_slide() else {
            return Vec::new();
        };
        self.editor
            .selected
            .iter()
            .filter_map(|index| Some((*index, slide.elements.get(*index)?)))
            .collect()
    }
}

/// The value every item has, or `None` if they differ (or there are none).
/// A fade of `milliseconds` stepped by `step` tenths of a second (from the
/// nearest tenth), kept between none and the longest fade.
pub(super) fn stepped_fade(milliseconds: u32, step: i32) -> u32 {
    let tenths = i64::from((milliseconds + 50) / 100) + i64::from(step);
    (tenths * 100).clamp(0, i64::from(model::MAX_FADE_MS)) as u32
}

/// An element's new width and height when its width (`side` 0) or height
/// (1) becomes `size(current)`; with `locked`, the other side follows to
/// keep the proportions of `shape`. Never smaller than 1.
fn resized(
    (width, height): (u32, u32),
    (shape_width, shape_height): (u32, u32),
    side: i32,
    size: impl Fn(i32) -> i32,
    locked: bool,
) -> (u32, u32) {
    let (shape_width, shape_height) = (shape_width.max(1), shape_height.max(1));
    let follow = |new: u32, from: u32, to: u32| {
        ((u64::from(new) * u64::from(to) + u64::from(from) / 2) / u64::from(from)).max(1) as u32
    };
    if side == 0 {
        let new = size(width as i32).max(1) as u32;
        (
            new,
            if locked {
                follow(new, shape_width, shape_height)
            } else {
                height
            },
        )
    } else {
        let new = size(height as i32).max(1) as u32;
        (
            if locked {
                follow(new, shape_height, shape_width)
            } else {
                width
            },
            new,
        )
    }
}

/// `elements` with at most one import box: the first, if `free` (pasting
/// into a theme that has none); the others become ordinary text boxes.
fn with_one_import_box(elements: impl Iterator<Item = Element>, mut free: bool) -> Vec<Element> {
    elements
        .map(|mut element| {
            if let Element::Text(text_box) = &mut element
                && text_box.import_lines.is_some()
            {
                if free {
                    free = false;
                } else {
                    text_box.set_import_lines(None);
                }
            }
            element
        })
        .collect()
}

/// True if one of `elements` is a theme's import box.
fn has_import_box(elements: &[Element]) -> bool {
    elements.iter().any(
        |element| matches!(element, Element::Text(text_box) if text_box.import_lines.is_some()),
    )
}

/// A whole number of 0 or more typed into a field.
fn parse_count(text: &str) -> Option<i32> {
    text.trim().parse::<i32>().ok().filter(|count| *count >= 0)
}

/// What a field shows when the selection's values differ.
const MULTIPLE: &str = "Multiple";

fn common<T: PartialEq>(mut values: impl Iterator<Item = T>) -> Option<T> {
    let first = values.next()?;
    values.all(|value| value == first).then_some(first)
}

/// Shows a color field: the color and its hex code, or an empty swatch
/// and hex box when the selected elements differ.
fn show_color(color: Option<Color>, show: impl FnOnce(slint::Color, slint::SharedString)) {
    match color {
        Some(color) => show(to_slint_color(color), color.to_hex().into()),
        None => show(slint::Color::from_argb_u8(0, 0, 0, 0), Default::default()),
    }
}

/// The elements of `slide` whose frames touch the box `(left, top, right,
/// bottom)` (slide pixels).
fn elements_touching(
    slide: &Slide,
    (left, top, right, bottom): (i32, i32, i32, i32),
) -> Vec<usize> {
    slide
        .elements
        .iter()
        .enumerate()
        .filter(|(_, element)| !element.hidden())
        .filter(|(_, element)| {
            // A turned element: the upright box around it (ADR-0060).
            let frame = element.frame().bounds();
            let (frame_right, frame_bottom) =
                (frame.x + frame.width as i32, frame.y + frame.height as i32);
            frame.x <= right && frame_right >= left && frame.y <= bottom && frame_bottom >= top
        })
        .map(|(index, _)| index)
        .collect()
}

/// Moves the elements at `selected` (sorted) up or down the order,
/// keeping their order among themselves. Returns their new indexes.
fn reorder_elements(
    elements: &mut Vec<Element>,
    selected: &[usize],
    reorder: Reorder,
) -> Vec<usize> {
    let count = elements.len();
    let selected: Vec<usize> = selected
        .iter()
        .copied()
        .filter(|index| *index < count)
        .collect();
    if selected.is_empty() {
        return selected;
    }
    let moving: Vec<Element> = selected
        .iter()
        .map(|index| elements[*index].clone())
        .collect();
    let mut rest: Vec<Element> = elements
        .iter()
        .enumerate()
        .filter(|(index, _)| !selected.contains(index))
        .map(|(_, element)| element.clone())
        .collect();
    // Where the group goes among the others.
    let insert_at = match reorder {
        Reorder::ToFront => rest.len(),
        Reorder::ToBack => 0,
        // One step: past the next unselected element in that direction.
        Reorder::Forward => {
            let last = *selected.last().unwrap_or(&0);
            let others_before = (0..=last.min(count - 1))
                .filter(|index| !selected.contains(index))
                .count();
            (others_before + 1).min(rest.len())
        }
        Reorder::Backward => {
            let first = selected[0];
            let others_before = (0..first).filter(|index| !selected.contains(index)).count();
            others_before.saturating_sub(1)
        }
    };
    let new_indexes = (insert_at..insert_at + moving.len()).collect();
    rest.splice(insert_at..insert_at, moving);
    *elements = rest;
    new_indexes
}

/// One edge pair of an element being resized: the new start and length,
/// kept at least [`MIN_ELEMENT_SIZE`]. When the start edge was dragged, the
/// far edge stays where it was.
fn clamp_edge(old_start: i32, old_length: u32, start: i32, length: i32) -> (i32, u32) {
    if length >= MIN_ELEMENT_SIZE {
        return (start, length as u32);
    }
    let start = if start == old_start {
        start
    } else {
        old_start + old_length as i32 - MIN_ELEMENT_SIZE
    };
    (start, MIN_ELEMENT_SIZE as u32)
}

fn alignment_index(alignment: TextAlignment) -> i32 {
    match alignment {
        TextAlignment::Left => 0,
        TextAlignment::Center => 1,
        TextAlignment::Right => 2,
        TextAlignment::Justify => 3,
    }
}

fn vertical_alignment_index(alignment: VerticalAlignment) -> i32 {
    match alignment {
        VerticalAlignment::Top => 0,
        VerticalAlignment::Middle => 1,
        VerticalAlignment::Bottom => 2,
    }
}

/// Gives the bundled fonts to Slint, so the font picker shows each family
/// in itself. Must run on the UI thread (Slint's font collection belongs
/// to it).
fn register_ui_fonts(fonts: Vec<Vec<u8>>) {
    use slint::fontique_012::fontique::Blob;
    let mut collection = slint::fontique_012::shared_collection();
    for bytes in fonts {
        collection.register_fonts(Blob::new(std::sync::Arc::new(bytes)), None);
    }
}

/// A model color as a Slint color.
pub(super) fn to_slint_color(color: Color) -> slint::Color {
    slint::Color::from_argb_u8(color.alpha, color.red, color.green, color.blue)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_element_list_names_text_by_its_first_words() {
        assert_eq!(
            first_words("\n  Amazing grace  \nhow sweet"),
            Some("Amazing grace".into())
        );
        assert_eq!(first_words("   \n"), None);
        let long = "a".repeat(50);
        assert_eq!(first_words(&long), Some(format!("{}…", "a".repeat(40))));
    }

    #[test]
    fn the_turn_handle_snaps_to_right_angles_and_steps_with_shift() {
        assert_eq!(handle_rotation(37.4, false), 37);
        assert_eq!(handle_rotation(87.0, false), 90, "close to a right angle");
        assert_eq!(handle_rotation(-2.0, false), 0);
        assert_eq!(handle_rotation(-30.0, false), 330, "kept between 0 and 359");
        assert_eq!(handle_rotation(37.4, true), 30, "15° steps");
        assert_eq!(handle_rotation(361.0, false), 0);
    }

    #[test]
    fn resizing_keeps_a_minimum_size() {
        // Plenty of room: taken as is.
        assert_eq!(clamp_edge(100, 200, 100, 300), (100, 300));
        assert_eq!(clamp_edge(100, 200, 50, 250), (50, 250));
        // Dragging the far edge too far: the start stays.
        assert_eq!(clamp_edge(100, 200, 100, 5), (100, 20));
        // Dragging the start edge too far: the far edge (300) stays.
        assert_eq!(clamp_edge(100, 200, 295, 5), (280, 20));
    }

    #[test]
    fn sizes_keep_their_shape_when_locked() {
        let shape = (400, 300);
        // 400 x 300: a width of 800 makes it 600 tall, locked.
        assert_eq!(resized(shape, shape, 0, |_| 800, true), (800, 600));
        assert_eq!(resized(shape, shape, 0, |_| 800, false), (800, 300));
        // A height of 150 makes it 200 wide.
        assert_eq!(resized(shape, shape, 1, |_| 150, true), (200, 150));
        // The arrows step by one; the other side rounds.
        assert_eq!(
            resized(shape, shape, 0, |width| width + 1, true),
            (401, 301)
        );
        assert_eq!(
            resized(shape, shape, 1, |_| 0, true),
            (1, 1),
            "never smaller than 1"
        );
    }

    /// Regression: pasting a theme's import box made a second one.
    #[test]
    fn pasting_keeps_one_import_box() {
        let import_box = || {
            let mut text_box = TextBox::filling(SlideSize::default(), "");
            text_box.set_import_lines(Some(3));
            Element::Text(text_box)
        };
        let is_import_box = |element: &Element| matches!(element, Element::Text(text_box) if text_box.import_lines.is_some());
        // Into a theme that already has one: the copy is an ordinary box.
        let pasted = with_one_import_box([import_box()].into_iter(), false);
        assert!(!is_import_box(&pasted[0]));
        // Into a theme without one: the first copy stays one.
        let pasted = with_one_import_box([import_box(), import_box()].into_iter(), true);
        assert!(is_import_box(&pasted[0]));
        assert!(!is_import_box(&pasted[1]));
        assert!(has_import_box(&pasted));
    }

    /// Regression: stepping a wide shape's width one pixel at a time never
    /// changed its height, since each step rounded from the last.
    #[test]
    fn stepping_a_locked_width_keeps_the_first_proportions() {
        let shape = (768, 324);
        let mut size = shape;
        for _ in 0..100 {
            size = resized(size, shape, 0, |width| width + 1, true);
        }
        assert_eq!(size, (868, 366), "324 * 868 / 768 = 366.2");
    }

    #[test]
    fn number_fields_step_and_parse() {
        assert_eq!(stepped_fade(500, 1), 600);
        assert_eq!(stepped_fade(500, -1), 400);
        assert_eq!(stepped_fade(540, 1), 600, "from the nearest tenth");
        assert_eq!(stepped_fade(0, -1), 0);
        assert_eq!(stepped_fade(model::MAX_FADE_MS, 1), model::MAX_FADE_MS);
        assert_eq!(parse_count(" 12 "), Some(12));
        assert_eq!(parse_count("-3"), None);
        assert_eq!(parse_count(""), None, "empty: Multiple, nothing typed");
    }

    #[test]
    fn alignment_indexes_match_the_toolbar() {
        assert_eq!(alignment_index(TextAlignment::Left), 0);
        assert_eq!(alignment_index(TextAlignment::Center), 1);
        assert_eq!(alignment_index(TextAlignment::Right), 2);
        assert_eq!(alignment_index(TextAlignment::Justify), 3);
        for (index, alignment) in [
            VerticalAlignment::Top,
            VerticalAlignment::Middle,
            VerticalAlignment::Bottom,
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(vertical_alignment_index(alignment), index as i32);
        }
    }

    fn rectangles(count: usize) -> Vec<Element> {
        (0..count)
            .map(|index| {
                let mut rectangle = Rectangle::new_on(SlideSize::default());
                rectangle.corner_radius = index as u32;
                Element::Rectangle(rectangle)
            })
            .collect()
    }

    fn order(elements: &[Element]) -> Vec<u32> {
        elements
            .iter()
            .map(|element| element.outline().corner_radius)
            .collect()
    }

    #[test]
    fn several_elements_move_through_the_layers_together() {
        let mut elements = rectangles(5);
        assert_eq!(
            reorder_elements(&mut elements, &[1, 2], Reorder::ToFront),
            [3, 4]
        );
        assert_eq!(order(&elements), [0, 3, 4, 1, 2]);

        let mut elements = rectangles(5);
        assert_eq!(
            reorder_elements(&mut elements, &[1, 2], Reorder::Forward),
            [2, 3]
        );
        assert_eq!(order(&elements), [0, 3, 1, 2, 4]);

        let mut elements = rectangles(5);
        assert_eq!(
            reorder_elements(&mut elements, &[2, 3], Reorder::Backward),
            [1, 2]
        );
        assert_eq!(order(&elements), [0, 2, 3, 1, 4]);

        let mut elements = rectangles(5);
        assert_eq!(reorder_elements(&mut elements, &[3], Reorder::ToBack), [0]);
        assert_eq!(order(&elements), [3, 0, 1, 2, 4]);
    }

    #[test]
    fn a_dragged_box_selects_what_it_touches() {
        let size = SlideSize::default();
        let mut left = TextBox::filling(size, "a");
        left.frame = model::Frame {
            x: 0,
            y: 0,
            width: 100,
            height: 100,
            rotation: 0,
        };
        let mut right = left.clone();
        right.frame.x = 500;
        let slide = Slide {
            elements: vec![Element::Text(left), Element::Text(right)],
            ..Slide::default()
        };
        assert_eq!(elements_touching(&slide, (50, 50, 60, 60)), [0]);
        assert_eq!(elements_touching(&slide, (90, 0, 510, 10)), [0, 1]);
        assert!(elements_touching(&slide, (200, 200, 300, 300)).is_empty());
    }

    #[test]
    fn common_values_or_mixed() {
        assert_eq!(common([1, 1, 1].into_iter()), Some(1));
        assert_eq!(common([1, 2].into_iter()), None);
        assert_eq!(common(std::iter::empty::<u8>()), None);
    }

    #[test]
    fn colors_keep_their_opacity_for_the_ui() {
        let color = to_slint_color(Color::rgba(1, 2, 3, 4));
        assert_eq!(
            (color.red(), color.green(), color.blue(), color.alpha()),
            (1, 2, 3, 4)
        );
        assert_eq!(ColorTarget::from_index(2), Some(ColorTarget::Stroke));
        assert_eq!(ColorTarget::from_index(3), None);
    }
}
