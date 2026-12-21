//! NoirPanther: the fork's multi-folder libraries (A1) in upstream's metadata-organized mode
//! (Stump 0.1.16). Upstream walks only the library's primary folder there.

use std::{fs::create_dir_all, path::Path};

use models::{
	entity::{library_config, library_path},
	shared::enums::{FileStatus, OrganizationMode, SeriesKind},
};
use sea_orm::{ActiveModelTrait, ActiveValue::Set};
use tempfile::TempDir;
use tests::fixtures::write_test_epub;

use super::common::TestLibrary;

fn write_ebook(dir: &Path, name: &str, series: Option<&str>) -> String {
	create_dir_all(dir).expect("failed to create dir");
	let path = dir
		.join(format!("{name}.epub"))
		.to_string_lossy()
		.to_string();
	let metadata = series
		.map(|name| format!(r#"<meta name="calibre:series" content="{name}"/>"#))
		.unwrap_or_default();
	write_test_epub(&path, name, &metadata);
	path
}

#[tokio::test]
async fn test_metadata_library_scans_its_extra_folders() {
	let library = TestLibrary::new().await;
	library
		.update_config(library_config::ActiveModel {
			organization_mode: Set(OrganizationMode::Metadata),
			process_metadata: Set(true),
			..Default::default()
		})
		.await;
	let extra = TempDir::new().expect("failed to create the extra folder");
	library_path::ActiveModel {
		library_id: Set(library.library.id.clone()),
		path: Set(extra.path().to_string_lossy().to_string()),
		..Default::default()
	}
	.insert(library.conn())
	.await
	.expect("failed to add the extra folder");

	let main_book = write_ebook(
		&library.path("Becky Chambers"),
		"Wayfarers 1",
		Some("Wayfarers"),
	);
	let extra_book = write_ebook(
		&extra.path().join("More Chambers"),
		"Wayfarers 2",
		Some("Wayfarers"),
	);
	let extra_standalone = write_ebook(extra.path(), "Loose Book", None);

	library.scan().await;
	let snapshot = library.snapshot().await;
	snapshot.assert_unique_media(3);
	let series_of = |path: &str| {
		snapshot
			.media
			.iter()
			.find(|m| m.path == path)
			.unwrap_or_else(|| panic!("no book at {path}"))
			.series_id
			.clone()
	};
	let wayfarers = snapshot
		.series
		.iter()
		.find(|s| s.kind == SeriesKind::Virtual && s.name == "Wayfarers")
		.expect("one virtual series for both folders");
	assert_eq!(
		series_of(&main_book).as_deref(),
		Some(wayfarers.id.as_str())
	);
	assert_eq!(
		series_of(&extra_book).as_deref(),
		Some(wayfarers.id.as_str())
	);
	assert_eq!(series_of(&extra_standalone), None);
	assert!(
		snapshot
			.media
			.iter()
			.all(|m| m.library_id == library.library.id)
	);

	library.assert_rescan_is_noop().await;

	// the extra folder goes away: its books are marked missing, the primary folder's stay
	let gone = extra.path().with_extension("gone");
	std::fs::rename(extra.path(), &gone).expect("failed to move the extra folder away");
	library.scan().await;
	let snapshot = library.snapshot().await;
	let status_of = |path: &str| {
		snapshot
			.media
			.iter()
			.find(|m| m.path == path)
			.unwrap_or_else(|| panic!("no book at {path}"))
			.status
	};
	assert_eq!(status_of(&extra_book), FileStatus::Missing);
	assert_eq!(status_of(&extra_standalone), FileStatus::Missing);
	assert_eq!(status_of(&main_book), FileStatus::Ready);
	std::fs::rename(&gone, extra.path()).expect("failed to put the extra folder back");
}
