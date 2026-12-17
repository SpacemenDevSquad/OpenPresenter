//! What the Overlays tab remembers.

use crate::controller::history::History;
use crate::ui::DesignData;
use database::{DesignId, DesignKind};
use model::Design;
use slint::VecModel;
use std::collections::HashMap;
use std::rc::Rc;

/// The Overlays tab's left-sidebar tabs, in order.
pub(crate) const SECTIONS: [DesignKind; 3] =
    [DesignKind::Prop, DesignKind::Theme, DesignKind::Screen];

/// The props and themes, and which one is being edited.
pub(crate) struct DesignsState {
    /// The left sidebar's tab (an index into [`SECTIONS`]).
    pub(crate) section: usize,
    /// Each kind's designs in list order, once read from the database (the
    /// first time its list is shown: startup does the minimum).
    pub(crate) lists: HashMap<DesignKind, Vec<(DesignId, Design)>>,
    /// Each kind's design being edited (its place in the list).
    pub(crate) current: HashMap<DesignKind, usize>,
    /// Undo history of the design being edited.
    pub(crate) history: History<Design>,
    /// The list the sidebar shows (the current section's).
    pub(crate) model: Rc<VecModel<DesignData>>,
    /// Bumped when the list shown changes, so late thumbnails are ignored.
    pub(crate) version: u64,
    /// A copied prop or theme, and which it is: it pastes only into its
    /// own list (props and themes stay separate).
    pub(crate) clipboard: Option<(DesignKind, Design)>,
}

impl Default for DesignsState {
    fn default() -> Self {
        Self {
            section: 0,
            lists: HashMap::new(),
            current: HashMap::new(),
            history: History::default(),
            model: Rc::new(VecModel::default()),
            version: 0,
            clipboard: None,
        }
    }
}
