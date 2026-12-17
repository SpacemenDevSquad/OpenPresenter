//! The line that shows how loud a sound input is.

/// How wide the sound preview's box is for its height, as last told.
pub(crate) const WAVE_HEIGHT: f32 = 40.0;

/// The sound preview's wave (ADR-0013), in a box `WAVE_HEIGHT` tall and
/// `width` wide (the box's own shape, so it fills it): flat in silence
/// (`level` 0.0), and the louder, the taller and tighter (`level` 1.0
/// nearly fills the box's height, with short waves), moved along by
/// `phase`.
pub(crate) fn wave_path(level: f32, phase: f32, width: f32) -> String {
    let middle = WAVE_HEIGHT / 2.0;
    let height = level * (middle - 2.0);
    // From one wave per 60 units down to one per 14.
    let wavelength = 60.0 - level * 46.0;
    let points = ((width / 2.0) as usize).clamp(24, 240);
    let mut path = String::new();
    for point in 0..=points {
        let x = width * point as f32 / points as f32;
        let angle = phase + x / wavelength * std::f32::consts::TAU;
        let y = middle - height * angle.sin();
        let step = if point == 0 { "M" } else { " L" };
        path.push_str(&format!("{step} {x:.1} {y:.1}"));
    }
    path
}
