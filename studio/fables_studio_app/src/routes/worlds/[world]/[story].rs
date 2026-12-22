//! `/worlds/<world>/<story>`: one book, what can be made from it and what
//! has been, and its script.

use std::time::Duration;

use fables_studio_shared::ScriptPage;
use fables_studio_shared::StoryPage;
use leptoskit::native::FocusRequest;
use leptoskit::native::Reveal;
use leptoskit::native::ScrollAlign;
use leptoskit::prelude::Element;
use leptoskit::prelude::Get;
use leptoskit::prelude::Heading;
use leptoskit::prelude::RwSignal;
use leptoskit::prelude::Set;
use leptoskit::prelude::Text;
use leptoskit::prelude::Update;
use leptoskit::prelude::View;
use leptoskit::prelude::component;
use leptoskit::prelude::remember;
use leptoskit::query::QueryObserverOptions;
use leptoskit::query::RefetchInterval;
use leptoskit::query::use_query_client;
use leptoskit::query::use_query_with;
use leptoskit_router::Route;

use crate::api::story_scope;
use crate::api::when_mounted;
use crate::components::Arrival;
use crate::components::BOOK_TITLE;
use crate::components::CARD;
use crate::components::Cover;
use crate::components::Emphasis;
use crate::components::Icon;
use crate::components::LEAD;
use crate::components::META;
use crate::components::MUTED;
use crate::components::PATH;
use crate::components::SECTION;
use crate::components::SUBTITLE;
use crate::components::Tone;
use crate::components::breadcrumbs;
use crate::components::button;
use crate::components::cover;
use crate::components::loading;
use crate::components::made::Showing;
use crate::components::made::Spot;
use crate::components::made::made as made_card;
use crate::components::make::Book;
use crate::components::make::Maker;
use crate::components::make::section as make_section;
use crate::components::path;
use crate::components::script::script;
use crate::components::tab_title;
use crate::components::trouble;
use crate::routes::Home;
use crate::routes::Navigation;
use crate::routes::World;

/// A book, by its world's folder and its own.
#[derive(Route, Clone, Debug, PartialEq)]
pub struct Story {
	pub world: String,
	pub story: String,
}

/// What the screen keeps between its rebuilds.
#[derive(Clone, Copy)]
struct Desk {
	maker: Maker,
	/// How the cards of things made are showing.
	showing: Showing,
	/// Brings a card of things made into view and focuses its title.
	spot: Spot,
	/// Whether the script is open.
	script: RwSignal<bool>,
	/// Brings the script into view and focuses its title.
	to_script: Reveal,
	script_title: FocusRequest,
}

/// The book's cover and title, the make cards and what they made, then its
/// script.
#[component]
pub fn Page(route: &Story, navigation: &Navigation) -> Element {
	let arrival = Arrival::remember();
	let spot = Spot::remember();
	let desk = Desk {
		maker: Maker::remember(spot),
		showing: Showing {
			expanded: remember(Vec::new),
			reading: remember(|| false),
		},
		spot,
		script: remember(|| false),
		to_script: Reveal::new(),
		script_title: FocusRequest::new(),
	};

	let key = (route.world.clone(), route.story.clone());
	let every = if desk.maker.following() {
		RefetchInterval::Every(Duration::from_secs(2))
	} else {
		RefetchInterval::Off
	};
	let query = use_query_with(
		story_scope(),
		when_mounted(key.clone()),
		QueryObserverOptions::default().with_refetch_interval(every),
	);
	let here = Book {
		key,
		client: use_query_client(),
	};

	match (query.data(), query.error()) {
		(Some(page), _) => {
			desk.maker.follow(&page);
			book(navigation, &here, page, desk, arrival)
		}
		(None, Some(error)) => {
			tab_title("No such book");
			trouble(
				navigation,
				"That book isn't on the shelf",
				error.message().to_owned(),
				arrival,
				Some((
					navigation.link(
						World {
							world: route.world.clone(),
						},
						"Back to the world's books",
					),
					"Back to the world's books".to_owned(),
				)),
			)
		}
		(None, None) => {
			tab_title("Opening the book…");
			loading("Opening the book…", 3)
		}
	}
}

