//! Playlist files.

use crate::proto::{Color, Cue, Url, Uuid};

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
