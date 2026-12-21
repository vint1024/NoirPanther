use std::path::Path;

use axum::{
	Router,
	body::Body,
	extract::State,
	http::{HeaderMap, HeaderValue, Request, header},
	response::Html,
	response::IntoResponse,
	response::Response,
	routing::get,
};
use tower::ServiceBuilder;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;

use crate::{
	config::state::AppState,
	errors::{APIError, APIResult},
};

pub const FAVICON: &str = "/favicon.ico";
const SW: &str = "/sw.js";
const INDEX: &str = "/";
const INDEX_HTML: &str = "/index.html";
const MANIFEST: &str = "/assets/manifest.webmanifest";
const ASSETS: &str = "/assets";
const DIST: &str = "/dist";

/// NoirPanther: the web app shipped without a single security header. Book descriptions are
/// rendered as HTML (they come from files downloaded off the internet), the app could be framed
/// by any site, and responses were open to content-type sniffing. These headers close the parts
/// the markup sanitizer cannot: nobody may frame the app, forms cannot post off-site, and
/// images and frames may only come from this server — the EPUB reader renders book content in
/// blob: frames of its own, which is why `frame-src` allows `self` and `blob:` rather than
/// nothing at all. `unsafe-inline` stays because index.html boots with an inline script and
/// the styles are injected at runtime — script injection is already prevented in the renderer.
/// The stack of three `SetResponseHeaderLayer`s, spelled out because `ServiceBuilder` types are
/// built by nesting.
type SecurityHeaders = tower::layer::util::Stack<
	SetResponseHeaderLayer<HeaderValue>,
	tower::layer::util::Stack<
		SetResponseHeaderLayer<HeaderValue>,
		tower::layer::util::Stack<
			SetResponseHeaderLayer<HeaderValue>,
			tower::layer::util::Identity,
		>,
	>,
>;

fn security_headers() -> SecurityHeaders {
	// The readers build their content locally — EPUB pages are blob: frames with blob:
	// stylesheets, PDF rendering runs in a blob: worker — so same-origin blob: and data: are
	// allowed for every resource type they touch. What stays closed is what an injected
	// description could abuse: remote frames and images, off-site form posts, plugins, and
	// framing of the app itself.
	const CSP: &str = "default-src 'self'; \
		script-src 'self' 'unsafe-inline' 'unsafe-eval' blob:; \
		style-src 'self' 'unsafe-inline' blob:; \
		img-src 'self' data: blob:; \
		font-src 'self' data: blob:; \
		media-src 'self' data: blob:; \
		connect-src 'self' ws: wss: blob: data:; \
		worker-src 'self' blob:; \
		frame-src 'self' blob:; object-src 'none'; base-uri 'self'; form-action 'self'; \
		frame-ancestors 'none'";

	ServiceBuilder::new()
		.layer(SetResponseHeaderLayer::if_not_present(
			header::CONTENT_SECURITY_POLICY,
			HeaderValue::from_static(CSP),
		))
		.layer(SetResponseHeaderLayer::if_not_present(
			header::X_CONTENT_TYPE_OPTIONS,
			HeaderValue::from_static("nosniff"),
		))
		.layer(SetResponseHeaderLayer::if_not_present(
			header::REFERRER_POLICY,
			HeaderValue::from_static("strict-origin-when-cross-origin"),
		))
		.into_inner()
}

