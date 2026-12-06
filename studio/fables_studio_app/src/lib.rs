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
#[leptos::component]
pub fn App() -> impl leptos::prelude::IntoView {
	use leptos::prelude::*;

	// The cache every screen's queries and mutations keep their data in.
	leptoskit::query::QueryClient::new().provide();
	api::Mounted::provide();
	let navigation = {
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
	};

	Suspense(
		SuspenseProps::builder()
			.children(TypedChildren::to_children(move || {
				// Each screen rebuilds when the data it reads arrives, keeping
				// its queries and remembered state between builds.
				let navigation = navigation.clone();
				leptoskit::web::screen(move || navigation.render())
			}))
			.build(),
	)
}

/// The complete HTML document sent by the SSR server.
pub fn shell(options: leptos::config::LeptosOptions) -> impl leptos::prelude::IntoView {
	use leptos::prelude::*;

	leptos::view! {
		<!DOCTYPE html>
		<html lang="en">
			<head>
				<meta charset="utf-8" />
				<meta name="viewport" content="width=device-width, initial-scale=1" />
				<link rel="icon" href="data:," />
				<title>"fables studio"</title>
				<HydrationScripts options />
				<style>{include_str!("../../assets/app.css")}</style>
			</head>
			<body>
				<App />
			</body>
		</html>
	}
}

/// Hydrates server markup when the document's hydration script calls it.
#[cfg(all(target_arch = "wasm32", feature = "hydrate"))]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
	#[cfg(feature = "devtools")]
	leptoskit::devtools::install(env!("CARGO_PKG_NAME"));
	leptos::mount::hydrate_body(App);
}

/// Mounts the CSR application when the browser loads its Wasm module.
#[cfg(all(target_arch = "wasm32", not(feature = "hydrate")))]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
	#[cfg(feature = "devtools")]
	leptoskit::devtools::install(env!("CARGO_PKG_NAME"));
	leptos::mount::mount_to_body(App);
}
