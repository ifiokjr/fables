//! Web SSR entrypoint. Application UI and backend handlers live in their
//! crates.
//!
//! Everything the server is built from comes through `leptoskit::server`:
//! `axum`, `tokio`, and `leptos_axum` are re-exported there, so this package
//! depends on `leptoskit` alone.

use fables_studio_app::routes;
use fables_studio_app::shell;
use leptoskit::server::GracefulShutdown;
use leptoskit::server::Readiness;
use leptoskit::server::leptos_axum::LeptosRoutes;
use leptoskit::server::tokio;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
	// `leptoskit rpc spec` and `leptoskit rpc generate` run this binary with
	// `LEPTOSKIT_RPC_SPEC_OUT` set to read the published API: this writes it
	// there and exits, before anything below reads configuration or binds a
	// port. Otherwise it checks that no two functions share a route.
	leptoskit::rpc::spec::export_if_requested();

	let mut options = leptoskit::leptos::config::get_configuration(None)?.leptos_options;
	options.output_name = "fables_studio_app".into();

	if std::env::var_os("LEPTOS_SITE_ROOT").is_none() {
		options.site_root = "dist".into();
	}

	let address = options.site_addr;
	let package_dir = format!("{}/{}", options.site_root, options.site_pkg_dir);
	let assets_dir = format!("{}/assets", options.site_root);
	// `/readyz` answers 200 once every check passes, so a load balancer only
	// sends traffic to an instance that can serve it. Add a check with
	// `readiness.check("name")` for work that has to finish first.
	let readiness = Readiness::new();
	let routes = leptoskit_router::ssr::route_listings(
		routes::axum_route_list().iter().map(|path| axum_path(path)),
	);
	let app_options = options.clone();
	// The built files are served with their precompressed brotli and gzip
	// copies when the browser accepts them.
	let app = fables_studio_backend::router()
		.nest_service(
			"/pkg",
			leptoskit::server::static_files(package_dir.as_ref()),
		)
		.nest_service(
			"/assets",
			leptoskit::server::static_files(assets_dir.as_ref()),
		)
		.leptos_routes(&options, routes, move || shell(app_options.clone()))
		.with_state(options)
		.merge(readiness.routes());
	let listener = tokio::net::TcpListener::bind(address).await?;

	println!("listening on http://{address}");
	// Serves until Ctrl-C or the SIGTERM a container runtime sends. Then
	// `/readyz` fails, and after a few seconds for the load balancer to
	// notice, the server stops accepting and finishes the requests in flight.
	let shutdown = GracefulShutdown::new().readiness(&readiness);
	leptoskit::server::serve_listener_with(listener, app, shutdown).await?;

	Ok(())
}

/// A route path as axum 0.8 reads it. `leptoskit_router` 0.4.0 writes a
/// `[world]` segment as `:world`, which axum 0.8 refuses at startup, so each
/// one becomes `{world}`.
fn axum_path(path: &str) -> String {
	path.split('/')
		.map(|segment| {
			segment
				.strip_prefix(':')
				.map_or_else(|| segment.to_owned(), |name| format!("{{{name}}}"))
		})
		.collect::<Vec<_>>()
		.join("/")
}
