//! The studio's server functions, and the query scopes the screens read them
//! through.
//!
//! Each body runs only on the server, where it hands the work to
//! `fables_studio_backend` on a blocking thread: rendering a book is CPU work,
//! and a video can take minutes. In the browser each one is a typed call to
//! its `/api/<name>` route. `#[api]` publishes them, so `leptoskit rpc spec`
//! describes them too.

use std::time::Duration;

use fables_studio_shared::Made;
use fables_studio_shared::MakeRequest;
use fables_studio_shared::StoryPage;
use fables_studio_shared::WorldCard;
use fables_studio_shared::WorldPage;
use leptos::prelude::Effect;
use leptos::prelude::Get;
use leptos::prelude::RwSignal;
use leptos::prelude::ServerFnError;
use leptos::prelude::Set;
use leptos::prelude::provide_context;
use leptos::prelude::use_context;
use leptos::server;
use leptoskit::query::QueryScope;
use leptoskit::query::RetryPolicy;
use leptoskit::rpc::FnError;
use leptoskit::rpc::api;

/// Every world in the repository, by folder.
#[api(crate = "leptoskit::rpc", tag = "worlds")]
#[server(endpoint = "worlds")]
pub async fn worlds() -> Result<Vec<WorldCard>, ServerFnError> {
	fables_studio_backend::run(fables_studio_backend::worlds)
		.await
		.map_err(ServerFnError::new)
}

/// A world's cast and books.
///
/// # Arguments
///
/// * `folder` - The world's folder under `worlds/`.
#[api(crate = "leptoskit::rpc", tag = "worlds")]
#[server(endpoint = "world")]
pub async fn world(folder: String) -> Result<WorldPage, ServerFnError> {
	fables_studio_backend::run(move || fables_studio_backend::world(&folder))
		.await
		.map_err(ServerFnError::new)
}

/// A book's title and script.
///
/// # Arguments
///
/// * `world` - The world's folder under `worlds/`.
/// * `story` - The book's folder under the world's `stories/`.
#[api(crate = "leptoskit::rpc", tag = "stories")]
#[server(endpoint = "story")]
pub async fn story(world: String, story: String) -> Result<StoryPage, ServerFnError> {
	fables_studio_backend::run(move || fables_studio_backend::story(&world, &story))
		.await
		.map_err(ServerFnError::new)
}

/// Makes proofs, a storyboard, a preview video, an ePub or print PDFs from a
/// book, under the repository's `out/`, and says where they went.
///
/// # Arguments
///
/// * `request` - The book, and what to make from it.
#[api(crate = "leptoskit::rpc", tag = "stories")]
#[server(endpoint = "make")]
pub async fn make(request: MakeRequest) -> Result<Made, ServerFnError> {
	fables_studio_backend::run(move || fables_studio_backend::make(&request))
		.await
		.map_err(ServerFnError::new)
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
	QueryScope::new(|()| async { worlds().await.map_err(FnError::from) })
		.with_name("worlds")
		.with_stale_time(FRESH)
		.with_retry(RetryPolicy::Never)
}

/// One world, by folder.
pub fn world_scope() -> QueryScope<String, WorldPage, FnError> {
	QueryScope::new(|folder| async { world(folder).await.map_err(FnError::from) })
		.with_name("world")
		.with_stale_time(FRESH)
		.with_retry(RetryPolicy::Never)
}

/// One book, by its world's folder and its own.
pub fn story_scope() -> QueryScope<(String, String), StoryPage, FnError> {
	QueryScope::new(|(world, folder)| async { story(world, folder).await.map_err(FnError::from) })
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
	/// Starts false, and turns true once the app has mounted in the browser.
	/// A server render never runs effects, so there it stays false.
	pub fn provide() {
		let mounted = RwSignal::new(false);
		Effect::new(move |_| mounted.set(true));
		provide_context(Mounted(mounted));
	}
}
