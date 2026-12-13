//! The studio's building blocks: its type, cards, buttons and chips, and the
//! loading, empty and failed states every screen shares.
//!
//! Colours and faces are the CSS variables `assets/app.css` sets from the
//! books' own paper, ink and type; the class strings here are the only place
//! screens name them.

pub mod icon;
pub mod made;
pub mod make;
pub mod script;

use fables_studio_shared::Link;
use leptoskit::native::FocusRequest;
use leptoskit::native::Paint;
use leptoskit::native::PathData;
use leptoskit::native::VectorPath;
use leptoskit::native::ViewBox;
use leptoskit::native::aria::Current;
use leptoskit::native::aria::Role;
use leptoskit::prelude::Button;
use leptoskit::prelude::Element;
use leptoskit::prelude::GetUntracked;
use leptoskit::prelude::Heading;
use leptoskit::prelude::Image;
use leptoskit::prelude::Pressable;
use leptoskit::prelude::RwSignal;
use leptoskit::prelude::Set;
use leptoskit::prelude::Text;
use leptoskit::prelude::Vector;
use leptoskit::prelude::View;
use leptoskit::prelude::remember;

pub use self::icon::Icon;
pub use self::icon::icon;
use crate::routes::Home;
use crate::routes::Navigation;

/// A screen's title, in the books' title face.
pub const TITLE: &str =
	"font-[var(--display)] text-4xl md:text-5xl leading-tight text-[var(--ink)]";
/// A book's title, in the red of its cover.
pub const BOOK_TITLE: &str =
	"font-[var(--display)] text-4xl md:text-6xl leading-tight text-[var(--tomato)]";
/// The line under a book's title.
pub const SUBTITLE: &str = "text-xl font-bold leading-snug text-[var(--ink)]";
/// A section's title.
pub const SECTION: &str = "font-[var(--display)] text-[28px] leading-snug text-[var(--ink)]";
/// A card's title.
pub const CARD_TITLE: &str = "font-[var(--display)] text-[22px] leading-snug text-[var(--ink)]";
/// The title of something small inside a section: a button card, a page.
pub const SMALL_TITLE: &str = "font-[var(--display)] text-xl leading-snug text-[var(--ink)]";
/// The width the studio's frame keeps to, with room at its sides.
const PAGE_WIDTH: &str = "w-full max-w-[1080px] px-5 md:px-8";
/// A path under the repository, set as code.
pub const PATH: &str = "font-[var(--code)] text-[var(--ink-soft)]";
/// Words from a book, set to read.
pub const READING: &str = "text-lg leading-relaxed text-[var(--ink)]";
/// A paragraph under a title.
pub const LEAD: &str = "text-lg leading-relaxed text-[var(--ink-soft)]";
/// Reading text that sits behind a title.
pub const MUTED: &str = "text-base leading-relaxed text-[var(--ink-soft)]";
/// Small text beside something more important.
pub const META: &str = "text-[15px] leading-snug text-[var(--ink-soft)]";
/// The same size, bold, for a cue or a count; it takes its colour from
/// what is around it.
pub const META_STRONG: &str = "text-[15px] font-bold leading-snug";

/// The shape every card shares: soft corners, and a deeper bottom edge so
/// it sits on the page.
macro_rules! card_shape {
	() => {
		"rounded-3xl border-2 border-b-4 "
	};
}
/// The shape every button shares: a pill with a deeper bottom edge.
macro_rules! button_face {
	() => {
		"flex-row items-center justify-center gap-2 rounded-2xl border-2 border-b-4 text-base \
		 font-bold cursor-pointer transition-colors duration-150 "
	};
}

/// Small red words that take you somewhere on the page.
pub const LINK: &str = "rounded-lg text-[15px] font-bold leading-snug text-[var(--tomato-deep)] \
                        cursor-pointer hover:text-[var(--ink)]";

