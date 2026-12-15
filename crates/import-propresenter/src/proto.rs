//! The parts of ProPresenter 7's file format that the import reads.
//!
//! ProPresenter 7 stores songs and playlists as protocol buffers. These
//! messages are written out by hand from the community's reverse-engineered
//! `.proto` files (<https://github.com/greyshirtguy/ProPresenter7-Proto>,
//! MIT License, Copyright (c) 2023 greyshirtguy), keeping each message's
//! name and field numbers. Fields we don't need are left out: a protocol
//! buffer reader skips fields it doesn't know, so this reads whole files
//! (ADR-0007).

/// `rv.data.UUID`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Uuid {
    #[prost(string, tag = "1")]
    pub string: String,
}

/// `rv.data.Color`: each channel 0.0–1.0.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Color {
    #[prost(float, tag = "1")]
    pub red: f32,
    #[prost(float, tag = "2")]
    pub green: f32,
    #[prost(float, tag = "3")]
    pub blue: f32,
    #[prost(float, tag = "4")]
    pub alpha: f32,
}

/// `rv.data.URL`: where a file is.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Url {
    /// A full URL, such as `file:///Users/me/Documents/ProPresenter/Libraries/Default/Song.pro`.
    #[prost(string, tag = "1")]
    pub absolute_string: String,
    #[prost(string, tag = "2")]
    pub relative_path: String,
}

/// `rv.data.Presentation`: one song (a `.pro` file).
#[derive(Clone, PartialEq, prost::Message)]
pub struct Presentation {
    #[prost(string, tag = "3")]
    pub name: String,
    #[prost(message, optional, tag = "10")]
    pub selected_arrangement: Option<Uuid>,
    #[prost(message, repeated, tag = "11")]
    pub arrangements: Vec<Arrangement>,
    #[prost(message, repeated, tag = "12")]
    pub cue_groups: Vec<CueGroup>,
    #[prost(message, repeated, tag = "13")]
    pub cues: Vec<Cue>,
    #[prost(message, optional, tag = "14")]
    pub ccli: Option<Ccli>,
}

/// `rv.data.Presentation.Arrangement`: an order of groups (V1 C V2 C …).
#[derive(Clone, PartialEq, prost::Message)]
pub struct Arrangement {
    #[prost(message, optional, tag = "1")]
    pub uuid: Option<Uuid>,
    #[prost(string, tag = "2")]
    pub name: String,
    #[prost(message, repeated, tag = "3")]
    pub group_identifiers: Vec<Uuid>,
}

/// `rv.data.Presentation.CueGroup`: a group (Verse 1, Chorus) and its slides.
#[derive(Clone, PartialEq, prost::Message)]
pub struct CueGroup {
    #[prost(message, optional, tag = "1")]
    pub group: Option<Group>,
    #[prost(message, repeated, tag = "2")]
    pub cue_identifiers: Vec<Uuid>,
}

/// `rv.data.Group`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Group {
    #[prost(message, optional, tag = "1")]
    pub uuid: Option<Uuid>,
    #[prost(string, tag = "2")]
    pub name: String,
    #[prost(message, optional, tag = "3")]
    pub color: Option<Color>,
}

/// `rv.data.Presentation.CCLI`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Ccli {
    #[prost(string, tag = "1")]
    pub author: String,
    #[prost(string, tag = "2")]
    pub artist_credits: String,
    #[prost(string, tag = "4")]
    pub publisher: String,
    #[prost(uint32, tag = "5")]
    pub copyright_year: u32,
    #[prost(uint32, tag = "6")]
    pub song_number: u32,
}

/// `rv.data.Cue`: one slide, as a list of actions.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Cue {
    #[prost(message, optional, tag = "1")]
    pub uuid: Option<Uuid>,
    #[prost(string, tag = "2")]
    pub name: String,
    #[prost(message, repeated, tag = "10")]
    pub actions: Vec<Action>,
    /// ProPresenter writes `true` for every enabled slide; a disabled one
    /// leaves it out (so it reads as `false`).
    #[prost(bool, tag = "12")]
    pub is_enabled: bool,
}

/// `rv.data.Action`. Only the slide and media kinds are read (they are
/// fields of a `oneof` in the `.proto`, which on the wire are plain fields).
#[derive(Clone, PartialEq, prost::Message)]
pub struct Action {
    /// `rv.data.Action.MediaType`: a picture, video or audio; only noticed,
    /// so it can be reported.
    #[prost(message, optional, tag = "20")]
    pub media: Option<Empty>,
    #[prost(message, optional, tag = "23")]
    pub slide: Option<SlideType>,
}

/// A message whose contents aren't read.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Empty {}

/// `rv.data.Action.SlideType`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct SlideType {
    #[prost(message, optional, tag = "2")]
    pub presentation: Option<PresentationSlide>,
}

