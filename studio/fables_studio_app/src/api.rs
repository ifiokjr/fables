//! The studio's server functions, and the query scopes the screens read them
//! through.
//!
//! Each function is a `#[api]`-described server function: `leptoskit_rpc`'s
//! client calls it at `/rpc/<name>`, and the matching route in [`ssr`] hands
//! the work to `fables_studio_backend` on a blocking thread, because rendering
//! a book is CPU work and a video can take minutes. A failed call arrives as a
//! [`FnError`], the same way every other leptoskit app reads its server, and
//! the description is what `leptoskit rpc spec` exports on startup.

use std::time::Duration;

use fables_studio_shared::Made;
use fables_studio_shared::MakeRequest;
use fables_studio_shared::StoryPage;
use fables_studio_shared::WorldCard;
use fables_studio_shared::WorldPage;
use leptoskit::query::QueryScope;
use leptoskit::query::RetryPolicy;
use leptoskit::reactive::Get;
use leptoskit::reactive::RwSignal;
use leptoskit::reactive::provide_context;
use leptoskit::reactive::use_context;
use leptoskit_rpc::FnError;
use leptoskit_rpc::Kind;
use leptoskit_rpc::Operation;
use leptoskit_rpc::ServerFnError;
use leptoskit_rpc::api;
use leptoskit_rpc::client;
use leptoskit_rpc::server_fn::codec::Json;
use leptoskit_rpc::server_fn::server;

/// Every world in the repository, by folder.
///
/// This is the description `#[api]` publishes, and the body the `/rpc/worlds`
/// route runs. [`worlds`] is the typed call a screen reads it through.
///
/// # Errors
///
/// When the server cannot read the repository, as [`FnError::Server`].
#[api(name = "worlds", tag = "worlds")]
#[server(name = Worlds, prefix = "/rpc", endpoint = "worlds", input = Json)]
pub async fn worlds_route() -> Result<Vec<WorldCard>, ServerFnError> {
	fetch_worlds().await
}

impl Operation for Worlds {
	type Output = Vec<WorldCard>;

	const KIND: Kind = Kind::Call;
	const NAME: &'static str = "worlds";
}

/// A world's cast and books.
///
/// # Arguments
///
/// * `folder` - The world's folder under `worlds/`.
///
/// # Errors
///
/// When no such world exists, as [`FnError::Server`].
#[api(name = "world", tag = "worlds")]
#[server(name = WorldArgs, prefix = "/rpc", endpoint = "world", input = Json)]
pub async fn world_route(folder: String) -> Result<WorldPage, ServerFnError> {
	fetch_world(folder).await
}

impl Operation for WorldArgs {
	type Output = WorldPage;

	const KIND: Kind = Kind::Call;
	const NAME: &'static str = "world";
}

/// A book's title and script.
///
/// # Arguments
///
/// * `world` - The world's folder under `worlds/`.
/// * `story` - The book's folder under the world's `stories/`.
///
/// # Errors
///
/// When no such book exists, as [`FnError::Server`].
#[api(name = "story", tag = "stories")]
#[server(name = StoryArgs, prefix = "/rpc", endpoint = "story", input = Json)]
pub async fn story_route(world: String, story: String) -> Result<StoryPage, ServerFnError> {
	fetch_story(world, story).await
}

impl Operation for StoryArgs {
	type Output = StoryPage;

	const KIND: Kind = Kind::Call;
	const NAME: &'static str = "story";
}

/// Makes proofs, a storyboard, a preview video, an ePub or print PDFs from a
/// book, under the repository's `out/`, and says where they went.
///
/// # Arguments
///
/// * `request` - The book, and what to make from it.
///
/// # Errors
///
/// When the make fails, as [`FnError::Server`].
#[api(name = "make", tag = "stories")]
#[server(name = MakeArgs, prefix = "/rpc", endpoint = "make", input = Json)]
pub async fn make_route(request: MakeRequest) -> Result<Made, ServerFnError> {
	fetch_make(request).await
}

impl Operation for MakeArgs {
	type Output = Made;

	const KIND: Kind = Kind::Call;
	const NAME: &'static str = "make";
}

#[cfg(feature = "ssr")]
async fn fetch_worlds() -> Result<Vec<WorldCard>, ServerFnError> {
	fables_studio_backend::run(fables_studio_backend::worlds)
		.await
		.map_err(ServerFnError::new)
}

#[cfg(not(feature = "ssr"))]
async fn fetch_worlds() -> Result<Vec<WorldCard>, ServerFnError> {
	Err(server_only("worlds"))
}

#[cfg(feature = "ssr")]
async fn fetch_world(folder: String) -> Result<WorldPage, ServerFnError> {
	fables_studio_backend::run(move || fables_studio_backend::world(&folder))
		.await
		.map_err(ServerFnError::new)
}