/// A paper card.
pub const CARD: &str = concat!(
	card_shape!(),
	"bg-[var(--card)] border-[var(--line)] p-5 md:p-6"
);
/// A card that opens something: it warms when pointed at, and `app.css`
/// lifts it (`test_id("lift")`).
pub const CARD_LINK: &str = concat!(
	card_shape!(),
	"bg-[var(--card)] border-[var(--line)] p-4 md:p-5 cursor-pointer hover:bg-[var(--card-hover)] \
	 transition-colors duration-150"
);
/// A card for one thing to make; its border and paper say what state it
/// is in.
pub const MAKE_CARD: &str = concat!(card_shape!(), "gap-3 p-5 md:p-6");
/// A flatter card inside a section, such as a page of the script.
pub const PAGE_CARD: &str =
	"gap-3 rounded-2xl border-2 border-[var(--line)] bg-[var(--card)] p-4 md:p-5";
/// The one thing to press first.
pub const BUTTON: &str = concat!(
	button_face!(),
	"border-[var(--tomato-deep)] bg-[var(--tomato)] px-4 py-2 text-white \
	 hover:bg-[var(--tomato-deep)]"
);
/// Every other button.
pub const BUTTON_QUIET: &str = concat!(
	button_face!(),
	"border-[var(--edge)] bg-[var(--card)] px-4 py-2 text-[var(--ink)] \
	 hover:border-[var(--tomato)]"
);

/// The page's frame: the studio's mark above, the screen in the middle, a
/// note on where things go below.
pub fn frame(navigation: &Navigation, screen: Element) -> Element {
	View()
		.class("min-h-screen flex-1 items-center font-[var(--body)] text-base")
		.class("text-[var(--ink)]")
		.child(
			View()
				.role(Role::Banner)
				.class(PAGE_WIDTH)
				.class("flex-row items-center pt-6 pb-2")
				.child(
					navigation
						.link(Home, "fables studio")
						.class("flex-row items-center gap-3 rounded-2xl py-1 pr-2")
						.child(badge(
							Icon::Book,
							"size-12 text-white",
							"text-[var(--tomato)]",
							"size-6",
						))
						.child(
							View()
								.child(
									Text("fables")
										.class("font-[var(--display)] text-3xl leading-none")
										.class("text-[var(--tomato)]"),
								)
								.child(
									Text("studio")
										.class("text-xs font-bold tracking-widest")
										.class("text-[var(--ink-soft)]"),
								),
						),
				),
		)
		.child(
			View()
				.role(Role::Main)
				.class(PAGE_WIDTH)
				.class("flex-1 gap-8 pt-4 pb-12")
				.child(screen),
		)
		.child(
			View()
				.role(Role::ContentInfo)
				.class(PAGE_WIDTH)
				.class("pb-8")
				.child(
					View()
						.class("flex-row items-center gap-2 border-t-2 border-[var(--line)] pt-5")
						.child(icon(Icon::Folder, "size-5 shrink-0 text-[var(--ink-soft)]"))
						.child(
							Text(
								"Everything you make is kept in the out folder beside the worlds, \
								 so it's here next time.",
							)
							.class(META)
							.class("min-w-0 shrink"),
						),
				),
		)
}

/// The soft, lumpy shape the books paint behind their folk, filled with the
/// text colour `class` gives it.
pub fn blob(class: &str) -> Element {
	let shape = PathData::parse(
		"M50 6C66 4 80 10 88 22C97 35 92 46 95 58C98 74 86 92 64 95C46 98 36 90 22 88C8 85 2 70 5 \
		 54C8 40 4 30 12 20C20 10 34 7 50 6Z",
	)
	.expect("the blob's path is valid");

	Vector(ViewBox::new(0.0, 0.0, 100.0, 100.0).expect("a positive size"))
		.path(VectorPath::new(shape).fill(Paint::CurrentColor))
		.aria_hidden(true)
		.class(class)
}

/// An icon on a blob, with a sparkle at its shoulder, as the books mark
/// their covers. `class` sizes it and colours the icon; `fill` colours the
/// blob; `mark` sizes the icon.
pub fn badge(mark: Icon, class: &str, fill: &str, size: &str) -> Element {
	View()
		.class("relative shrink-0 items-center justify-center")
		.class(class)
		.child(blob("absolute inset-0").class(fill))
		.child(icon(mark, "relative").class(size))
		.child(icon(
			Icon::Sparkle,
			"absolute -top-1 -right-1 size-3.5 text-[var(--sun)]",
		))
}

