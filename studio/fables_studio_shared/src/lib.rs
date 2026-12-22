//! What crosses the wire between the studio's screens and its server: plain,
//! serializable descriptions of worlds, books and what was made from them.
//!
//! Each derives `JsonSchema` too, so the published RPC describes it and
//! `leptoskit rpc generate` writes it into every generated client.

use schemars::JsonSchema;
use serde::Deserialize;
use serde::Serialize;

/// The response returned by `GET /api/health`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Health {
	/// Whether the backend is ready to receive requests.
	pub ready: bool,
}

/// A world in brief: one card on the home screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WorldCard {
	/// The world's folder under `worlds/`, which every screen names it by.
	pub folder: String,
	pub name: String,
	/// The drawing style its books are made in.
	pub style: String,
	pub about: Option<String>,
}

/// A world in full: who lives there and which books are set there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WorldPage {
	pub card: WorldCard,
	/// The cast's names.
	pub cast: Vec<String>,
	pub stories: Vec<StoryCard>,
}

/// A book in brief.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct StoryCard {
	/// The book's folder under the world's `stories/`.
	pub folder: String,
	pub title: String,
}

/// A book in full: its world, its title and its script.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct StoryPage {
	pub world: WorldCard,
	pub card: StoryCard,
	/// The whole `story.md`.
	pub script: String,
}

/// What to make from a book. Each is what the matching `fables` command
/// makes, written under the repository's `out/`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub enum Make {
	/// Every page as a picture, and a contact sheet: `fables proofs`.
	Proofs,
	/// The camera plan as boards and a shot list: `fables storyboard`.
	Storyboard,
	/// A half-size, narrated landscape video: `fables video --preview`.
	Preview,
	/// The fixed-layout ePub and its store cover: `fables ebook`.
	Ebook,
	/// The KDP paperback PDFs: `fables print`.
	Print,
}

impl Make {
	/// Every kind, in the order the story screen offers them.
	pub const ALL: [Make; 5] = [
		Make::Proofs,
		Make::Storyboard,
		Make::Preview,
		Make::Ebook,
		Make::Print,
	];

	/// The button's label.
	pub fn label(self) -> &'static str {
		match self {
			Make::Proofs => "Proofs",
			Make::Storyboard => "Storyboard",
			Make::Preview => "Preview video",
			Make::Ebook => "ePub",
			Make::Print => "Print PDFs",
		}
	}
}

/// What one press of a make button asks for.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct MakeRequest {
	pub world: String,
	pub story: String,
	pub make: Make,
}

/// What was made: files to open and pictures to show, each a URL the
/// studio's server answers under `/out/`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Made {
	pub make: Make,
	/// How long it took, in seconds.
	pub seconds: f32,
	pub files: Vec<Link>,
	pub pictures: Vec<Link>,
	/// Text to read beside the pictures, such as a storyboard's shot list.
	pub notes: Option<String>,
}

/// A file under `out/`, by name and by URL.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct Link {
	/// The file's name, to show.
	pub label: String,
	/// Where the studio serves it, such as `/out/stinky/storybook/proofs/page-01.png`.
	pub href: String,
}