#[cfg(not(feature = "ssr"))]
async fn fetch_world(folder: String) -> Result<WorldPage, ServerFnError> {
	let _ = folder;
	Err(server_only("world"))
}

#[cfg(feature = "ssr")]
async fn fetch_story(world: String, story: String) -> Result<StoryPage, ServerFnError> {
	fables_studio_backend::run(move || fables_studio_backend::story(&world, &story))
		.await
		.map_err(ServerFnError::new)
}

#[cfg(not(feature = "ssr"))]
async fn fetch_story(world: String, story: String) -> Result<StoryPage, ServerFnError> {
	let _ = (world, story);
	Err(server_only("story"))
}

#[cfg(feature = "ssr")]
async fn fetch_make(request: MakeRequest) -> Result<Made, ServerFnError> {
	fables_studio_backend::run(move || fables_studio_backend::make(&request))
		.await
		.map_err(ServerFnError::new)
}

#[cfg(not(feature = "ssr"))]
async fn fetch_make(request: MakeRequest) -> Result<Made, ServerFnError> {
	let _ = request;
	Err(server_only("make"))
}

/// What a server function answers when a client build calls it directly: the
/// body runs only on the server, behind the `ssr` feature.
#[cfg(not(feature = "ssr"))]
fn server_only(route: &str) -> ServerFnError {
	ServerFnError::new(format!("the {route} route runs only on the server"))
}

/// Every world in the repository, by folder.
pub fn worlds() -> impl Future<Output = Result<Vec<WorldCard>, FnError>> + Send + 'static {
	client::call(Worlds {})
}

/// A world's cast and books, by folder.
pub fn world(folder: String) -> impl Future<Output = Result<WorldPage, FnError>> + Send + 'static {
	client::call(WorldArgs { folder })
}

/// A book's title and script, by its world's folder and its own.
pub fn story(
	world: String,
	story: String,
) -> impl Future<Output = Result<StoryPage, FnError>> + Send + 'static {
	client::call(StoryArgs { world, story })
}

/// Makes something from a book and says where it went.
pub fn make(request: MakeRequest) -> impl Future<Output = Result<Made, FnError>> + Send + 'static {
	client::call(MakeArgs { request })
}

/// The server's half of [`worlds`], [`world`], [`story`] and [`make`]: one
/// `POST /rpc/<name>` route per operation, answering with the JSON
/// [`leptoskit_rpc::client`] reads.
///
/// The same operations answer `POST /api/<name>` too, the paths older clients
/// call. Those clients were built with leptos_macro 0.9.0-rc1, whose default
/// `PostUrl` input sends its arguments as a URL-encoded form body rather than
/// JSON, so the aliases read [`legacy_args`] instead.
#[cfg(feature = "ssr")]
pub mod ssr {
	use fables_studio_shared::Made;
	use fables_studio_shared::StoryPage;
	use fables_studio_shared::WorldCard;
	use fables_studio_shared::WorldPage;
	use leptoskit::server::axum::Json;
	use leptoskit::server::axum::Router;
	use leptoskit::server::axum::http::StatusCode;
	use leptoskit::server::axum::routing::post;
	use serde::de::DeserializeOwned;

	use super::MakeArgs;
	use super::StoryArgs;
	use super::WorldArgs;
	use super::Worlds;

	/// The routes [`client::call`](leptoskit_rpc::client::call) sends to,
	/// mounted beside the pages and the backend's own routes. The `/api`
	/// paths are the ones the studio served before it moved to `/rpc`, kept
	/// so a client built then keeps working.
	pub fn router<S>() -> Router<S>
	where
		S: Clone + Send + Sync + 'static,
	{
		Router::new()
			.route("/rpc/worlds", post(worlds))
			.route("/rpc/world", post(world))
			.route("/rpc/story", post(story))
			.route("/rpc/make", post(make))
			.route("/api/worlds", post(worlds_form))
			.route("/api/world", post(world_form))
			.route("/api/story", post(story_form))
			.route("/api/make", post(make_form))
	}

	/// Reads an old `/api/<name>` call's body as its typed arguments.
	///
	/// leptos_macro 0.9.0-rc1's default `PostUrl` input writes arguments with
	/// `serde_qs`, and the client reads them with `serde_qs`'s form decoding:
	/// `folder=...` for one argument, and `request[world]=...` for the nested
	/// [`MakeArgs::request`]. `server_fn` decoded with exactly this config.
	///
	/// # Errors
	///
	/// When the body is not the operation's URL-encoded arguments, as the
	/// `Args|...` text the old server functions answered.
	pub fn legacy_args<T: DeserializeOwned>(body: &str) -> Result<T, String> {
		serde_qs::Config::new()
			.use_form_encoding(true)
			.deserialize_str(body)
			.map_err(|error| format!("Args|{error}"))
	}

