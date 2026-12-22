//! Pieces every screen uses: a query's loading and failed states, links to
//! files the studio made, and their pictures.

use fables_studio_shared::Link;
use leptoskit::prelude::Element;
use leptoskit::prelude::Image;
use leptoskit::prelude::Pressable;
use leptoskit::prelude::Show;
use leptoskit::prelude::Text;
use leptoskit::prelude::View;
use leptoskit::prelude::component;
use leptoskit::query::QueryHandle;
use leptoskit::rpc::FnError;

/// "Loading…" while `query` loads, and what went wrong if it failed.
pub fn status<T: Clone + Send + Sync + 'static>(query: QueryHandle<T, FnError>) -> Element {
	View()
		.child(Show(
			move || query.is_loading(),
			|| Text("Loading…").class("text-slate-300"),
		))
		.child(Show(
			move || query.is_error() && query.data().is_none(),
			move || {
				Text(
					query
						.error()
						.map_or_else(String::new, |error| error.message().to_owned()),
				)
				.class("rounded-lg bg-rose-950 p-4 text-sm text-rose-200")
			},
		))
}

/// A file the studio made, opened in the browser.
#[component]
pub fn FileLink(link: Link) -> Element {
	Pressable(link.label.clone())
		.href(link.href)
		.child(Text(link.label).class("text-sm font-semibold text-indigo-300"))
}

/// A picture the studio made, labelled with its file's name. `class` sizes
/// it: `w-full` for a storyboard strip, a fixed width for a page in a grid.
pub fn picture(link: Link, class: &'static str) -> Element {
	View()
		.class("gap-1")
		.class(class)
		.child(
			Image(link.href)
				.accessibility_label(link.label.clone())
				.class("w-full rounded-lg"),
		)
		.child(Text(link.label).class("text-xs text-slate-400"))
}
