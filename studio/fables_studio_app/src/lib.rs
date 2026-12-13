//! fables studio: the worlds and books in this repository, and buttons that
//! make proofs, storyboards, preview videos, ePubs and print files from them,
//! in the browser.
//!
//! The screens are leptoskit's shared components, rendered on the server and
//! hydrated in the browser. They read the fables library through the server
//! functions in [`api`], which run on the machine serving the studio.

pub mod api;
pub mod components;
pub mod routes;

pub use fables_studio_shared::Health;

/// The browser and server adapter for the application tree.
#[allow(non_snake_case)]
pub fn App() -> leptoskit::web::HtmlNode {
	// The cache every screen's queries and mutations keep their data in. A
	// render effect runs this again on every change, and a second client
	// would start every query over.
	if leptoskit::reactive::use_context::<leptoskit::query::QueryClient>().is_none() {
		leptoskit::query::QueryClient::new().provide();
	}
	// A server render keeps this false, so its pages stay in the loading
	// state; the browser provides true before hydrating.
	api::Mounted::provide(false);
	let navigation =
		leptoskit::reactive::use_context::<routes::Navigation>().unwrap_or_else(|| {
			let navigation = navigation();
			leptoskit::reactive::provide_context(navigation.clone());
			navigation
		});
	leptoskit::web::render(navigation.render())
}

/// The navigation for this host: the browser's address bar, the server's
/// request, or the home screen when neither has an answer.
fn navigation() -> routes::Navigation {
	#[cfg(target_arch = "wasm32")]
	{
		routes::Navigation::from_browser()
			.unwrap_or_else(|_| routes::Navigation::new(routes::Route::Home))
	}
	#[cfg(not(target_arch = "wasm32"))]
	{
		#[cfg(feature = "ssr")]
		{
			leptoskit_router::ssr::navigation_from_request::<routes::Route>()
				.unwrap_or_else(|_| routes::Navigation::new(routes::Route::Home))
		}
		#[cfg(not(feature = "ssr"))]
		{
			routes::Navigation::new(routes::Route::Home)
		}
	}
}

/// The document `<head>` metadata and the application body the SSR server
/// renders for every route.
pub fn shell() -> leptoskit::web::HtmlNode {
	if let Some(meta) = leptoskit::web::MetaContext::current() {
		meta.set_title("fables studio");
		meta.add_link(
			leptoskit::web::html::link()
				.attr("rel", "icon")
				.attr("href", "data:,"),
		);
		meta.add_head_node(leptoskit::web::html::style().raw_html(
			leptoskit::web::RawHtml::trusted(include_str!("../../assets/app.css")),
		));
	}

	App()
}

/// Hydrates server markup when the document's hydration script calls it.
#[cfg(all(target_arch = "wasm32", feature = "hydrate"))]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
	#[cfg(feature = "devtools")]
	leptoskit::devtools::install(env!("CARGO_PKG_NAME"));
	// The queries spawn their calls here, before the first render.
	let _ = leptoskit::reactive::Executor::try_init_wasm_bindgen();
	let root = std::sync::OnceLock::new();
	leptoskit::web::hydrate_html_body(move || {
		let owner = root.get_or_init(|| {
			leptoskit::reactive::Owner::new_root(
				leptoskit::reactive::Owner::current_shared_context(),
			)
		});
		owner.with(|| {
			api::Mounted::provide(true);
			App()
		})
	})
	.forget();
}

/// Mounts the CSR application when the browser loads its Wasm module.
#[cfg(all(target_arch = "wasm32", feature = "web", not(feature = "hydrate")))]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
	#[cfg(feature = "devtools")]
	leptoskit::devtools::install(env!("CARGO_PKG_NAME"));
	// The queries spawn their calls here, before the first render.
	let _ = leptoskit::reactive::Executor::try_init_wasm_bindgen();
	let root = std::sync::OnceLock::new();
	leptoskit::web::mount_html_to_body(move || {
		let owner = root.get_or_init(|| leptoskit::reactive::Owner::new_root(None));
		owner.with(|| {
			api::Mounted::provide(true);
			App()
		})
	})
	.forget();
}
