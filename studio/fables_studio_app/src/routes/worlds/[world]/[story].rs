//! `/worlds/<world>/<story>`: one book, its script, and buttons that make proofs, a
//! storyboard, a preview video, an ePub and print PDFs from it.

use fables_studio_shared::Made;
use fables_studio_shared::Make;
use fables_studio_shared::MakeRequest;
use leptoskit::prelude::Button;
use leptoskit::prelude::Element;
use leptoskit::prelude::For;
use leptoskit::prelude::Get;
use leptoskit::prelude::Heading;
use leptoskit::prelude::RwSignal;
use leptoskit::prelude::Set;
use leptoskit::prelude::Show;
use leptoskit::prelude::Text;
use leptoskit::prelude::View;
use leptoskit::prelude::component;
use leptoskit::prelude::remember;
use leptoskit::query::use_query;
use leptoskit::rpc::FnError;
use leptoskit_router::Route;

use crate::api::make;
use crate::api::story_scope;
use crate::api::when_mounted;
use crate::components::FileLink;
use crate::components::picture;
use crate::components::status;
use crate::routes::Navigation;
use crate::routes::World;

/// A book, by its world's folder and its own.
#[derive(Route, Clone, Debug, PartialEq)]
pub struct Story {
	pub world: String,
	pub story: String,
}

/// The book's title, what can be made from it and what was, then its script.
#[component]
pub fn Page(route: &Story, navigation: &Navigation) -> Element {
	let key = (route.world.clone(), route.story.clone());
	let page = use_query(story_scope(), when_mounted(key));
	// Kept between the screen's rebuilds, so a press made in one build shows
	// its result in the next.
	let busy = remember(|| false);
	let made = remember(|| None::<Result<Made, String>>);
	let title = route.story.clone();

	View()
		.class("gap-4")
		.child(
			navigation
				.link(
					World {
						world: route.world.clone(),
					},
					"Back to the world",
				)
				.child(
					Text(move || {
						page.data().map_or_else(
							|| "← Back".to_owned(),
							|page| format!("← {}", page.world.name),
						)
					})
					.class("text-sm text-slate-300"),
				),
		)
		.child(
			Heading(1, move || {
				page.data()
					.map_or_else(|| title.clone(), |page| page.card.title)
			})
			.class("text-3xl font-bold text-white"),
		)
		.child(status(page))
		.child(
			View()
				.class("flex-row flex-wrap gap-2")
				.children(Make::ALL.map(|make| {
					let request = MakeRequest {
						world: route.world.clone(),
						story: route.story.clone(),
						make,
					};

					Button(make.label())
						.on_press(move || start(request.clone(), busy, made))
						.class("rounded-lg bg-indigo-500 px-4 py-2 font-semibold text-white")
				})),
		)
		.child(Show(
			move || busy.get(),
			|| {
				Text("Making it… proofs take seconds; a preview video can take a few minutes.")
					.class("text-sm text-slate-300")
			},
		))
		.child(Show(
			move || matches!(made.get(), Some(Err(_))),
			move || {
				Text(made.get().and_then(Result::err).unwrap_or_default())
					.class("rounded-lg bg-rose-950 p-4 text-sm text-rose-200")
			},
		))
		.child(For(
			move || made.get().and_then(Result::ok).into_iter().collect(),
			|made| format!("{:?} {}", made.make, made.seconds),
			result,
		))
		.child(Heading(2, "Script").class("text-xl font-semibold text-white"))
		.child(
			View()
				.class("gap-1 rounded-2xl bg-slate-900 p-4")
				.child(For(
					move || {
						page.data()
							.map(|page| {
								page.script
									.lines()
									.map(str::to_owned)
									.enumerate()
									.collect::<Vec<_>>()
							})
							.unwrap_or_default()
					},
					|(number, _)| *number,
					|(_, line)| {
						// An empty line keeps its height.
						let line = if line.is_empty() {
							" ".to_owned()
						} else {
							line
						};
						Text(line).class("font-mono text-sm text-slate-200")
					},
				)),
		)
}

/// Makes what `request` asks for on the server, showing that it is busy
/// until the answer comes back.
fn start(request: MakeRequest, busy: RwSignal<bool>, made: RwSignal<Option<Result<Made, String>>>) {
	busy.set(true);
	leptos::task::spawn_local(async move {
		let answer = make(request)
			.await
			.map_err(|error| FnError::from(error).message().to_owned());
		made.set(Some(answer));
		busy.set(false);
	});
}

/// What one press made: its files, its pictures, and any notes to read.
fn result(made: Made) -> Element {
	let wide = made.make == Make::Storyboard;

	View()
		.class("gap-3 rounded-2xl bg-slate-900 p-4")
		.child(
			Text(format!(
				"{} made in {:.1}s",
				made.make.label(),
				made.seconds
			))
			.class("text-base font-semibold text-emerald-300"),
		)
		.child(
			View()
				.class("flex-row flex-wrap gap-4")
				.children(made.files.into_iter().map(FileLink)),
		)
		.child(
			// Book pages sit three to a row; storyboard strips take the width.
			View().class("flex-row flex-wrap gap-4").children(
				made.pictures
					.into_iter()
					.map(move |link| picture(link, if wide { "w-full" } else { "w-[280px]" })),
			),
		)
		.children(made.notes.map(|notes| {
			View().class("gap-1").children(notes.lines().map(|line| {
				let line = if line.is_empty() { " " } else { line };
				Text(line.to_owned()).class("font-mono text-xs text-slate-300")
			}))
		}))
}
