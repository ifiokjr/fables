//! What a make button made, shown as a card: pages to look through or read,
//! storyboard boards and their shots, and files to open.

use fables_studio_shared::Link;
use fables_studio_shared::Made;
use fables_studio_shared::Make;
use fables_studio_shared::ScriptPage;
use fables_studio_shared::Shot;
use leptoskit::native::FocusRequest;
use leptoskit::native::LinkTarget;
use leptoskit::native::Reveal;
use leptoskit::native::ScrollAlign;
use leptoskit::native::aria::Role;
use leptoskit::prelude::Button;
use leptoskit::prelude::Element;
use leptoskit::prelude::Get;
use leptoskit::prelude::Heading;
use leptoskit::prelude::Image;
use leptoskit::prelude::Pressable;
use leptoskit::prelude::RwSignal;
use leptoskit::prelude::Set;
use leptoskit::prelude::Text;
use leptoskit::prelude::Update;
use leptoskit::prelude::View;
use leptoskit::prelude::remember;

use super::CARD;
use super::CARD_TITLE;
use super::Emphasis;
use super::Icon;
use super::META;
use super::META_STRONG;
use super::READING;
use super::SMALL_TITLE;
use super::Tone;
use super::button;
use super::file_link;
use super::icon;
use super::icon_tile;
use super::script::words;
use super::tag;

/// How many pages and shots show before "Show all".
const FIRST: usize = 6;

/// The icon and tint each kind of thing made is shown with.
pub fn look(make: Make) -> (Icon, Tone) {
	match make {
		Make::Proofs => (Icon::Pages, Tone::Tomato),
		Make::Storyboard => (Icon::Boards, Tone::Sky),
		Make::Preview => (Icon::Play, Tone::Plum),
		Make::Ebook => (Icon::Book, Tone::Moss),
		Make::Print => (Icon::Print, Tone::Sun),
	}
}

/// How the cards of things made are showing, kept across the screen's
/// rebuilds.
#[derive(Clone, Copy)]
pub struct Showing {
	/// The kinds showing every page or shot.
	pub expanded: RwSignal<Vec<Make>>,
	/// Whether the proofs are laid out to read through, one page under the
	/// next, rather than at a glance.
	pub reading: RwSignal<bool>,
}

/// Brings one card of things made into view and moves keyboard focus to
/// its title: after a press makes it, or "See it" asks for it.
#[derive(Clone, Copy)]
pub struct Spot {
	target: RwSignal<Option<Make>>,
	reveal: Reveal,
	focus: FocusRequest,
}

impl Spot {
	/// Call once, at the top of the screen.
	pub fn remember() -> Self {
		Spot {
			target: remember(|| None),
			reveal: Reveal::new(),
			focus: FocusRequest::new(),
		}
	}

	/// Scrolls to the card for `make` and focuses its title.
	pub fn go(self, make: Make) {
		// A make can finish after its screen has closed.
		self.target.try_set(Some(make));
		self.reveal.request();
		self.focus.request();
	}

	/// `section`, with `title` in it: the place `go(make)` brings into view.
	fn mark(self, make: Make, section: Element, title: Element) -> Element {
		if self.target.get() != Some(make) {
			return section.child(title);
		}
		section
			.reveal_on(self.reveal, ScrollAlign::Start)
			.child(title.tab_index(-1).focus_on(self.focus))
	}
}