/// The way back up: each step a link and its label, then where you are.
pub fn breadcrumbs(steps: Vec<(Element, String)>, here: impl Into<String>) -> Element {
	let step = || {
		View()
			.role(Role::ListItem)
			.class("flex-row items-center gap-x-2")
	};
	let mut trail = View()
		.role(Role::List)
		.class("flex-row flex-wrap items-center gap-x-2 gap-y-1");

	for (link, label) in steps {
		trail = trail.child(
			step()
				.child(link.class(LINK).class("py-1").child(Text(label)))
				.child(Text("/").aria_hidden(true).class("text-[var(--edge)]")),
		);
	}

	View()
		.role(Role::Navigation)
		.aria_label("Breadcrumbs")
		.child(
			trail.child(
				step().child(
					Text(here.into())
						.aria_current(Current::Page)
						.class("shrink text-[15px] text-[var(--ink-soft)]"),
				),
			),
		)
}

/// A small rounded label, such as a world's drawing style.
pub fn chip(label: impl Into<String>, tone: Tone) -> Element {
	Text(label.into())
		.class("self-start rounded-full px-3 py-1 text-sm font-bold")
		.class(tone.class())
}

/// A smaller chip, to mark a line or a count.
pub fn tag(label: impl Into<String>, tone: Tone) -> Element {
	Text(label.into())
		.class("rounded-full px-2.5 py-0.5 text-sm font-bold")
		.class(tone.class())
		.test_id("nowrap")
}

/// A rounded tile with an icon in it, in `tone`'s colours, that heads a
/// card.
pub fn icon_tile(mark: Icon, tone: Tone) -> Element {
	tile(tone).child(icon(mark, "relative size-6"))
}

/// The same tile, its icon rocking while the thing it stands for is made.
pub fn working_tile(mark: Icon, tone: Tone) -> Element {
	tile(tone).child(icon(mark, "relative size-6").test_id("wobble"))
}

/// A blob in `tone`'s tint, as the books paint behind their folk, with
/// room for an icon in `tone`'s ink.
fn tile(tone: Tone) -> Element {
	View()
		.class("relative size-12 shrink-0 items-center justify-center")
		.class(tone.ink())
		.child(blob("absolute inset-0").class(tone.soft()))
}

/// How strongly a button asks to be pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emphasis {
	/// The tomato one: the thing to press first.
	First,
	/// Every other.
	Quiet,
}

impl Emphasis {
	fn class(self) -> &'static str {
		match self {
			Emphasis::First => BUTTON,
			Emphasis::Quiet => BUTTON_QUIET,
		}
	}

	/// Its icon's colour: white on tomato, tomato on paper.
	fn mark(self) -> &'static str {
		match self {
			Emphasis::First => "text-white",
			Emphasis::Quiet => "text-[var(--tomato)]",
		}
	}
}

/// A button with an icon after its words.
pub fn button(label: impl Into<String>, mark: Icon, emphasis: Emphasis) -> Element {
	Button(label.into())
		.class(emphasis.class())
		.child(icon(mark, "size-5").class(emphasis.mark()))
}

/// The tints chips, tiles and blank covers come in, from the books' pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
	Tomato,
	Moss,
	Sky,
	Sun,
	Plum,
	Plain,
}

impl Tone {
	/// The tint a drawing style is shown in, so a world keeps its colour from
	/// screen to screen.
	pub fn of_style(style: &str) -> Self {
		match style {
			"cartoon" => Tone::Tomato,
			"rubber-hose" | "crayon" | "soft-flat" => Tone::Moss,
			"anime" | "manga" | "clear-line" => Tone::Sky,
			"paper-theatre" | "cut-paper" | "mid-century" => Tone::Sun,
			"silhouette" | "chibi" => Tone::Plum,
			// A style the studio doesn't know yet still keeps one colour.
			other => Tone::pick(other),
		}
	}

	/// One of the five tints, chosen by `name`, the same each time.
	pub fn pick(name: &str) -> Self {
		[Tone::Tomato, Tone::Moss, Tone::Sky, Tone::Sun, Tone::Plum]
			[name.bytes().map(usize::from).sum::<usize>() % 5]
	}