/// `rv.data.PresentationSlide`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct PresentationSlide {
    #[prost(message, optional, tag = "1")]
    pub base_slide: Option<Slide>,
}

/// `rv.data.Slide`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Slide {
    #[prost(message, repeated, tag = "1")]
    pub elements: Vec<SlideElement>,
    #[prost(bool, tag = "4")]
    pub draws_background_color: bool,
    #[prost(message, optional, tag = "5")]
    pub background_color: Option<Color>,
    /// The slide's size in ProPresenter (usually 1920 × 1080).
    #[prost(message, optional, tag = "6")]
    pub size: Option<Size>,
}

/// `rv.data.Graphics.Rect`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Rect {
    #[prost(message, optional, tag = "1")]
    pub origin: Option<Point>,
    #[prost(message, optional, tag = "2")]
    pub size: Option<Size>,
}

/// `rv.data.Graphics.Point`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Point {
    #[prost(double, tag = "1")]
    pub x: f64,
    #[prost(double, tag = "2")]
    pub y: f64,
}

/// `rv.data.Graphics.Size`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Size {
    #[prost(double, tag = "1")]
    pub width: f64,
    #[prost(double, tag = "2")]
    pub height: f64,
}

/// `rv.data.Graphics.EdgeInsets`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct EdgeInsets {
    #[prost(double, tag = "1")]
    pub left: f64,
    #[prost(double, tag = "2")]
    pub right: f64,
    #[prost(double, tag = "3")]
    pub top: f64,
    #[prost(double, tag = "4")]
    pub bottom: f64,
}

/// `rv.data.Graphics.Fill`: a solid color, or a gradient or media (only
/// noticed, to report).
#[derive(Clone, PartialEq, prost::Message)]
pub struct Fill {
    #[prost(message, optional, tag = "1")]
    pub color: Option<Color>,
    #[prost(message, optional, tag = "2")]
    pub gradient: Option<Empty>,
    #[prost(message, optional, tag = "3")]
    pub media: Option<Empty>,
    #[prost(bool, tag = "4")]
    pub enable: bool,
}

/// `rv.data.Graphics.Stroke`: an outline.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Stroke {
    /// 0 solid, 1 square dashes, 2 short dashes, 3 long dashes.
    #[prost(int32, tag = "1")]
    pub style: i32,
    #[prost(double, tag = "2")]
    pub width: f64,
    #[prost(message, optional, tag = "3")]
    pub color: Option<Color>,
    #[prost(bool, tag = "5")]
    pub enable: bool,
}

/// `rv.data.Graphics.Shadow`: only whether it is on.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Shadow {
    #[prost(bool, tag = "7")]
    pub enable: bool,
}

/// `rv.data.Slide.Element`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct SlideElement {
    #[prost(message, optional, tag = "1")]
    pub element: Option<GraphicsElement>,
}

/// `rv.data.Graphics.Element`: a box on a slide.
#[derive(Clone, PartialEq, prost::Message)]
pub struct GraphicsElement {
    #[prost(string, tag = "2")]
    pub name: String,
    /// Where it is, in slide units (see [`Slide::size`]).
    #[prost(message, optional, tag = "3")]
    pub bounds: Option<Rect>,
    /// Degrees.
    #[prost(double, tag = "4")]
    pub rotation: f64,
    /// 0.0–1.0.
    #[prost(double, tag = "5")]
    pub opacity: f64,
    /// Background.
    #[prost(message, optional, tag = "9")]
    pub fill: Option<Fill>,
    /// Outline.
    #[prost(message, optional, tag = "10")]
    pub stroke: Option<Stroke>,
    #[prost(message, optional, tag = "11")]
    pub shadow: Option<Shadow>,
    #[prost(message, optional, tag = "13")]
    pub text: Option<Text>,
    #[prost(bool, tag = "16")]
    pub hidden: bool,
}

/// `rv.data.Graphics.Text`: the text as an RTF document, and how it sits
/// in its box.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Text {
    /// The style typed text gets; the RTF holds what the text looks like.
    #[prost(message, optional, tag = "3")]
    pub attributes: Option<Attributes>,
    #[prost(message, optional, tag = "4")]
    pub shadow: Option<Shadow>,
    #[prost(bytes = "vec", tag = "5")]
    pub rtf_data: Vec<u8>,
    /// 0 top, 1 middle, 2 bottom.
    #[prost(int32, tag = "6")]
    pub vertical_alignment: i32,
    /// 0 none, 1 grow the box, 2 shrink the text to fit, 3 grow it to
    /// fill, 4 both.
    #[prost(int32, tag = "7")]
    pub scale_behavior: i32,
    #[prost(message, optional, tag = "8")]
    pub margins: Option<EdgeInsets>,
}