/// A card for `made`, found at `spot`. `script` names the proofs' pages
/// for screen readers.
pub fn made(made: Made, showing: Showing, script: &[ScriptPage], spot: Spot) -> Element {
	let all = Toggle {
		expanded: showing.expanded,
		make: made.make,
		showing_all: showing.expanded.get().contains(&made.make),
	};
	let (mark, tone) = look(made.make);
	let story_pages = made
		.pictures
		.iter()
		.filter(|link| link.page.is_some())
		.count();
	let count = match made.make {
		Make::Proofs => {
			Some(format!(
				"{story_pages} story pages, {} pictures in all",
				made.pictures.len()
			))
		}
		Make::Storyboard => Some(format!("{} boards", made.pictures.len())),
		_ => None,
	};
	let when = if made.behind {
		format!("Made {}, before the script last changed", made.when)
	} else {
		format!("Made {}", made.when)
	};
	let meta = count.map_or_else(|| when.clone(), |count| format!("{count} · {when}"));
	// The ePub, the print PDFs and the video are what get handed on, so
	// the first file to download from them is the button to press. Their
	// pictures, such as the store cover, are files to open beside it.
	let deliverable = !matches!(made.make, Make::Proofs | Make::Storyboard);
	let mut files = made.files.clone();
	if deliverable {
		files.extend(made.pictures.iter().cloned());
	}
	// Files to download come first; of the print PDFs, the interior, which
	// is the book itself.
	files.sort_by_key(|link| (opens_in_tab(link), link.label != "Interior PDF"));
	let first = (deliverable && files.first().is_some_and(|link| !opens_in_tab(link))).then_some(0);

	let card = View().class(CARD).class("gap-5").test_id("made").child(
		View()
			.class("flex-row flex-wrap items-center gap-x-3 gap-y-3")
			.child(icon_tile(mark, tone))
			.child(
				spot.mark(
					made.make,
					View().class("flex-1 min-w-[220px] gap-1"),
					Heading(3, made.make.label()).class(CARD_TITLE),
				)
				.child(Text(meta).class(META)),
			)
			.child(
				View()
					.class("min-w-0 shrink flex-row flex-wrap gap-2")
					.children(files.into_iter().enumerate().map(|(index, link)| {
						let emphasis = if Some(index) == first {
							Emphasis::First
						} else {
							Emphasis::Quiet
						};
						file_link(link, emphasis)
					})),
			),
	);

	match made.make {
		Make::Proofs => card.child(pages(&made.pictures, script, all, showing.reading)),
		Make::Storyboard => {
			card.child(boards(&made.pictures))
				.children((!made.shots.is_empty()).then(|| shots(&made.shots, all)))
		}
		_ => card,
	}
}

/// Whether `link` is something to look at, opened in a tab, rather than a
/// file to download.
pub fn opens_in_tab(link: &Link) -> bool {
	[".md", ".txt", ".png", ".jpg"]
		.iter()
		.any(|end| link.file.ends_with(end))
}

/// A picture that opens full size in a new tab. `width` sizes it, where its
/// column doesn't.
fn full_size(link: Link, name: &str, width: &str) -> Element {
	Pressable(format!("{}, full size", name.trim_end_matches('.')))
		.href(link.href.clone())
		.target(LinkTarget::NewTab)
		.class("self-start rounded-2xl cursor-pointer")
		.class(width)
		.child(
			// The link around it is named for it.
			Image(link.href)
				.aria_hidden(true)
				.class("w-full rounded-2xl border-2 border-[var(--line)]"),
		)
}

/// What a proof shows, for whoever can't see it: a story page's words, or
/// the name of the page around them.
fn describe(link: &Link, script: &[ScriptPage]) -> String {
	link.page
		.and_then(|page| script.get(page.checked_sub(1)?))
		.map(words)
		.filter(|words| !words.is_empty())
		.map_or_else(
			|| link.label.clone(),
			|words| format!("{}: {words}", link.label),
		)
}

/// The book's pages: at a glance, the first few unless `showing_all`, or
/// all of them one under the next with their words, to read through.
fn pages(
	pictures: &[Link],
	script: &[ScriptPage],
	all: Toggle,
	reading: RwSignal<bool>,
) -> Element {
	let through = reading.get();
	let shown = if all.showing_all || through {
		pictures.len()
	} else {
		FIRST
	};
	let layout = View()
		.class(
			"self-start flex-row rounded-full border-2 border-[var(--edge)] bg-[var(--card)] p-1",
		)
		.role(Role::Group)
		.aria_label("Show the pages")
		.child(way(reading, false, "At a glance", Icon::Pages))
		.child(way(reading, true, "Read it through", Icon::Column));

	let list = View()
		.id(all.id())
		.role(Role::List)
		.class(if through {
			"w-full max-w-[640px] self-center gap-8"
		} else {
			"grid grid-cols-2 md:grid-cols-3 gap-4"
		})
		.children(pictures.iter().take(shown).map(|link| {
			let name = describe(link, script);
			let item = View().role(Role::ListItem).class("gap-2");
			if through {
				// The words show under the picture, so its name needn't
				// say them again.
				let said = name.split_once(": ").map(|(_, words)| words.to_owned());
				item.child(full_size(link.clone(), &link.label, "w-full"))
					.child(Text(link.label.clone()).class(META).class("font-bold"))
					.children(said.map(|words| Text(words).class(READING)))
			} else {
				item.child(full_size(link.clone(), &name, "w-full aspect-square"))
					.child(Text(link.label.clone()).class(META))
			}
		}));

	View()
		.class("gap-4")
		.child(layout)
		.child(list)
		.children((!through && pictures.len() > FIRST).then(|| more(all, pictures.len(), "pages")))
}