	async fn worlds(_: Json<Worlds>) -> Result<Json<Vec<WorldCard>>, (StatusCode, String)> {
		super::worlds_route().await.map(Json).map_err(failed)
	}

	async fn world(Json(args): Json<WorldArgs>) -> Result<Json<WorldPage>, (StatusCode, String)> {
		super::world_route(args.folder)
			.await
			.map(Json)
			.map_err(failed)
	}

	async fn story(Json(args): Json<StoryArgs>) -> Result<Json<StoryPage>, (StatusCode, String)> {
		super::story_route(args.world, args.story)
			.await
			.map(Json)
			.map_err(failed)
	}

	async fn make(Json(args): Json<MakeArgs>) -> Result<Json<Made>, (StatusCode, String)> {
		super::make_route(args.request)
			.await
			.map(Json)
			.map_err(failed)
	}

	async fn worlds_form() -> Result<Json<Vec<WorldCard>>, (StatusCode, String)> {
		super::worlds_route().await.map(Json).map_err(failed)
	}

	async fn world_form(body: String) -> Result<Json<WorldPage>, (StatusCode, String)> {
		let args: WorldArgs = legacy_args(&body).map_err(args_failed)?;
		super::world_route(args.folder)
			.await
			.map(Json)
			.map_err(failed)
	}

	async fn story_form(body: String) -> Result<Json<StoryPage>, (StatusCode, String)> {
		let args: StoryArgs = legacy_args(&body).map_err(args_failed)?;
		super::story_route(args.world, args.story)
			.await
			.map(Json)
			.map_err(failed)
	}

	async fn make_form(body: String) -> Result<Json<Made>, (StatusCode, String)> {
		let args: MakeArgs = legacy_args(&body).map_err(args_failed)?;
		super::make_route(args.request)
			.await
			.map(Json)
			.map_err(failed)
	}

	/// The status and body the old server functions answered a body they
	/// could not read with: a 500 whose `Args|...` text the client reads as
	/// [`ServerFnError::Args`](leptoskit_rpc::ServerFnError).
	fn args_failed(body: String) -> (StatusCode, String) {
		(StatusCode::INTERNAL_SERVER_ERROR, body)
	}

	/// Words the client classifies as a server failure, as
	/// [`FnError::from_wire`](leptoskit_rpc::FnError::from_wire) reads it.
	fn failed(error: leptoskit_rpc::ServerFnError) -> (StatusCode, String) {
		(
			StatusCode::INTERNAL_SERVER_ERROR,
			format!("ServerError|{error}"),
		)
	}
}

/// Every query here reads files on this machine, so a failure is an
/// answer, such as "no such world", to show at once rather than retry.
///
/// How long a page's data stays fresh: going back to a page within this
/// reads it from the cache, and after it, such as after editing a script,
/// reads it again.
const FRESH: Duration = Duration::from_secs(10);

/// The worlds, for the home screen.
pub fn worlds_scope() -> QueryScope<(), Vec<WorldCard>, FnError> {
	QueryScope::new(|()| async { worlds().await })
		.with_name("worlds")
		.with_stale_time(FRESH)
		.with_retry(RetryPolicy::Never)
}

/// One world, by folder.
pub fn world_scope() -> QueryScope<String, WorldPage, FnError> {
	QueryScope::new(|folder| async { world(folder).await })
		.with_name("world")
		.with_stale_time(FRESH)
		.with_retry(RetryPolicy::Never)
}

/// One book, by its world's folder and its own.
pub fn story_scope() -> QueryScope<(String, String), StoryPage, FnError> {
	QueryScope::new(|(world, folder)| async { story(world, folder).await })
		.with_name("story")
		.with_stale_time(FRESH)
		.with_retry(RetryPolicy::Never)
}

/// A query's key once the page has hydrated, and `None` before then.
///
/// The server renders each page in its loading state and the browser reads
/// the data once it has taken the page over, so the two agree on the markup
/// they start from, and a server render never waits on the fables library.
pub fn when_mounted<K>(key: K) -> impl Fn() -> Option<K> + Send + Sync + 'static
where
	K: Clone + Send + Sync + 'static,
{
	let mounted = use_context::<Mounted>().map(|mounted| mounted.0);
	move || {
		mounted
			.is_some_and(|mounted| mounted.get())
			.then(|| key.clone())
	}
}

/// Whether the browser has taken the page over from the server's render.
#[derive(Clone, Copy)]
pub struct Mounted(pub RwSignal<bool>);

impl Mounted {
	/// Provides the page's mounted state unless the caller already did: the
	/// browser provides `true` before hydrating, and every server render
	/// stays `false`, so its effects never read the fables library.
	pub fn provide(mounted: bool) {
		if use_context::<Self>().is_none() {
			provide_context(Self(RwSignal::new(mounted)));
		}
	}
}
