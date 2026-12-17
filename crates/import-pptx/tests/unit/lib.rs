use crate::convert::{Converter, Engine};
use crate::{EXTENSIONS, PptxError, SlidePicture, convert, draw_pdf, import_file, title_of};
use std::path::Path;
use std::sync::atomic::AtomicBool;

/// A small PDF with `pages` pages of `width` x `height` points, each with
/// a red square in the top-left quarter. Written by hand (with a correct
/// cross-reference table) so no test file is needed.
fn pdf(pages: usize, width: u32, height: u32) -> Vec<u8> {
    let mut objects: Vec<String> = Vec::new();
    let page_ids: Vec<usize> = (0..pages).map(|index| 3 + index * 2).collect();
    objects.push("<< /Type /Catalog /Pages 2 0 R >>".into());
    objects.push(format!(
        "<< /Type /Pages /Kids [{}] /Count {pages} >>",
        page_ids
            .iter()
            .map(|id| format!("{id} 0 R"))
            .collect::<Vec<_>>()
            .join(" ")
    ));
    let (half_width, half_height) = (width / 2, height / 2);
    for id in &page_ids {
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {height}] /Contents {} 0 R >>",
            id + 1
        ));
        // PDF puts (0, 0) at the bottom left: the square is at the top.
        let content = format!("1 0 0 rg 0 {half_height} {half_width} {half_height} re f");
        objects.push(format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ));
    }
    let mut bytes = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(bytes.len());
        bytes.extend_from_slice(format!("{} 0 obj\n{object}\nendobj\n", index + 1).as_bytes());
    }
    let table = bytes.len();
    bytes.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in offsets {
        bytes.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    bytes.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    bytes
}

fn pixel(slide: &SlidePicture, x: u32, y: u32) -> [u8; 4] {
    let start = ((y * slide.width + x) * 4) as usize;
    let mut pixel = [0; 4];
    pixel.copy_from_slice(&slide.rgba[start..start + 4]);
    pixel
}

#[test]
fn each_page_becomes_a_full_hd_wide_slide() {
    // 16:9 slides, as PowerPoint saves them (960 x 540 points).
    let slides = draw_pdf(pdf(3, 960, 540), &AtomicBool::new(false)).expect("draws");
    assert_eq!(slides.len(), 3);
    for slide in &slides {
        assert_eq!((slide.width, slide.height), (1920, 1080));
        assert_eq!(slide.rgba.len(), 1920 * 1080 * 4);
        assert_eq!(
            pixel(slide, 100, 100),
            [255, 0, 0, 255],
            "the red square, top left"
        );
        assert_eq!(
            pixel(slide, 1800, 1000),
            [255, 255, 255, 255],
            "white elsewhere"
        );
    }
}

#[test]
fn a_four_by_three_slide_keeps_its_shape() {
    let slides = draw_pdf(pdf(1, 720, 540), &AtomicBool::new(false)).expect("draws");
    assert_eq!((slides[0].width, slides[0].height), (1920, 1440));
}

#[test]
fn cancelling_stops_the_drawing() {
    assert!(matches!(
        draw_pdf(pdf(2, 960, 540), &AtomicBool::new(true)),
        Err(PptxError::Cancelled)
    ));
}

#[test]
fn cancelling_stops_the_app() {
    // A program that would run for a minute stops at once.
    let command = if cfg!(target_os = "windows") {
        let mut command = std::process::Command::new("powershell");
        command.args(["-NoProfile", "-Command", "Start-Sleep 60"]);
        command
    } else {
        let mut command = std::process::Command::new("sleep");
        command.arg("60");
        command
    };
    let cancel = AtomicBool::new(true);
    let started = std::time::Instant::now();
    assert!(matches!(
        convert::run(command, "Test", &cancel),
        Err(PptxError::Cancelled)
    ));
    assert!(started.elapsed().as_secs() < 5);
}

#[test]
fn something_that_isnt_a_pdf_is_refused() {
    assert!(matches!(
        draw_pdf(b"not a pdf".to_vec(), &AtomicBool::new(false)),
        Err(PptxError::Pdf(_))
    ));
}

#[test]
fn the_title_is_the_file_name() {
    assert_eq!(
        title_of(Path::new("/x/Sunday Announcements.pptx")),
        "Sunday Announcements"
    );
    assert_eq!(title_of(Path::new("/x/.pptx")), ".pptx");
}

/// Real PowerPoint files are often private and can't be committed: set
/// `OPENPRESENTER_PPTX_SAMPLES` to a folder of them to convert each with
/// the installed app (`OPENPRESENTER_PPTX_ENGINE=libreoffice` prefers
/// LibreOffice). Skipped when the variable isn't set (as in CI).
#[test]
fn real_powerpoint_files_convert_when_available() {
    let Some(folder) = std::env::var_os("OPENPRESENTER_PPTX_SAMPLES") else {
        return;
    };
    let engine = match std::env::var("OPENPRESENTER_PPTX_ENGINE").as_deref() {
        Ok("libreoffice") => Engine::LibreOffice,
        _ => Engine::PowerPoint,
    };
    eprintln!(
        "using {:?}",
        Converter::find_preferring(engine).map(|converter| converter.name())
    );
    let mut converted = 0;
    for entry in std::fs::read_dir(folder)
        .expect("the folder exists")
        .flatten()
    {
        let path = entry.path();
        let is_powerpoint = path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str()));
        if !is_powerpoint {
            continue;
        }
        let started = std::time::Instant::now();
        let slides = import_file(&path, engine, &AtomicBool::new(false)).expect("converts");
        let first = &slides.slides[0];
        let colors: std::collections::HashSet<[u8; 4]> = first
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .step_by(997)
            .copied()
            .collect();
        eprintln!(
            "{} slides, {}x{}, {} colors sampled on the first, {:.1} s",
            slides.slides.len(),
            first.width,
            first.height,
            colors.len(),
            started.elapsed().as_secs_f32()
        );
        assert!(colors.len() > 1, "the first slide isn't blank");
        converted += 1;
    }
    assert!(converted > 0, "no PowerPoint files in the folder");
}