/// `rv.data.Graphics.Text.Attributes`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Attributes {
    #[prost(message, optional, tag = "1")]
    pub font: Option<Font>,
    /// 0 none, 1 all caps, 2 small caps, 3 title case, 4 start case.
    #[prost(int32, tag = "2")]
    pub capitalization: i32,
    #[prost(message, optional, tag = "3")]
    pub text_solid_fill: Option<Color>,
    #[prost(message, optional, tag = "6")]
    pub paragraph_style: Option<Paragraph>,
    /// An outline around the letters.
    #[prost(double, tag = "11")]
    pub stroke_width: f64,
}

/// `rv.data.Graphics.Text.Attributes.Font`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Font {
    /// PostScript name, e.g. "HelveticaNeue-Bold".
    #[prost(string, tag = "1")]
    pub name: String,
    #[prost(double, tag = "2")]
    pub size: f64,
    #[prost(bool, tag = "4")]
    pub italic: bool,
    #[prost(bool, tag = "8")]
    pub bold: bool,
    /// Family name, e.g. "Helvetica Neue".
    #[prost(string, tag = "9")]
    pub family: String,
    /// Face name, e.g. "Bold".
    #[prost(string, tag = "10")]
    pub face: String,
}

/// `rv.data.Graphics.Text.Attributes.Paragraph`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Paragraph {
    /// 0 left, 1 right, 2 center, 3 justified, 4 natural (left).
    #[prost(int32, tag = "1")]
    pub alignment: i32,
    #[prost(double, tag = "5")]
    pub line_height_multiple: f64,
    #[prost(double, tag = "8")]
    pub line_spacing: f64,
}

/// `rv.data.PlaylistDocument`: a whole playlist file.
#[derive(Clone, PartialEq, prost::Message)]
pub struct PlaylistDocument {
    #[prost(message, optional, tag = "3")]
    pub root_node: Option<Playlist>,
}

/// `rv.data.Playlist`: a playlist, or a folder of playlists.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Playlist {
    #[prost(string, tag = "2")]
    pub name: String,
    /// Child playlists (a folder).
    #[prost(message, optional, tag = "12")]
    pub playlists: Option<PlaylistArray>,
    /// The playlist's entries.
    #[prost(message, optional, tag = "13")]
    pub items: Option<PlaylistItems>,
}

/// `rv.data.Playlist.PlaylistArray`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct PlaylistArray {
    #[prost(message, repeated, tag = "1")]
    pub playlists: Vec<Playlist>,
}

/// `rv.data.Playlist.PlaylistItems`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct PlaylistItems {
    #[prost(message, repeated, tag = "1")]
    pub items: Vec<PlaylistItem>,
}

/// `rv.data.PlaylistItem`: one entry of a playlist.
#[derive(Clone, PartialEq, prost::Message)]
pub struct PlaylistItem {
    #[prost(string, tag = "2")]
    pub name: String,
    #[prost(message, optional, tag = "3")]
    pub header: Option<Header>,
    #[prost(message, optional, tag = "4")]
    pub presentation: Option<PlaylistPresentation>,
    /// A single slide placed in the playlist (not part of a song).
    #[prost(message, optional, tag = "5")]
    pub cue: Option<Cue>,
    #[prost(message, optional, tag = "6")]
    pub planning_center: Option<PlanningCenter>,
    #[prost(message, optional, tag = "8")]
    pub placeholder: Option<Placeholder>,
}

/// `rv.data.PlaylistItem.Header`: a colored section header.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Header {
    #[prost(message, optional, tag = "1")]
    pub color: Option<Color>,
}

/// `rv.data.PlaylistItem.Presentation`: a song in the playlist.
#[derive(Clone, PartialEq, prost::Message)]
pub struct PlaylistPresentation {
    #[prost(message, optional, tag = "1")]
    pub document_path: Option<Url>,
    /// The arrangement chosen for this playlist entry, if any.
    #[prost(message, optional, tag = "2")]
    pub arrangement: Option<Uuid>,
}

/// `rv.data.PlaylistItem.PlanningCenter`: a Planning Center entry, and
/// the ProPresenter item linked to it.
#[derive(Clone, PartialEq, prost::Message)]
pub struct PlanningCenter {
    #[prost(message, optional, boxed, tag = "2")]
    pub linked_data: Option<Box<PlaylistItem>>,
}

/// `rv.data.PlaylistItem.Placeholder`: a placeholder, and the item put in
/// it (if any).
#[derive(Clone, PartialEq, prost::Message)]
pub struct Placeholder {
    #[prost(message, optional, boxed, tag = "1")]
    pub linked_data: Option<Box<PlaylistItem>>,
}
