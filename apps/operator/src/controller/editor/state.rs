//! What the editor remembers.

use crate::controller::editor::lines::LineRows;
use crate::controller::editor::resizing::SizeTarget;
use crate::controller::editor::{dragging, live, typing};
use crate::ui::EditorElement;
use slint::VecModel;
use std::rc::Rc;

/// The editor's state.
pub(crate) struct EditorState {
    /// The slide being edited: its number across what is being edited.
    pub(crate) slide: Option<usize>,
    /// The library deck being edited (`None`: the presentation). When this
    /// changes, editing starts again at the first slide.
    pub(crate) source: Option<database::DeckId>,
    /// True since the Overlays tab was opened (until the Edit tab is): the
    /// editor edits the selected prop's or theme's slide instead
    /// (ADR-0010).
    pub(crate) overlays_mode: bool,
    /// The Edit tab's slide while the Overlays tab uses the editor, to go
    /// back to.
    pub(crate) edit_slide: Option<usize>,
    /// The selected elements, in order (several with ⌘-click, Shift-click
    /// or by dragging a box around them).
    pub(crate) selected: Vec<usize>,
    /// The text box being typed into.
    pub(crate) typing: Option<usize>,
    /// While typing: the caret and where the selection starts, as byte
    /// offsets of the text (equal when nothing is selected).
    pub(crate) caret: (usize, usize),
    /// While typing: where the caret can stand in the drawn text.
    pub(crate) geometry: Option<slide_render::TextGeometry>,
    /// The last press on the typed text, to recognize double and triple
    /// clicks and drag by words or lines.
    pub(crate) last_press: Option<typing::presses::Press>,
    /// While typing with only a caret: settings chosen for the text typed
    /// next there.
    pub(crate) next_style: Option<typing::next_style::NextStyle>,
    /// An element being moved or resized, and how many drags there were.
    pub(crate) drag: Option<dragging::Drag>,
    pub(crate) drag_counter: u64,
    /// While dragging (and until the slide is drawn again): each dragged
    /// element drawn alone, moved by the window with the mouse.
    pub(crate) sprites: std::collections::HashMap<usize, slint::Image>,
    /// The line one of whose points is dragged (and until the slide is
    /// drawn again): the window draws it, without waiting for a sprite.
    pub(crate) bending: Option<usize>,
    /// A line, and which of its points are selected. They count only while
    /// that line is the one element selected (see `selected_line`).
    pub(crate) line_points: (usize, Vec<usize>),
    /// What the window shows of each line, by element.
    pub(crate) lines: std::cell::RefCell<std::collections::HashMap<usize, LineRows>>,
    /// While the size field is being typed into: what it applies to, as
    /// selected when typing into it began.
    pub(crate) size_target: Option<SizeTarget>,
    /// Each shape's proportions for the Size lock, by element: the size it
    /// had when the lock last took its shape, and the size last set. While
    /// the shape is still the size last set, the other side follows these
    /// proportions, not the rounded current size (which would drift: one
    /// pixel wider might never add up to a pixel taller).
    pub(crate) shape_sizes: std::collections::HashMap<usize, ShapeSize>,
    /// The size of the slide on screen, in physical pixels.
    pub(crate) canvas: (u32, u32),
    /// Increases with every drawing request; older drawings are ignored.
    pub(crate) serial: u64,
    /// The font size each element was last drawn at, slide pixels.
    pub(crate) fitted: Vec<u32>,
    /// The elements shown. Rows are updated in place, so an element being
    /// dragged or typed into isn't rebuilt under the mouse.
    pub(crate) elements: Rc<VecModel<EditorElement>>,
    /// Every font family (bundled first, then the system's) with the
    /// weights it has, once listed on a background thread the first time
    /// the Edit tab opens.
    pub(crate) font_families: Option<Vec<slide_render::FontFamily>>,
    /// The world's time zones, for text boxes showing the time (ADR-0010),
    /// once listed; and whether they are being listed.
    pub(crate) time_zones: Option<crate::controller::editor::config::TimeZones>,
    pub(crate) listing_time_zones: std::cell::Cell<bool>,
    pub(crate) loading_fonts: bool,
    /// What's typed in the font search box.
    pub(crate) font_query: String,
    /// What's typed in the time zone search box.
    pub(crate) zone_query: String,
    /// Video and sound names for the element list, looked up once each
    /// (the rows are rebuilt while dragging).
    pub(crate) media_names: std::cell::RefCell<std::collections::HashMap<model::MediaId, String>>,
    /// The macros, props and timers the Add Trigger menu last listed
    /// (ADR-0005).
    pub(crate) trigger_choices: [Vec<database::KeyedEntry>; 3],
    /// The cameras and sound inputs, as last listed (ADR-0013).
    pub(crate) live_inputs: live::inputs::LiveInputs,
    /// What the LIVE VIDEO section's menus choose.
    pub(crate) live_choices: std::cell::RefCell<live::inputs::LiveChoices>,
    /// The selected Live Input's preview (ADR-0013): what it shows, the
    /// running preview, and its number (older ones' pictures are
    /// ignored).
    pub(crate) live_preview: std::cell::RefCell<Option<(media::PreviewSource, media::LivePreview)>>,
    pub(crate) preview_serial: std::cell::Cell<u64>,
    /// The sound preview's wave: how loud (smoothed) and how far along,
    /// and how wide its box is for a height of 40.
    pub(crate) wave: std::cell::Cell<(f32, f32)>,
    pub(crate) wave_width: std::cell::Cell<f32>,
    /// The Edit or Overlays tab is open: only then do previews run.
    pub(crate) editor_open: std::cell::Cell<bool>,
    /// The element in crop mode (ADR-0006), its whole picture drawn
    /// (shown faintly around it), and that drawing's number.
    pub(crate) cropping: std::cell::Cell<Option<usize>>,
    pub(crate) crop_whole: std::cell::RefCell<Option<slint::Image>>,
    pub(crate) crop_serial: u64,
    /// True once the devices were listed for the Live Inputs
    /// selected now; listed again for the next selection.
    pub(crate) inputs_listed: std::cell::Cell<bool>,
}

/// A shape's proportions for the Size lock (see `shape_sizes`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ShapeSize {
    /// Width and height whose proportions the lock keeps.
    pub(crate) shape: (u32, u32),
    /// Width and height last set from the Size fields.
    pub(crate) last: (u32, u32),
}

/// Where a video being converted will go (ADR-0011): a slide of what was
/// being edited when it was added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EditorPlace {
    pub(crate) overlays: bool,
    pub(crate) source: Option<database::DeckId>,
    /// In the Overlays tab: the section and the design.
    pub(crate) design: Option<(usize, usize)>,
    pub(crate) slide: usize,
}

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
            next_style: None,
            drag: None,
            drag_counter: 0,
            sprites: std::collections::HashMap::new(),
            bending: None,
            line_points: Default::default(),
            lines: Default::default(),
            size_target: None,
            shape_sizes: std::collections::HashMap::new(),
            canvas: (0, 0),
            serial: 0,
            fitted: Vec::new(),
            elements: Rc::new(VecModel::default()),
            font_families: None,
            time_zones: None,
            listing_time_zones: std::cell::Cell::new(false),
            loading_fonts: false,
            font_query: String::new(),
            zone_query: String::new(),
            media_names: Default::default(),
            trigger_choices: Default::default(),
            live_inputs: live::inputs::LiveInputs::default(),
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