/// One of the two ways to lay out the proofs, pressed when it is the one
/// showing.
fn way(reading: RwSignal<bool>, through: bool, label: &str, mark: Icon) -> Element {
	let on = reading.get() == through;

	Button(label.to_owned())
		.aria_pressed(on)
		.on_press(move || reading.set(through))
		.class("flex-row items-center gap-2 rounded-full px-3 py-1.5 cursor-pointer")
		.class("transition-colors duration-150")
		.class(META_STRONG)
		.class(if on {
			"bg-[var(--tomato)] text-white"
		} else {
			"text-[var(--ink)] hover:bg-[var(--tomato-soft)]"
		})
		.child(icon(mark, "size-4"))
}

/// The storyboard's boards, side by side at their own shape, each opening
/// full size.
fn boards(pictures: &[Link]) -> Element {
	let total = pictures.len();

	View()
		.role(Role::List)
		.class("grid grid-cols-2 md:grid-cols-3 gap-4 items-start")
		.children(pictures.iter().cloned().map(move |link| {
			let name = format!("{} of {total}", link.label);
			View()
				.role(Role::ListItem)
				.class("gap-2")
				.child(full_size(link, &name, "w-full"))
				.child(Text(name).class(META))
		}))
}

/// The storyboard's shot list: when each shot comes, how long it holds, how
/// wide it is and what is said.
fn shots(shots: &[Shot], all: Toggle) -> Element {
	let shown = if all.showing_all { shots.len() } else { FIRST };

	View()
		.class("gap-3")
		.child(Heading(4, format!("Shot list, {} shots", shots.len())).class(SMALL_TITLE))
		.child(
			View()
				.id(all.id())
				.role(Role::List)
				.class("gap-2")
				.children(shots.iter().take(shown).enumerate().map(|(index, shot)| {
					View()
						.role(Role::ListItem)
						.class("flex-row gap-3 rounded-2xl bg-[var(--paper)] p-3")
						.child(
							Text(format!("{}", index + 1))
								.class("w-8 font-[var(--display)] text-lg text-[var(--ink-soft)]"),
						)
						.child(
							View()
								.class("flex-1 min-w-0 gap-1")
								.child(
									View()
										.class("flex-row flex-wrap items-center gap-2")
										.child(
											Text(format!("At {}, for {}", shot.at, shot.length))
												.class(META)
												.class("tabular-nums"),
										)
										.children(
											shot.framing
												.clone()
												.map(|framing| tag(framing, Tone::Sky)),
										),
								)
								.child(
									Text(shot.spoken.clone())
										.class("text-base leading-relaxed text-[var(--ink)]"),
								),
						)
				})),
		)
		.children((shots.len() > FIRST).then(|| more(all, shots.len(), "shots")))
}

/// Whether a card shows all its pages or shots, and how to change that.
#[derive(Clone, Copy)]
struct Toggle {
	expanded: RwSignal<Vec<Make>>,
	make: Make,
	showing_all: bool,
}

impl Toggle {
	/// The id of the list it opens, for `aria-controls`.
	fn id(self) -> &'static str {
		match self.make {
			Make::Storyboard => "shots",
			_ => "pages",
		}
	}
}

/// "Show all 30 pages", or "Show fewer" once they are.
fn more(all: Toggle, total: usize, what: &str) -> Element {
	let Toggle {
		expanded,
		make,
		showing_all,
	} = all;
	let label = if showing_all {
		"Show fewer".to_owned()
	} else {
		format!("Show all {total} {what}")
	};

	button(
		label,
		if showing_all {
			Icon::ChevronUp
		} else {
			Icon::ChevronDown
		},
		Emphasis::Quiet,
	)
	.aria_expanded(showing_all)
	.aria_controls([all.id()])
	.on_press(move || {
		expanded.update(|kinds| {
			if showing_all {
				kinds.retain(|kind| *kind != make);
			} else {
				kinds.push(make);
			}
		});
	})
	.class("self-start")
}