	/// The ink alone, as a text colour.
	pub fn ink(self) -> &'static str {
		match self {
			Tone::Tomato => "text-[var(--tomato-deep)]",
			Tone::Moss => "text-[var(--moss)]",
			Tone::Sky => "text-[var(--sky)]",
			Tone::Sun => "text-[var(--sun)]",
			Tone::Plum => "text-[var(--plum)]",
			Tone::Plain => "text-[var(--ink-soft)]",
		}
	}

	/// Background and text colours, with the text at 4.5:1 or better.
	pub fn class(self) -> &'static str {
		match self {
			Tone::Tomato => "bg-[var(--tomato-soft)] text-[var(--tomato-deep)]",
			Tone::Moss => "bg-[var(--moss-soft)] text-[var(--moss)]",
			Tone::Sky => "bg-[var(--sky-soft)] text-[var(--sky)]",
			Tone::Sun => "bg-[var(--sun-soft)] text-[var(--sun)]",
			Tone::Plum => "bg-[var(--plum-soft)] text-[var(--plum)]",
			Tone::Plain => "bg-[var(--well)] text-[var(--ink-soft)]",
		}
	}

	/// The soft tint alone, as a text colour, for shapes drawn in it.
	pub fn soft(self) -> &'static str {
		match self {
			Tone::Tomato => "text-[var(--tomato-soft)]",
			Tone::Moss => "text-[var(--moss-soft)]",
			Tone::Sky => "text-[var(--sky-soft)]",
			Tone::Sun => "text-[var(--sun-soft)]",
			Tone::Plum => "text-[var(--plum-soft)]",
			Tone::Plain => "text-[var(--well)]",
		}
	}
}

/// A book's front cover. Before proofs are made, a blank cover in the books'
/// manner stands in: the title on cream paper, over a blob in `tone`,
/// with a few sparkles, tipped a little this way or that by its title so
/// a shelf of them isn't stiff. `alt` names the picture; without it the
/// cover is decoration, because the card around it already says what it is.
pub fn cover(
	cover: Option<Link>,
	title: &str,
	tone: Tone,
	size: Cover,
	alt: Option<String>,
) -> Element {
	// A long title steps down a size, so it stays inside its blob.
	let long = title.chars().count() > 14;
	let (size, type_size) = match (size, long) {
		(Cover::Card, false) => ("w-24 sm:w-40", "text-base sm:text-lg"),
		(Cover::Card, true) => ("w-24 sm:w-40", "text-sm sm:text-base"),
		(Cover::Feature, false) => ("w-28 sm:w-44", "text-lg sm:text-xl"),
		(Cover::Feature, true) => ("w-28 sm:w-44", "text-base sm:text-lg"),
		(Cover::Hero, false) => ("w-44 md:w-64", "text-2xl md:text-3xl"),
		(Cover::Hero, true) => ("w-44 md:w-64", "text-xl md:text-2xl"),
	};

	match cover {
		Some(link) => {
			let picture = match alt {
				Some(alt) => Image(link.href).accessibility_label(alt),
				None => Image(link.href).aria_hidden(true),
			};
			picture
				.class("self-start aspect-square rounded-2xl border-2 border-[var(--line)]")
				.class(size)
		}
		None => {
			let tilt = ["-rotate-3", "rotate-2", "-rotate-1", "rotate-3", "rotate-1"]
				[title.bytes().map(usize::from).sum::<usize>() % 5];
			// Sparkles crowd a small cover's title, so they come in at `md`.
			let sparkle = |place: &'static str| {
				icon(
					Icon::Sparkle,
					"absolute size-4 text-[var(--edge)] hidden md:flex",
				)
				.class(place)
			};
			View()
				.aria_hidden(true)
				.test_id("blank")
				.class("relative self-start aspect-square items-center justify-center rounded-2xl")
				.class("border-2 border-[var(--line)] bg-[var(--card)] p-3")
				.class(size)
				.child(blob("absolute inset-2").class(tone.soft()).class(tilt))
				.child(sparkle("top-2 right-3"))
				.child(sparkle("bottom-3 left-2"))
				.child(
					Text(title.to_owned())
						.class("relative px-[8%] text-center font-[var(--display)] leading-tight")
						.class("text-[var(--tomato)]")
						.class(tilt)
						.class(type_size),
				)
		}
	}
}

