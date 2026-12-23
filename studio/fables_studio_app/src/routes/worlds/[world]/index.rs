//! `/worlds/<world>`: a world's folk and books.

use fables_studio_shared::StoryCard;
use fables_studio_shared::WorldPage;
use leptoskit::native::aria::Role;
use leptoskit::prelude::Element;
use leptoskit::prelude::Heading;
use leptoskit::prelude::Text;
use leptoskit::prelude::View;
use leptoskit::prelude::component;
use leptoskit::query::use_query;
use leptoskit_router::Route;

use crate::api::when_mounted;
use crate::api::world_scope;
use crate::components::Arrival;
use crate::components::CARD;
use crate::components::CARD_TITLE;
use crate::components::Cover;
use crate::components::Emphasis;
use crate::components::Icon;
use crate::components::META;
use crate::components::MUTED;
use crate::components::SECTION;
use crate::components::Shelf;
use crate::components::Tone;
use crate::components::breadcrumbs;
use crate::components::chip;
use crate::components::cover;
use crate::components::heading;
use crate::components::icon;
use crate::components::loading;
use crate::components::shelf;
use crate::components::shelf_card;
use crate::components::tab_title;
use crate::components::trouble;
use crate::routes::Home;
use crate::routes::Navigation;
use crate::routes::Story;

/// A world, by its folder under `worlds/`.
#[derive(Route, Clone, Debug, PartialEq)]
pub struct World {
	pub world: String,
}

/// The world's name, who lives there, and a card for each book.
#[component]
pub fn Page(route: &World, navigation: &Navigation) -> Element {
	let page = use_query(world_scope(), when_mounted(route.world.clone()));
	let arrival = Arrival::remember();

	match (page.data(), page.error()) {
		(Some(page), _) => world(navigation, route, page, arrival),
		(None, Some(error)) => {
			tab_title("No such world");
			trouble(
				navigation,
				"That world isn't on the shelf",
				error.message().to_owned(),
				arrival,
				None,
			)
		}
		(None, None) => {
			tab_title("Opening the world…");
			loading("Opening the world…", 2)
		}
	}
}

fn world(navigation: &Navigation, route: &World, page: WorldPage, arrival: Arrival) -> Element {
	let tone = Tone::of_style(&page.card.style);
	tab_title(&page.card.name);

	View()
		.class("gap-10")
		.child(
			View()
				.class("gap-4")
				.child(breadcrumbs(
					vec![(navigation.link(Home, "Worlds"), "Worlds".to_owned())],
					page.card.name.clone(),
				))
				.child(
					View()
						.class("flex-col md:flex-row gap-6 md:gap-10 items-start")
						.child(cover(
							page.card.cover.clone(),
							&page.card.name,
							tone,
							Cover::Hero,
							None,
						))
						.child(
							View()
								.class("flex-1 min-w-0 gap-4")
								.child(heading(
									page.card.name.clone(),
									page.card.about.clone(),
									arrival,
								))
								.child(chip(format!("{} style", page.card.style), tone))
								.children(starring(&page.cast)),
						),
				),
		)
		.child(
			View()
				.class("gap-4")
				.child(Heading(2, "Books").class(SECTION))
				.child(if page.stories.is_empty() {
					View().class(CARD).child(
						Text(
							"No books here yet. Write one with fables new, and it will show up on \
							 this shelf.",
						)
						.class(MUTED),
					)
				} else {
					shelf(
						page.stories
							.into_iter()
							.map(|story| book(navigation, route, story)),
					)
				}),
		)
}

fn book(navigation: &Navigation, world: &World, story: StoryCard) -> Element {
	let note = match &story.made_when {
		Some(when) => format!("Last made {when}"),
		None => "Nothing made yet".to_owned(),
	};
	let cue = "Open the book";
	let name = match &story.subtitle {
		Some(subtitle) => format!("{}, {subtitle}", story.title),
		None => story.title.clone(),
	};
	let link = navigation.link(
		Story {
			world: world.world.clone(),
			story: story.folder.clone(),
		},
		format!("{name}. {note}. {cue}"),
	);

	shelf_card(
		link,
		Shelf {
			cover: cover(
				story.cover,
				&story.title,
				Tone::pick(&story.title),
				Cover::Card,
				None,
			),
			title: Heading(3, story.title).class(CARD_TITLE),
			kind: story.subtitle.map(|subtitle| Text(subtitle).class(META)),
			about: story.blurb,
			note: Some(note),
			cue: cue.to_owned(),
			emphasis: Emphasis::Quiet,
		},
	)
}

/// Who lives in the world, as a row of name chips.
fn starring(cast: &[String]) -> Option<Element> {
	(!cast.is_empty()).then(|| {
		View()
			.class("flex-row flex-wrap items-center gap-2")
			.child(icon(Icon::Folk, "size-5 text-[var(--ink-soft)]"))
			.child(Text("Starring").class(META))
			.child(
				View()
					.role(Role::List)
					.class("min-w-0 shrink flex-row flex-wrap gap-2")
					.children(cast.iter().map(|name| {
						View()
							.role(Role::ListItem)
							.child(chip(name.clone(), Tone::Plain))
					})),
			)
	})
}
