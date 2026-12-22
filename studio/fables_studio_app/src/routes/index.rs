//! `/`: every world in the repository.

use fables_studio_shared::WorldCard;
use leptoskit::prelude::Element;
use leptoskit::prelude::For;
use leptoskit::prelude::Heading;
use leptoskit::prelude::Text;
use leptoskit::prelude::View;
use leptoskit::prelude::component;
use leptoskit::query::use_query;
use leptoskit_router::Route;

use crate::api::when_mounted;
use crate::api::worlds_scope;
use crate::components::status;
use crate::routes::Navigation;
use crate::routes::World;

/// Names the route `Home` instead of `Index`.
#[derive(Route, Clone, Debug, PartialEq)]
pub struct Home;

/// The worlds, each a card that opens its books.
#[component]
pub fn Page(navigation: &Navigation) -> Element {
	let worlds = use_query(worlds_scope(), when_mounted(()));
	let navigation = navigation.clone();

	View()
		.class("gap-4")
		.child(Heading(1, "Worlds").class("text-3xl font-bold text-white"))
		.child(
			Text(
				"Each world has its own cast, drawing style and books. Pick one to make something.",
			)
			.class("text-base text-slate-300"),
		)
		.child(status(worlds))
		.child(For(
			move || worlds.data().unwrap_or_default(),
			|world| world.folder.clone(),
			move |world| card(&navigation, world),
		))
}

fn card(navigation: &Navigation, world: WorldCard) -> Element {
	let about = world.about.clone().unwrap_or_default();

	navigation
		.link(
			World {
				world: world.folder.clone(),
			},
			world.name.clone(),
		)
		.child(
			View()
				.class("gap-1 rounded-2xl bg-slate-900 p-4")
				.child(Text(world.name).class("text-lg font-semibold text-white"))
				.child(Text(format!("{} style", world.style)).class("text-sm text-indigo-300"))
				.child(Text(about).class("text-sm text-slate-300")),
		)
}
