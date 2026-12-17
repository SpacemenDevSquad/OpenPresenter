//! Filling the toolbar with what is selected.

use crate::controller::Controller;
use crate::controller::editor::colors::show_color;
use crate::controller::editor::resizing::has_no_corners;
use crate::controller::editor::text_style::{
    MULTIPLE, alignment_index, common, vertical_alignment_index,
};
use crate::ui::Editor;
use model::{Element, Outline, StrokeStyle, TextBox, TextStyle};
use slint::{ComponentHandle, ModelRc, VecModel};

impl Controller {
    /// Shows the selected elements' settings in the toolbar. Settings that
    /// differ between them are shown empty, and listed in a note.
    pub(crate) fn show_editor_toolbar(&self) {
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
        // (ADR-0012), the same without Brightness.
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
            // Which file it is: the one it was added from (ADR-0011).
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
            // Autosize's smallest and largest sizes (ADR-0005): empty shows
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
}
