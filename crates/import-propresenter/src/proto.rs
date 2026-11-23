//! The parts of ProPresenter 7's file format that the import reads.
//!
//! ProPresenter 7 stores songs and playlists as protocol buffers. These
//! messages are written out by hand from the community's reverse-engineered
//! `.proto` files (<https://github.com/greyshirtguy/ProPresenter7-Proto>,
//! MIT License, Copyright (c) 2023 greyshirtguy), keeping each message's
//! name and field numbers. Fields we don't need are left out: a protocol
//! buffer reader skips fields it doesn't know, so this reads whole files
//! (ADR-0016).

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
}

/// `rv.data.Slide.Element`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct SlideElement {
    #[prost(message, optional, tag = "1")]
    pub element: Option<GraphicsElement>,
}

/// `rv.data.Graphics.Element`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct GraphicsElement {
    #[prost(string, tag = "2")]
    pub name: String,
    #[prost(message, optional, tag = "13")]
    pub text: Option<Text>,
}

/// `rv.data.Graphics.Text`: the text as an RTF document.
#[derive(Clone, PartialEq, prost::Message)]
pub struct Text {
    #[prost(bytes = "vec", tag = "5")]
    pub rtf_data: Vec<u8>,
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
