//! The cameras, displays and sound inputs to choose from.

use crate::controller::Controller;
use model::InputDevice;
use slint::SharedString;

/// The cameras and sound inputs plugged in, as last listed.
#[derive(Debug, Clone, Default)]
pub(crate) struct LiveInputs {
    pub(crate) cameras: Vec<InputDevice>,
    pub(crate) sounds: Vec<InputDevice>,
}

/// What each entry of the Source menu chooses: `None` first, then each
/// source.
#[derive(Debug, Clone, Default)]
pub(crate) struct LiveChoices {
    pub(crate) sources: Vec<Option<InputDevice>>,
}

/// Lists the cameras and sound inputs on a background thread, then hands
/// them to `listed` on the window's thread.
pub(crate) fn list_inputs(listed: impl FnOnce(&mut Controller, LiveInputs) + Send + 'static) {
    let spawned = std::thread::Builder::new()
        .name("input-devices".into())
        .spawn(move || {
            let inputs = LiveInputs {
                cameras: media::video_inputs(),
                sounds: media::sound_inputs(),
            };
            crate::controller::with_controller_later(move |controller| listed(controller, inputs));
        });
    if let Err(error) = spawned {
        tracing::warn!(%error, "couldn't list cameras and sound inputs");
    }
}

/// A menu's entries (`none` first, then each source, then `chosen` if it
/// isn't plugged in), what each chooses, and which entry is `chosen`.
pub(crate) fn choices(
    sources: &[InputDevice],
    chosen: Option<&InputDevice>,
    none: &str,
) -> (Vec<SharedString>, Vec<Option<InputDevice>>, usize) {
    let mut names: Vec<SharedString> = vec![none.into()];
    let mut entries: Vec<Option<InputDevice>> = vec![None];
    for source in sources {
        names.push(source.name.as_str().into());
        entries.push(Some(source.clone()));
    }
    let index = match chosen {
        None => 0,
        Some(chosen) => match sources.iter().position(|source| source.id == chosen.id) {
            Some(position) => position + 1,
            None => {
                names.push(format!("{} (Not Connected)", chosen.name).into());
                entries.push(Some(chosen.clone()));
                entries.len() - 1
            }
        },
    };
    (names, entries, index)
}

/// What menu entry `index` chooses; `None` if there is no such entry.
pub(crate) fn choice(entries: &[Option<InputDevice>], index: i32) -> Option<Option<InputDevice>> {
    entries.get(usize::try_from(index).ok()?).cloned()
}
