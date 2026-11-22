//! The fonts compiled into the app (ADR-0009). See `fonts/README.md` for
//! where they come from and how the Noto files were trimmed.

/// The font used when none is chosen, and in place of a missing one.
pub const DEFAULT_FAMILY: &str = "Noto Sans";

/// Every bundled family, in the order the editor lists them.
pub const BUNDLED_FAMILIES: &[&str] = &[
    "Noto Sans",
    "Noto Serif",
    "Montserrat",
    "Open Sans",
    "Source Sans 3",
    "Raleway",
    "Oswald",
    "Bebas Neue",
    "Playfair Display",
    "Lora",
    "Bitter",
];

/// Every bundled font file. Most are variable fonts that hold all weights.
pub(crate) static BUNDLED_FONTS: &[&[u8]] = &[
    include_bytes!("../fonts/noto-sans/NotoSans.ttf"),
    include_bytes!("../fonts/noto-sans/NotoSans-Italic.ttf"),
    include_bytes!("../fonts/noto-serif/NotoSerif.ttf"),
    include_bytes!("../fonts/noto-serif/NotoSerif-Italic.ttf"),
    include_bytes!("../fonts/montserrat/Montserrat.ttf"),
    include_bytes!("../fonts/montserrat/Montserrat-Italic.ttf"),
    include_bytes!("../fonts/open-sans/OpenSans.ttf"),
    include_bytes!("../fonts/open-sans/OpenSans-Italic.ttf"),
    include_bytes!("../fonts/source-sans-3/SourceSans3.ttf"),
    include_bytes!("../fonts/source-sans-3/SourceSans3-Italic.ttf"),
    include_bytes!("../fonts/raleway/Raleway.ttf"),
    include_bytes!("../fonts/raleway/Raleway-Italic.ttf"),
    include_bytes!("../fonts/oswald/Oswald.ttf"),
    include_bytes!("../fonts/bebas-neue/BebasNeue-Regular.ttf"),
    include_bytes!("../fonts/playfair-display/PlayfairDisplay.ttf"),
    include_bytes!("../fonts/playfair-display/PlayfairDisplay-Italic.ttf"),
    include_bytes!("../fonts/lora/Lora.ttf"),
    include_bytes!("../fonts/lora/Lora-Italic.ttf"),
    include_bytes!("../fonts/bitter/Bitter.ttf"),
    include_bytes!("../fonts/bitter/Bitter-Italic.ttf"),
];

/// True if `family` is one of the bundled families (ignoring capitals).
pub fn is_bundled(family: &str) -> bool {
    BUNDLED_FAMILIES
        .iter()
        .any(|bundled| bundled.eq_ignore_ascii_case(family))
}
