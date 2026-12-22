//! `/`: every world in the repository, and the books last worked on.

use fables_studio_shared::StoryCard;
use fables_studio_shared::WorldCard;
use leptoskit::prelude::Element;
use leptoskit::prelude::Heading;
use leptoskit::prelude::View;
use leptoskit::prelude::component;
use leptoskit::query::use_query;
use leptoskit_router::Route;

use crate::api::when_mounted;
use crate::api::worlds_scope;
use crate::components::Arrival;
use crate::components::CARD_TITLE;
use crate::components::Cover;
use crate::components::Emphasis;
use crate::components::SECTION;
use crate::components::Shelf;
use crate::components::Tone;
use crate::components::chip;
use crate::components::cover;
use crate::components::heading;
use crate::components::loading;
use crate::components::shelf;
use crate::components::shelf_card;
use crate::components::tab_title;
use crate::components::trouble;
use crate::routes::Navigation;
use crate::routes::Story;
use crate::routes::World;

/// Names the route `Home` instead of `Index`.
#[derive(Route, Clone, Debug, PartialEq)]
pub struct Home;

/// The books last worked on, then the worlds, each a card that opens its
/// books.
#[component]
pub fn Page(navigation: &Navigation) -> Element {
	let query = use_query(worlds_scope(), when_mounted(()));
	let arrival = Arrival::remember();
	tab_title("Worlds");

	match (query.data(), query.error()) {
		(Some(list), _) => worlds(navigation, list, arrival),
		(None, Some(error)) => {
			trouble(
				navigation,
				"The worlds wouldn't open",
				error.message().to_owned(),
				arrival,
				None,
			)
		}
		(None, None) => loading("Opening the worlds…", 6),
	}
}

fn worlds(navigation: &Navigation, worlds: Vec<WorldCard>, arrival: Arrival) -> Element {
	let books: usize = worlds.iter().map(|world| world.books).sum();
	let mut recent = worlds
		.iter()
		.filter_map(|world| Some((world.clone(), world.latest.clone()?)))
		.collect::<Vec<_>>();
	recent.sort_by_key(|(_, story)| std::cmp::Reverse(story.made_at));
	recent.truncate(2);

	View()
		.class("gap-10")
		.child(heading(
			"Pick a world",
			Some(format!(
				"{} worlds and {books} books, each world with its own folk and its own way of \
				 drawing them. Open one to make something from its books.",
				worlds.len()
			)),
			arrival,
		))
		.children((!recent.is_empty()).then(|| {
			View()
				.class("gap-4")
				.child(Heading(2, "Pick up where you left off").class(SECTION))
				.child(shelf(
					recent
						.into_iter()
						.map(|(world, story)| latest(navigation, &world, story)),
				))
		}))
		.child(
			View()
				.class("gap-4")
				.child(Heading(2, "All the worlds").class(SECTION))
				.child(shelf(
					worlds.into_iter().map(|world| card(navigation, world)),
				)),
		)
}

fn card(navigation: &Navigation, world: WorldCard) -> Element {
	let tone = Tone::of_style(&world.style);
	let books = match world.books {
		1 => "1 book".to_owned(),
		count => format!("{count} books"),
	};
	let style = format!("{} style", world.style);
	let titles = match world.titles.as_slice() {
		[] => None,
		[title] => Some(title.clone()),
		[first, second] => Some(format!("{first} and {second}")),
		[first, rest @ ..] => Some(format!("{first} and {} more", rest.len())),
	};
	// A world with one book opens that book: its page would hold nothing
	// else to choose. The note above the cue names the book.
	let (cue, opens) = match &world.only {
		Some(story) => {
			(
				"Open the book".to_owned(),
				Opens::Book(Story {
					world: world.folder.clone(),
					story: story.clone(),
				}),
			)
		}
		None => {
			(
				format!("Open {books}"),
				Opens::World(World {
					world: world.folder.clone(),
				}),
			)
		}
	};
	let name = format!(
		"{}, {style}. {}{cue}",
		world.name,
		titles
			.as_deref()
			.map_or_else(String::new, |titles| format!("{titles}. "))
	);
	let link = match opens {
		Opens::Book(story) => navigation.link(story, name),
		Opens::World(world) => navigation.link(world, name),
	};

	shelf_card(
		link,
		Shelf {
			cover: cover(world.cover, &world.name, tone, Cover::Card, None),
			title: Heading(3, world.name).class(CARD_TITLE),
			kind: Some(chip(style, tone)),
			about: world.about,
			note: titles,
			cue,
			emphasis: Emphasis::Quiet,
		},
	)
}

/// A book something was made from lately, opened straight from home.
fn latest(navigation: &Navigation, world: &WorldCard, story: StoryCard) -> Element {
	let tone = Tone::of_style(&world.style);
	let when = story
		.made_when
		.clone()
		.map_or_else(String::new, |when| format!("Last made {when}"));
	let cue = "Open the book";
	let link = navigation.link(
		Story {
			world: world.folder.clone(),
			story: story.folder.clone(),
		},
		format!("{}, {}. {when}. {cue}", story.title, world.name),
	);

	shelf_card(
		link,
		Shelf {
			cover: cover(
				story.cover,
				&story.title,
				Tone::pick(&story.title),
				Cover::Feature,
				None,
			),
			title: Heading(3, story.title).class(CARD_TITLE),
			kind: Some(chip(world.name.clone(), tone)),
			about: story.blurb,
			note: Some(when),
			cue: cue.to_owned(),
			emphasis: Emphasis::First,
		},
	)
}

/// Where a world's card goes.
enum Opens {
	World(World),
	Book(Story),
}