pub(crate) fn mount(app_state: AppState) -> Router<AppState> {
	let dist_path = Path::new(&app_state.config.client_dir);
	let static_assets = ServiceBuilder::new()
		.layer(SetResponseHeaderLayer::if_not_present(
			header::VARY,
			HeaderValue::from_static("Accept-Encoding"),
		))
		.layer(SetResponseHeaderLayer::overriding(
			header::CACHE_CONTROL,
			HeaderValue::from_static("public, max-age=31536000, immutable, no-transform"),
		))
		.service(
			ServeDir::new(dist_path.join("assets"))
				.precompressed_br()
				.precompressed_gzip(),
		);

	let dist_files = ServiceBuilder::new()
		.layer(SetResponseHeaderLayer::if_not_present(
			header::VARY,
			HeaderValue::from_static("Accept-Encoding"),
		))
		.layer(SetResponseHeaderLayer::if_not_present(
			header::CACHE_CONTROL,
			HeaderValue::from_static("no-cache"),
		))
		.service(
			ServeDir::new(dist_path)
				.precompressed_br()
				.precompressed_gzip(),
		);
	Router::new()
		.route(INDEX, get(index_html))
		.route(INDEX_HTML, get(index_html))
		.route(FAVICON, get(favicon))
		.route(SW, get(serve_sw))
		.route(MANIFEST, get(serve_manifest))
		.nest_service(ASSETS, static_assets)
		.nest_service(DIST, dist_files)
		.fallback(get(index_html))
		// NoirPanther: applied last so it covers every route above, including the fallback
		.layer(security_headers())
}

pub(crate) fn relative_favicon_path() -> String {
	format!("{ASSETS}{FAVICON}")
}

// https://github.com/tokio-rs/axum/discussions/608#discussioncomment-7772294
async fn favicon(
	State(ctx): State<AppState>,
	headers: HeaderMap,
) -> APIResult<impl IntoResponse> {
	let mut response = serve_dist_file(ctx, headers, "favicon.ico").await?;
	response.headers_mut().insert(
		header::CACHE_CONTROL,
		HeaderValue::from_static("public, max-age=86400"),
	);

	Ok(response)
}

async fn index_html(State(ctx): State<AppState>) -> APIResult<impl IntoResponse> {
	let html =
		tokio::fs::read_to_string(Path::new(&ctx.config.client_dir).join("index.html"))
			.await
			.map_err(|e| APIError::InternalServerError(e.to_string()))?;
	Ok((
		[(header::CACHE_CONTROL, "no-cache, no-store, must-revalidate")],
		Html(index_with_base_path(&html, &ctx.config.base_path)),
	))
}

fn index_with_base_path(html: &str, base_path: &str) -> String {
	html.replacen("<head>", &format!("<head><base href=\"{base_path}/\">"), 1)
}

async fn serve_sw(
	State(ctx): State<AppState>,
	headers: HeaderMap,
) -> APIResult<impl IntoResponse> {
	serve_with_no_cache(ctx, headers, "sw.js").await
}

async fn serve_manifest(
	State(ctx): State<AppState>,
	headers: HeaderMap,
) -> APIResult<impl IntoResponse> {
	serve_with_no_store(ctx, headers, "assets/manifest.webmanifest").await
}

async fn serve_with_no_cache(
	ctx: AppState,
	headers: HeaderMap,
	path: &str,
) -> APIResult<Response> {
	let mut response = serve_dist_file(ctx, headers, path).await?;
	response.headers_mut().insert(
		header::CACHE_CONTROL,
		HeaderValue::from_static("no-cache, no-store, must-revalidate"),
	);

	Ok(response)
}

async fn serve_with_no_store(
	ctx: AppState,
	headers: HeaderMap,
	path: &str,
) -> APIResult<Response> {
	// Manifest and bootstrap must bypass caches.
	let mut response = serve_dist_file(ctx, headers, path).await?;
	response.headers_mut().insert(
		header::CACHE_CONTROL,
		HeaderValue::from_static("no-cache, no-store, must-revalidate"),
	);

	Ok(response)
}

async fn serve_dist_file(
	ctx: AppState,
	headers: HeaderMap,
	path: &str,
) -> APIResult<Response> {
	let mut req = Request::new(Body::empty());
	*req.headers_mut() = headers;

	match ServeFile::new(Path::new(&ctx.config.client_dir).join(path))
		.try_call(req)
		.await
	{
		Ok(res) => Ok(res.into_response()),
		Err(e) => {
			tracing::error!(error = ?e, path, "Error serving dist file");
			Err(APIError::InternalServerError(e.to_string()))
		},
	}
}
