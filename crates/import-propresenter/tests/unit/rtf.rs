use crate::rtf::document::{Alignment, RunStyle};
use crate::rtf::parse;

/// Just the text of an RTF document.
fn to_text(rtf: &[u8]) -> String {
    parse(rtf).text
}

#[test]
fn reads_macos_rtf_with_escaped_line_breaks() {
    let rtf = br"{\rtf1\ansi\ansicpg1252\cocoartf2580
\cocoatextscaling0\cocoaplatform0{\fonttbl\f0\fswiss\fcharset0 Helvetica;}
{\colortbl;\red255\green255\blue255;}
{\*\expandedcolortbl;;}
\deftab720
\pard\pardeftab720\pardirnatural\qc\partightenfactor0

\f0\fs120 \cf1 Amazing grace! How sweet the sound\
That saved a wretch like me!}";
    assert_eq!(
        to_text(rtf),
        "Amazing grace! How sweet the sound\nThat saved a wretch like me!"
    );
}

#[test]
fn reads_par_line_and_escapes() {
    let rtf = br"{\rtf1 First\par Second\line Third \{braces\} and a back\\slash}";
    assert_eq!(
        to_text(rtf),
        "First\nSecond\nThird {braces} and a back\\slash"
    );
}

#[test]
fn reads_unicode_and_code_page_characters() {
    // \u233 is é; its fallback "e" is skipped. \'92 is a curly
    // apostrophe in Windows-1252, \'e9 is é. A surrogate pair (an
    // emoji, rare in lyrics) isn't a character on its own: dropped.
    let rtf = br"{\rtf1\uc1 Caf\u233e, it\'92s caf\'e9 \u-10179?\u-8704?}";
    assert_eq!(to_text(rtf), "Café, it’s café");
}

#[test]
fn skips_tables_and_ignorable_destinations() {
    let rtf =
        br"{\rtf1{\fonttbl{\f0 Arial;}}{\*\generator Riched20;}{\info{\title Not lyrics}}Words}";
    assert_eq!(to_text(rtf), "Words");
}

#[test]
fn empty_and_blank_documents_give_no_text() {
    assert_eq!(to_text(b""), "");
    assert_eq!(to_text(br"{\rtf1\par\par }"), "");
}

#[test]
fn reads_fonts_sizes_colors_and_alignment() {
    // A ProPresenter title slide: a big title, then a smaller, bold,
    // red author line in another font.
    let rtf =
        br"{\rtf1\ansi{\fonttbl\f0\fnil\fcharset0 HelveticaNeue;\f1\fnil\fcharset0 Georgia-Bold;}
{\colortbl;\red255\green255\blue255;\red255\green0\blue0;}
\pard\qc\f0\fs150 \cf1 Lord Most High\
\f1\fs60 \cf2 \b Don Harris\b0 }";
    let document = parse(rtf);
    assert_eq!(document.text, "Lord Most High\nDon Harris");
    assert_eq!(document.alignment, Some(Alignment::Center));
    assert_eq!(document.runs.len(), 2, "{:?}", document.runs);
    let title = &document.runs[0];
    assert_eq!(
        (title.start, title.end),
        (0, 15),
        "the line break joins the title"
    );
    assert_eq!(title.style.font.as_deref(), Some("HelveticaNeue"));
    assert_eq!(title.style.size, Some(75.0));
    assert_eq!(title.style.color, Some([255, 255, 255]));
    let author = &document.runs[1];
    assert_eq!(&document.text[author.start..author.end], "Don Harris");
    assert_eq!(author.style.font.as_deref(), Some("Georgia-Bold"));
    assert_eq!(author.style.size, Some(30.0));
    assert_eq!(author.style.color, Some([255, 0, 0]));
    assert!(author.style.bold && !title.style.bold);
}

#[test]
fn plain_resets_the_formatting_and_runs_cover_the_text() {
    let rtf = br"{\rtf1 \b\i\ul\strike\caps Loud \plain quiet}";
    let document = parse(rtf);
    assert_eq!(document.text, "Loud quiet");
    let loud = &document.runs[0].style;
    assert!(loud.bold && loud.italic && loud.underline && loud.strikethrough && loud.caps);
    assert_eq!(document.runs[1].style, RunStyle::default());
    assert_eq!(
        document.runs.last().map(|run| run.end),
        Some(document.text.len())
    );
}