fn book(
	navigation: &Navigation,
	here: &Book,
	page: StoryPage,
	desk: Desk,
	arrival: Arrival,
) -> Element {
	tab_title(&match desk.maker.busy(&page) {
		Some(make) => format!("Making {}… {}", make.noun(), page.card.title),
		None => page.card.title.clone(),
	});
	// Where this book's things are kept, once any are.
	let kept = page.made.first().and_then(|made| {
		let folder = made.folder.trim_end_matches('/');
		folder.rsplit_once('/').map(|(book, _)| format!("{book}/"))
	});

	View()
		.class("gap-12")
		.child(
			View()
				.class("gap-6")
				.child(breadcrumbs(
					vec![
						(navigation.link(Home, "Worlds"), "Worlds".to_owned()),
						(
							navigation.link(
								World {
									world: here.key.0.clone(),
								},
								page.world.name.clone(),
							),
							page.world.name.clone(),
						),
					],
					page.card.title.clone(),
				))
				.child(title(&page, arrival, desk)),
		)
		.child(make_section(&page, here, desk.maker))
		.children((!page.made.is_empty()).then(|| {
			View()
				.class("gap-4")
				.child(
					View()
						.class("gap-1")
						.child(Heading(2, "Made so far").class(SECTION))
						.children(kept.map(|kept| {
							View()
								.class("flex-row flex-wrap items-center gap-x-2")
								.child(Text("Kept in").class(META))
								.child(Text(path(&kept)).class(PATH).class("text-sm"))
						})),
				)
				.children(
					page.made
						.iter()
						.cloned()
						.map(|made| made_card(made, desk.showing, &page.pages, desk.spot)),
				)
		}))
		.child(script_section(&page.pages, desk))
}

/// The cover, the title in the book's own red, and the words around it.
fn title(page: &StoryPage, arrival: Arrival, desk: Desk) -> Element {
	let card = &page.card;

	View()
		.class("flex-col md:flex-row gap-6 md:gap-10 items-start")
		.child(cover(
			card.cover.clone(),
			&card.title,
			Tone::pick(&card.title),
			Cover::Hero,
			Some(format!("The front cover of {}", card.title)),
		))
		.child(
			View()
				.class("flex-1 min-w-0 gap-3")
				.child(arrival.title(Heading(1, card.title.clone()).class(BOOK_TITLE)))
				.children(
					card.subtitle
						.clone()
						.map(|subtitle| Text(subtitle).class(SUBTITLE)),
				)
				.child(Text(format!("by {} · {} pages", page.author, page.pages.len())).class(META))
				.children(
					card.blurb
						.clone()
						.map(|blurb| Text(blurb).class(LEAD).class("max-w-[640px] pt-2")),
				)
				.children(page.dedication.clone().map(|dedication| {
					Text(format!("“{dedication}”"))
						.class("max-w-[640px] text-base italic text-[var(--ink-soft)]")
				}))
				.child(
					button("Read the script", Icon::Lines, Emphasis::Quiet)
						.aria_controls(["script"])
						.on_press(move || {
							desk.script.set(true);
							desk.to_script.request();
							desk.script_title.request();
						})
						.class("self-start mt-2"),
				),
		)
}

/// The script, folded away until asked for: it is long, and the book is
/// the point.
fn script_section(pages: &[ScriptPage], desk: Desk) -> Element {
	let open = desk.script.get();
	let flag = desk.script;
	let toggle = |label: String| {
		button(
			label,
			if open {
				Icon::ChevronUp
			} else {
				Icon::ChevronDown
			},
			Emphasis::Quiet,
		)
		.aria_expanded(open)
		.aria_controls(["script"])
		.on_press(move || flag.update(|open| *open = !*open))
		.class("self-start")
	};
	let label = if open {
		"Hide the script".to_owned()
	} else {
		format!("Show the script, {} pages", pages.len())
	};

	View()
		.class("gap-4")
		.reveal_on(desk.to_script, ScrollAlign::Start)
		.child(
			View()
				.class("flex-col sm:flex-row sm:items-center sm:justify-between gap-3")
				.child(
					Heading(2, "Script")
						.class(SECTION)
						.tab_index(-1)
						.focus_on(desk.script_title),
				)
				.child(toggle(label)),
		)
		.child(
			View()
				.id("script")
				.class("gap-4")
				.children(open.then(|| script(pages)))
				.children(open.then(|| toggle("Hide the script".to_owned())))
				.children((!open).then(|| {
					View().class(CARD).child(
						Text(
							"The words of each page, who is on it and what they do. Edit story.md \
							 in the book's folder to change it.",
						)
						.class(MUTED),
					)
				})),
		)
}
