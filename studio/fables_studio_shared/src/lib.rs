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
	/// How many books are set there.
	pub books: usize,
	/// The front cover of its first book with proofs made, to show on its card.
	pub cover: Option<Link>,
	/// The book something was last made from, if any.
	pub latest: Option<StoryCard>,
	/// Its books' titles.
	pub titles: Vec<String>,
	/// The folder of its book, when it has only one, so its card can open
	/// that book straight away.
	pub only: Option<String>,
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
	pub subtitle: Option<String>,
	/// The back-cover blurb, if the script has one.
	pub blurb: Option<String>,
	/// Its front cover, once proofs have been made.
	pub cover: Option<Link>,
	/// When something was last made from it, in seconds since 1970.
	pub made_at: Option<u64>,
	/// The same, in words: "3 hours ago".
	pub made_when: Option<String>,
}

/// A book in full: its world, its title and its script.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StoryPage {
	pub world: WorldCard,
	pub card: StoryCard,
	pub author: String,
	pub dedication: Option<String>,
	pub moral: Option<String>,
	/// Its script, page by page, as the fables library reads it.
	pub pages: Vec<ScriptPage>,
	/// What has been made from it before: the latest of each kind found
	/// under `out/`.
	pub made: Vec<Made>,
	/// What is being made from it right now, if anything, and for how long
	/// so far: a press from another tab, or from before a reload.
	pub making: Option<(Make, u32)>,
}

/// One page of a script: where it happens, and what happens there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ScriptPage {
	/// The setting, such as `bedroom night`.
	pub setting: String,
	pub lines: Vec<ScriptLine>,
}

/// A line of a page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum ScriptLine {
	/// Words read aloud, and whether only the book or only the video has them.
	Words { text: String, only: Option<Only> },
	/// A stage direction. `@stinky x=0.3 grin` is Stinky (`who`, by their
	/// name in the cast), doing `grin`, at `x=0.3`. Other directions, such
	/// as a pause or a sound, are `doing` alone, as written.
	Direction {
		who: Option<String>,
		doing: String,
		at: Option<String>,
	},
}

/// Words only one of the book and the video has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum Only {
	Book,
	Video,
}

/// One shot of a storyboard's shot list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Shot {
	/// When it starts, such as `4.7s`.
	pub at: String,
	/// How long it holds.
	pub length: String,
	/// How wide the camera is: `wide`, `medium`…
	pub framing: Option<String>,
	/// What is said over it.
	pub spoken: String,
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

	/// What pressing it makes, in a line.
	pub fn about(self) -> &'static str {
		match self {
			Make::Proofs => "Every page as a picture, to read the book through.",
			Make::Storyboard => "The camera plan as boards, with a shot list.",
			Make::Preview => "A half-size cartoon with voices, to watch.",
			Make::Ebook => "A fixed-layout ebook and its store cover.",
			Make::Print => "Paperback interior and cover PDFs for KDP.",
		}
	}

	/// About how long it takes.
	pub fn takes(self) -> &'static str {
		match self {
			Make::Proofs | Make::Storyboard | Make::Ebook => "a few seconds",
			Make::Print => "about ten seconds",
			Make::Preview => "a few minutes",
		}
	}

	/// The kind's name inside a sentence: "Making the ePub", "the print PDFs".
	pub fn noun(self) -> &'static str {
		match self {
			Make::Proofs => "proofs",
			Make::Storyboard => "storyboard",
			Make::Preview => "preview video",
			Make::Ebook => "ePub",
			Make::Print => "print PDFs",
		}
	}

	/// The folder under a book's `out/` directory it writes to.
	pub fn folder(self) -> &'static str {
		match self {
			Make::Proofs => "proofs",
			Make::Storyboard => "storyboard",
			Make::Preview => "video",
			Make::Ebook => "ebook",
			Make::Print => "print",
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
	/// When it was made, in words, as of the answer: "just now", "3 hours ago".
	pub when: String,
	/// Whether the script has changed since, so it is behind.
	pub behind: bool,
	/// Where it was written, such as `out/stinky/riso/proofs/`.
	pub folder: String,
	pub files: Vec<Link>,
	pub pictures: Vec<Link>,
	/// A storyboard's shots, in film order.
	pub shots: Vec<Shot>,
}

/// A file under `out/`, by name and by URL.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct Link {
	/// What the file is, to show: "Interior PDF", "Page 4".
	pub label: String,
	/// The file's own name.
	pub file: String,
	/// The page of the story it shows, counted from 1, if it is one.
	pub page: Option<usize>,
	/// Where the studio serves it, such as `/out/stinky/storybook/proofs/page-01.png`.
	pub href: String,
}