/// How big a cover shows: on a card on a shelf, on a card picked out from
/// the shelf, or atop a screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cover {
	Card,
	Feature,
	Hero,
}

/// What a card on a shelf shows: a cover, a title, what kind of thing it
/// is, a few words about it, and what opening it does.
pub struct Shelf {
	pub cover: Element,
	pub title: Element,
	pub kind: Option<Element>,
	pub about: Option<String>,
	/// A short line under the blurb, such as when it was last made.
	pub note: Option<String>,
	pub cue: String,
	/// `First` shows the cue as a button: the card most likely wanted.
	pub emphasis: Emphasis,
}

/// How a shelf of cards is laid out: two across on wider screens.
const SHELF: &str = "grid grid-cols-1 md:grid-cols-2 gap-5";

/// A shelf of cards.
pub fn shelf(cards: impl IntoIterator<Item = Element>) -> Element {
	View().role(Role::List).class(SHELF).children(cards)
}

/// A card on a shelf of worlds or books, opened by `link`.
pub fn shelf_card(link: Element, shelf: Shelf) -> Element {
	View().role(Role::ListItem).class("flex-1").child(
		link.class(CARD_LINK)
			.aria_description(shelf.about.clone().unwrap_or_default())
			.test_id("lift")
			.class("flex-1 flex-row gap-4 md:gap-5")
			.child(shelf.cover)
			.child(
				View()
					.class("flex-1 min-w-0 shrink gap-2")
					.child(shelf.title)
					.children(shelf.kind)
					.children(
						shelf
							.about
							.map(|about| Text(about).test_id("clamp").class(MUTED)),
					)
					.children(shelf.note.map(|note| Text(note).class(META)))
					.child(
						View().class("pt-1").child(match shelf.emphasis {
							// Drawn as a button: the card around it is what is
							// pressed.
							Emphasis::First => {
								View()
									.class(BUTTON)
									.class("self-start")
									.child(Text(shelf.cue))
									.child(
										icon(Icon::ArrowRight, "size-5")
											.class(Emphasis::First.mark()),
									)
							}
							Emphasis::Quiet => cue(shelf.cue),
						}),
					),
			),
	)
}

/// Small red words that say what pressing does, with an arrow.
pub fn cue(words: impl Into<String>) -> Element {
	View()
		.class("min-w-0 self-start flex-row items-center gap-1 text-[var(--tomato-deep)]")
		.child(
			Text(words.into())
				.class(META_STRONG)
				.class("min-w-0 shrink"),
		)
		.child(icon(Icon::ArrowRight, "size-4"))
}

/// A screen's title and the words under it.
pub fn heading(title: impl Into<String>, lead: Option<String>, arrival: Arrival) -> Element {
	View()
		.class("gap-3")
		.child(arrival.title(Heading(1, title.into()).class(TITLE)))
		.children(lead.map(|lead| Text(lead).class(LEAD).class("max-w-[680px]")))
}

/// Moves keyboard focus to a screen's title once its data has arrived, as
/// a new page load would, so a screen reader hears where it now is.
#[derive(Clone, Copy)]
pub struct Arrival {
	focus: FocusRequest,
	done: RwSignal<bool>,
}

impl Arrival {
	/// Call at the top of a screen, before it branches on its data, so the
	/// screen remembers it in the same place on every build.
	pub fn remember() -> Self {
		Arrival {
			focus: FocusRequest::new(),
			done: remember(|| false),
		}
	}

	/// `heading`, focusable from script, and focused the first time it shows.
	pub fn title(self, heading: Element) -> Element {
		// Read untracked: remembering the focus here must not re-run the
		// screen that is drawing the heading.
		if !self.done.get_untracked() {
			self.done.set(true);
			self.focus.request();
		}
		heading.tab_index(-1).focus_on(self.focus)
	}
}

