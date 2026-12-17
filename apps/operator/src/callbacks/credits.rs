//! Fills Settings → Credits (ADR-0016).

use crate::credits::CREDITS;
use crate::ui::{self, AppWindow};
use slint::ComponentHandle;

pub(super) fn connect(ui: &AppWindow) {
    // Settings → Credits (ADR-0016): the same list every run.
    let rows: Vec<ui::CreditRow> = CREDITS
        .iter()
        .flat_map(|(heading, credits)| {
            credits
                .iter()
                .enumerate()
                .map(move |(index, credit)| ui::CreditRow {
                    heading: if index == 0 { *heading } else { "" }.into(),
                    name: credit.name.into(),
                    what: credit.what.into(),
                    license: credit.license.into(),
                    link: credit.link.into(),
                })
        })
        .collect();
    ui.global::<ui::Credits>()
        .set_rows(slint::ModelRc::new(slint::VecModel::from(rows)));
}
