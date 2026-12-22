//! The RPC specification the CLI exports.
//!
//! `leptoskit rpc spec` and `leptoskit rpc generate` run the server binary
//! with `LEPTOSKIT_RPC_SPEC_OUT` set and read what it writes, so the export
//! has to happen before the entrypoint reads configuration or binds a port.

use std::process::Command;

use leptoskit_rpc::spec::ApiSpec;
use leptoskit_rpc::spec::SPEC_DESCRIPTION_ENV;
use leptoskit_rpc::spec::SPEC_LIVE_PATH_ENV;
use leptoskit_rpc::spec::SPEC_PATH_ENV;
use leptoskit_rpc::spec::SPEC_SERVERS_ENV;
use leptoskit_rpc::spec::SPEC_SERVICE_ENV;
use leptoskit_rpc::spec::SPEC_TITLE_ENV;
use leptoskit_rpc::spec::SPEC_VERSION_ENV;

#[test]
fn the_export_exits_before_listening_and_names_all_five_routes() {
	let out = std::env::temp_dir().join(format!(
		"fables-studio-rpc-spec-{}.json",
		std::process::id()
	));
	let output = Command::new(env!("CARGO_BIN_EXE_fables_studio"))
		.env("LEPTOSKIT_RPC_SPEC_OUT", &out)
		// An address that cannot parse: the export must exit before the
		// entrypoint reads it, so a regression fails at once instead of
		// binding a port and waiting.
		.env("LEPTOSKIT_SITE_ADDR", "not-a-socket-address")
		.env_remove(SPEC_PATH_ENV)
		.env_remove(SPEC_SERVICE_ENV)
		.env_remove(SPEC_TITLE_ENV)
		.env_remove(SPEC_VERSION_ENV)
		.env_remove(SPEC_DESCRIPTION_ENV)
		.env_remove(SPEC_SERVERS_ENV)
		.env_remove(SPEC_LIVE_PATH_ENV)
		.output()
		.expect("run the studio server");
	let stderr = String::from_utf8_lossy(&output.stderr);
	let stdout = String::from_utf8_lossy(&output.stdout);
	assert!(output.status.success(), "{stderr}");
	assert!(
		stderr.contains("wrote the RPC specification to"),
		"{stderr}"
	);
	assert!(!stdout.contains("listening"), "{stdout}");

	let written = std::fs::read_to_string(&out).expect("the exported spec");
	let _ = std::fs::remove_file(&out);
	let spec = ApiSpec::from_json(&written).expect("the spec parses");
	let routes = spec
		.functions
		.iter()
		.map(|function| {
			(
				function.name.as_str(),
				function.method.as_str(),
				function.path.as_str(),
			)
		})
		.collect::<Vec<_>>();
	assert_eq!(
		routes,
		[
			("health", "GET", "/api/health"),
			("make", "POST", "/rpc/make"),
			("story", "POST", "/rpc/story"),
			("world", "POST", "/rpc/world"),
			("worlds", "POST", "/rpc/worlds"),
		]
	);
	assert_eq!(spec.rpc_path, "/rpc");
}