/// What shows while a screen's data is on its way: `line` to say what is
/// opening, and grey shapes where the title and cards will be.
pub fn loading(line: impl Into<String>, cards: usize) -> Element {
	let bar = |class: &'static str| {
		View()
			.class("rounded-full bg-[var(--well)] animate-pulse")
			.class(class)
	};

	View()
		.class("gap-6")
		.test_id("skeleton")
		.aria_busy(true)
		.child(
			View()
				.class("flex-row items-center gap-2")
				.child(icon(
					Icon::Spinner,
					"size-5 text-[var(--tomato)] animate-spin",
				))
				.child(Text(line.into()).role(Role::Status).class(META)),
		)
		.child(bar("h-10 w-64"))
		.child(bar("h-5 w-full max-w-[560px]"))
		.child(View().class(SHELF).aria_hidden(true).children(
			(0..cards).map(|_| View().class("h-40 rounded-3xl bg-[var(--well)] animate-pulse")),
		))
}

/// A screen that couldn't be shown: what happened, the way `back` a step
/// where there is one, and the way back to the worlds.
pub fn trouble(
	navigation: &Navigation,
	title: &str,
	message: String,
	arrival: Arrival,
	back: Option<(Element, String)>,
) -> Element {
	// The way home is the button to press, unless there is a nearer one.
	let home = if back.is_some() {
		Emphasis::Quiet
	} else {
		Emphasis::First
	};

	View()
		.class(concat!(
			card_shape!(),
			"bg-[var(--card)] border-[var(--line)] p-6 md:p-10"
		))
		.class("w-full max-w-[760px] items-start gap-5")
		.child(badge(
			Icon::Book,
			"size-16 text-[var(--tomato-deep)]",
			Tone::Tomato.soft(),
			"size-7",
		))
		.child(arrival.title(Heading(1, title.to_owned()).class(TITLE)))
		.child(
			Text(message)
				.role(Role::Alert)
				.class(LEAD)
				.class("max-w-[620px]"),
		)
		.child(
			View()
				.class("flex-row flex-wrap gap-3")
				.children(back.map(|(link, label)| {
					link.class(BUTTON)
						.child(icon(Icon::ArrowLeft, "size-5").class(Emphasis::First.mark()))
						.child(Text(label))
				}))
				.child(
					navigation
						.link(Home, "See all the worlds")
						.class(home.class())
						.child(icon(Icon::ArrowLeft, "size-5").class(home.mark()))
						.child(Text("See all the worlds")),
				),
		)
}

/// `path`, able to break after each slash but not at its hyphens, so
/// `out/stinky-mcstinkbreath/` never splits a name.
pub fn path(path: &str) -> String {
	path.replace('-', "\u{2011}").replace('/', "/\u{200b}")
}

/// Names the browser tab after the screen.
pub fn tab_title(title: &str) {
	leptoskit_router::set_title(&format!("{title} · fables studio"));
}

/// Words for screen readers alone, such as a status the screen already
/// shows in pictures. `app.css` hides them from sight.
pub fn spoken(words: impl Into<String>) -> Element {
	Text(words.into()).test_id("spoken")
}

/// A link to a file the studio made, opened in a new tab: a picture or
/// notes to look at, or a file to download. leptoskit tells screen readers
/// it opens a new tab.
pub fn file_link(link: Link, emphasis: Emphasis) -> Element {
	let opens = made::opens_in_tab(&link);
	let (kind, verb) = if opens {
		(Icon::File, "Open")
	} else {
		(Icon::Download, "Download")
	};
	// "Contact sheet" reads "Open contact sheet"; "ePub" and "KDP" keep
	// their capitals.
	let mut chars = link.label.chars();
	let what = match (chars.next(), chars.next()) {
		(Some(first), Some(second)) if second.is_lowercase() => {
			first
				.to_lowercase()
				.chain(link.label.chars().skip(1))
				.collect()
		}
		_ => link.label.clone(),
	};
	let label = format!("{verb} {what}");

	let pressable = Pressable(label.clone()).href(link.href);
	let pressable = if opens {
		pressable.target(leptoskit::native::LinkTarget::NewTab)
	} else {
		pressable.download(link.file.clone())
	};
	pressable
		.class(emphasis.class())
		.class("min-w-0 max-w-full shrink")
		.child(icon(kind, "size-4").class(emphasis.mark()))
		.child(Text(label).class("min-w-0 shrink truncate text-[15px]"))
}
