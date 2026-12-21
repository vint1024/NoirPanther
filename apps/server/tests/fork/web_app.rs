use crate::common::TestApp;

/// A server whose web build is `client_dir` (the tests otherwise point at a build that isn't
/// there, so any static route answers 404)
async fn server_with_web_build(client_dir: &std::path::Path) -> axum_test::TestServer {
	let mut ctx = stump_core::Ctx::for_testing(tests::db::test_database().await);
	ctx.config = std::sync::Arc::new(stump_core::config::StumpConfig {
		client_dir: client_dir.to_string_lossy().to_string(),
		..stump_core::config::StumpConfig::debug()
	});
	let core = stump_core::StumpCore::from_ctx(ctx);
	core.init_server_config()
		.await
		.expect("failed to init server config");
	core.init_jwt_secrets()
		.await
		.expect("failed to init jwt secrets");
	let app_state = std::sync::Arc::new(core.get_context());
	let router = stump_server::routers::mount(app_state.clone())
		.await
		.with_state(app_state.clone())
		.layer(stump_server::config::session::get_session_layer(app_state));
	let mut server =
		axum_test::TestServer::new(router).expect("failed to create test server");
	server.add_header("user-agent", "stump-server-tests");
	server
}

/// A23/B2: the web app installs to a phone's home screen, which needs the manifest served AS a
/// manifest — when it fell through to the SPA (upstream had no route until 0.1.16), iOS showed a
/// letter icon and the page title instead of the app's name and panther icon. Since 0.1.16 the
/// web build writes it to `assets/` and upstream serves it from there; the old root address must
/// not be mistaken for it.
#[tokio::test]
async fn the_web_manifest_is_served_as_a_manifest() {
	let dist = tempfile::TempDir::new().expect("a temporary web build");
	std::fs::create_dir_all(dist.path().join("assets")).expect("assets folder");
	std::fs::write(
		dist.path().join("assets/manifest.webmanifest"),
		r#"{"name":"NoirPanther","short_name":"NoirPanther"}"#,
	)
	.expect("write the manifest");
	std::fs::write(
		dist.path().join("index.html"),
		"<html><head></head><body></body></html>",
	)
	.expect("write index.html");
	let server = server_with_web_build(dist.path()).await;

	let response = server.get("/assets/manifest.webmanifest").await;
	let content_type = response
		.headers()
		.get("content-type")
		.and_then(|value| value.to_str().ok())
		.unwrap_or_default()
		.to_string();
	assert!(
		response.status_code().is_success(),
		"the manifest is not served: {}",
		response.status_code()
	);
	assert!(
		content_type.starts_with("application/manifest+json"),
		"the manifest must not fall through to the SPA: content-type was `{content_type}`"
	);
	assert!(response.text().contains("NoirPanther"));
	// the security headers cover the static routes too
	assert!(response.headers().get("x-content-type-options").is_some());
}

/// A25: releases are `<Stump version>-r<N>`, and the server tells the owner when a newer one
/// exists. The endpoint has to stay reachable (and keep its name) for that notice to work.
#[tokio::test]
async fn the_update_check_endpoint_answers() {
	let app = TestApp::new_with_default_user().await;

	let response = app.get("/api/v2/check-for-update").await;
	assert!(
		response.status_code().is_success(),
		"update check is unreachable: {}",
		response.status_code()
	);
}
