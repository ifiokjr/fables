//! `/worlds/<world>`: a world's cast and books.

use fables_studio_shared::StoryCard;
use leptoskit::prelude::Element;
use leptoskit::prelude::For;
use leptoskit::prelude::Heading;
use leptoskit::prelude::Text;
use leptoskit::prelude::View;
use leptoskit::prelude::component;
use leptoskit::query::use_query;
use leptoskit_router::Route;

use crate::api::when_mounted;
use crate::api::world_scope;
use crate::components::status;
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
	let folder = route.world.clone();
	let page = use_query(world_scope(), when_mounted(folder.clone()));
	let navigation = navigation.clone();
	let world = route.clone();

	View()
		.class("gap-4")
		.child(
			Heading(1, move || {
				page.data()
					.map_or_else(|| folder.clone(), |page| page.card.name)
			})
			.class("text-3xl font-bold text-white"),
		)
		.child(
			Text(move || {
				page.data()
					.map(|page| format!("Starring {}.", page.cast.join(", ")))
					.unwrap_or_default()
			})
			.class("text-base text-slate-300"),
		)
		.child(status(page))
		.child(Heading(2, "Books").class("text-xl font-semibold text-white"))
		.child(For(
			move || page.data().map(|page| page.stories).unwrap_or_default(),
			|story| story.folder.clone(),
			move |story| card(&navigation, &world, story),
		))
}

fn card(navigation: &Navigation, world: &World, story: StoryCard) -> Element {
	navigation
		.link(
			Story {
				world: world.world.clone(),
				story: story.folder.clone(),
			},
			story.title.clone(),
		)
		.child(
			View()
				.class("gap-1 rounded-2xl bg-slate-900 p-4")
				.child(Text(story.title).class("text-lg font-semibold text-white"))
				.child(Text(story.folder).class("text-sm text-slate-400")),
		)
}
