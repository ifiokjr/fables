//! The backend's own HTTP routes: its health check, which deployments call,
//! and the `#[api]` description `leptoskit rpc spec` exports.

use fables_studio_shared::Health;
use leptoskit::server::axum::Json;
use leptoskit::server::axum::Router;
use leptoskit::server::axum::http::StatusCode;
use leptoskit::server::axum::routing::get;
use leptoskit_rpc::ServerFnError;
use leptoskit_rpc::api;
use leptoskit_rpc::server_fn::codec::GetUrl;
use leptoskit_rpc::server_fn::server;

/// Reports whether the backend is ready to receive requests.
#[api(name = "health", tag = "health")]
// `name` keeps the struct `#[server]` generates apart from the `Health` it
// returns.
#[server(name = CheckHealth, prefix = "/api", endpoint = "health", input = GetUrl)]
pub async fn health_route() -> Result<Health, ServerFnError> {
	Ok(Health { ready: true })
}

/// `GET /api/health`: whether a server can receive requests.
pub fn router<S>() -> Router<S>
where
	S: Clone + Send + Sync + 'static,
{
	Router::new().route("/api/health", get(health))
}

async fn health() -> Result<Json<Health>, (StatusCode, String)> {
	health_route().await.map(Json).map_err(failed)
}

/// Words the client classifies as a server failure, as
/// [`FnError::from_wire`](leptoskit_rpc::FnError::from_wire) reads it.
fn failed(error: ServerFnError) -> (StatusCode, String) {
	(
		StatusCode::INTERNAL_SERVER_ERROR,
		format!("ServerError|{error}"),
	)
}
