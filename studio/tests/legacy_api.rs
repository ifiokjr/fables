//! The old `POST /api/<name>` routes, called the way clients built with
//! leptos_macro 0.9.0-rc1 called them: `PostUrl` form bodies, not JSON.
//!
//! The requests go through the real router, so they prove the aliases decode
//! the old wire and hand the work to the same typed handlers `/rpc` uses. The
//! `make` proof stops at deserialization, and at an unknown book, so no media
//! is generated.

use fables_studio_app::api::MakeArgs;
use fables_studio_app::api::ssr;
use fables_studio_shared::Make;
use fables_studio_shared::MakeRequest;
use leptoskit::server::axum::body::Body;
use leptoskit::server::axum::body::to_bytes;
use leptoskit::server::axum::http::Request;
use leptoskit::server::axum::http::StatusCode;
use leptoskit::server::axum::http::header::CONTENT_TYPE;
use serde_json::Value;
use tower::ServiceExt;

/// The world and book the checks read: both are in the repository.
const WORLD: &str = "tramline";
const STORY: &str = "zia-rings-the-bell";

const FORM: &str = "application/x-www-form-urlencoded";
const JSON: &str = "application/json";

/// Sends one POST through the studio's routes, as a fresh server would.
async fn post(uri: &str, content_type: &str, body: &str) -> (StatusCode, String) {
	let request = Request::builder()
		.method("POST")
		.uri(uri)
		.header(CONTENT_TYPE, content_type)
		.body(Body::from(body.to_owned()))
		.expect("a well-formed request");
	let response = ssr::router::<()>()
		.oneshot(request)
		.await
		.expect("the router answers");
	let status = response.status();
	let bytes = to_bytes(response.into_body(), usize::MAX)
		.await
		.expect("the response body");
	let body = String::from_utf8(bytes.to_vec()).expect("a UTF-8 body");
	(status, body)
}

/// One old form call, and its `/rpc` JSON equivalent, answering the same.
async fn same(form: (&str, &str), json: (&str, &str)) -> Value {
	let (form_status, form_body) = post(form.0, FORM, form.1).await;
	let (json_status, json_body) = post(json.0, JSON, json.1).await;
	assert_eq!(form_status, StatusCode::OK, "{form_body}");
	assert_eq!(json_status, StatusCode::OK, "{json_body}");
	let form: Value = serde_json::from_str(&form_body).expect("the form answer is JSON");
	let json: Value = serde_json::from_str(&json_body).expect("the JSON answer is JSON");
	assert_eq!(form, json);
	form
}

#[tokio::test]
async fn legacy_form_worlds_works_and_matches_rpc_json() {
	let worlds = same(("/api/worlds", ""), ("/rpc/worlds", "{}")).await;
	let worlds = worlds.as_array().expect("a list of worlds");
	assert!(
		worlds.iter().any(|world| world["folder"] == WORLD),
		"{WORLD} is in {worlds:?}"
	);
}

#[tokio::test]
async fn legacy_form_world_works_and_matches_rpc_json() {
	let world = same(
		("/api/world", "folder=tramline"),
		("/rpc/world", r#"{"folder":"tramline"}"#),
	)
	.await;
	assert_eq!(world["card"]["folder"], WORLD);
	assert!(
		world["stories"]
			.as_array()
			.is_some_and(|stories| !stories.is_empty()),
		"{world}"
	);
}

#[tokio::test]
async fn legacy_form_story_works_and_matches_rpc_json() {
	let story = same(
		("/api/story", "world=tramline&story=zia-rings-the-bell"),
		(
			"/rpc/story",
			r#"{"world":"tramline","story":"zia-rings-the-bell"}"#,
		),
	)
	.await;
	assert_eq!(story["card"]["folder"], STORY);
	assert!(
		story["pages"]
			.as_array()
			.is_some_and(|pages| !pages.is_empty()),
		"{story}"
	);
}

#[test]
fn legacy_make_form_body_decodes_without_making_media() {
	// Exactly what the old client's `serde_qs` encoding sent for
	// `make(request: MakeRequest)`: the nested `request` struct in brackets.
	let body = format!("request[world]={WORLD}&request[story]={STORY}&request[make]=Proofs");
	let args: MakeArgs = ssr::legacy_args(&body).expect("the old make body decodes");
	assert_eq!(
		args.request,
		MakeRequest {
			world: WORLD.to_owned(),
			story: STORY.to_owned(),
			make: Make::Proofs,
		}
	);
}

#[tokio::test]
async fn legacy_form_make_route_decodes_before_failing_on_an_unknown_book() {
	// The nested form body reaches the typed handler; the unknown book stops
	// it in validation, before any page, video, ePub or PDF is written.
	let (status, body) = post(
		"/api/make",
		FORM,
		"request[world]=tramline&request[story]=no-such-book&request[make]=Proofs",
	)
	.await;
	assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
	assert!(body.starts_with("ServerError|"), "{body}");
	assert!(body.contains("no-such-book"), "{body}");
}
