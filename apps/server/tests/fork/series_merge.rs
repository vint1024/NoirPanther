use models::{
	entity::{media, media_metadata, series},
	shared::enums::{FileStatus, SeriesKind},
};
use sea_orm::{
	ActiveModelTrait, ActiveValue::Set, ColumnTrait, EntityTrait, QueryFilter,
	sea_query::Expr,
};
use serde_json::json;
use stump_core::metadata::membership::resolve_series_membership;
use tests::fake_data;

use crate::common::{TestApp, series::setup_single_series_with_n_books};

/// A2: folders that hold one work split across several directories can be merged into a single
/// series, and the merge can be undone. The books move; the folders on disk are untouched, and a
/// later scan keeps sending them to the target (that mapping is what `mergedSources` records).
#[tokio::test]
async fn series_can_be_merged_and_unmerged() {
	let app = TestApp::new_with_default_user().await;
	let library = fake_data::Library {
		id: Some("merge_lib".to_string()),
		name: Some("Merge library".to_string()),
		..Default::default()
	}
	.insert(app.conn())
	.await;

	let (target, _) = setup_single_series_with_n_books(
		&app,
		fake_data::Series {
			id: Some("merge_target".to_string()),
			name: Some("Target".to_string()),
			library_id: Some(library.id.clone()),
			..Default::default()
		},
		1,
	)
	.await;
	let (source, source_books) = setup_single_series_with_n_books(
		&app,
		fake_data::Series {
			id: Some("merge_source".to_string()),
			name: Some("Source".to_string()),
			library_id: Some(library.id.clone()),
			..Default::default()
		},
		2,
	)
	.await;

	let merged = app
		.execute_gql(
			r#"mutation Merge($targetId: ID!, $sourceIds: [ID!]!) {
				mergeSeries(targetId: $targetId, sourceIds: $sourceIds) {
					id
					mergedSources { path }
				}
			}"#,
			Some(json!({ "targetId": target.id, "sourceIds": [source.id] })),
		)
		.await;
	assert!(
		merged.get("errors").is_none(),
		"mergeSeries failed: {merged:#}"
	);
	assert_eq!(
		merged["data"]["mergeSeries"]["mergedSources"]
			.as_array()
			.map(|sources| sources.len()),
		Some(1),
		"the merged folder must be recorded: {merged:#}"
	);

	// the books themselves moved to the target series
	for book in &source_books {
		let moved = media::Entity::find()
			.filter(media::Column::Id.eq(book.id.clone()))
			.one(app.conn())
			.await
			.expect("query")
			.expect("book still exists");
		assert_eq!(
			moved.series_id.as_deref(),
			Some(target.id.as_str()),
			"book {} did not move into the target series",
			book.name
		);
	}

	let unmerged = app
		.execute_gql(
			r#"mutation Unmerge($id: ID!) { unmergeSeries(id: $id) { id mergedSources { path } } }"#,
			// the merge is undone from the series that absorbed the folders
			Some(json!({ "id": target.id })),
		)
		.await;
	assert!(
		unmerged.get("errors").is_none(),
		"unmergeSeries failed: {unmerged:#}"
	);

	let target_after = app
		.execute_gql(
			r#"query Series($id: ID!) { seriesById(id: $id) { mergedSources { path } } }"#,
			Some(json!({ "id": target.id })),
		)
		.await;
	assert_eq!(
		target_after["data"]["seriesById"]["mergedSources"]
			.as_array()
			.map(|sources| sources.len()),
		Some(0),
		"unmerge must drop the recorded folder: {target_after:#}"
	);
}

/// The series a book belongs to right now
async fn book_series(app: &TestApp, id: &str) -> Option<String> {
	media::Entity::find_by_id(id.to_string())
		.one(app.conn())
		.await
		.expect("query")
		.expect("the book still exists")
		.series_id
}

/// A virtual series of a metadata-organized library (Stump 0.1.16) and one of its books, whose
/// metadata names the series
async fn virtual_series_with_book(
	app: &TestApp,
	library_id: &str,
	id: &str,
	name: &str,
) -> (series::Model, media::Model) {
	let series = series::ActiveModel {
		id: Set(id.to_string()),
		name: Set(name.to_string()),
		path: Set(None),
		kind: Set(SeriesKind::Virtual),
		library_id: Set(Some(library_id.to_string())),
		status: Set(FileStatus::Ready),
		..Default::default()
	}
	.insert(app.conn())
	.await
	.expect("insert a virtual series");
	let book = fake_data::Media {
		id: Some(format!("{id}_book")),
		name: Some(format!("{name} 001")),
		series_id: series.id.clone(),
		metadata: Some(fake_data::MediaMetadata::default()),
		..Default::default()
	}
	.insert(app.conn())
	.await;
	// the book's metadata names its series — that is what the membership resolver reads
	media_metadata::Entity::update_many()
		.col_expr(media_metadata::Column::Series, Expr::value(name))
		.filter(media_metadata::Column::MediaId.eq(book.id.clone()))
		.exec(app.conn())
		.await
		.expect("set the book's series metadata");
	(series, book)
}

/// A2 in metadata-organized libraries (owner, 2026-12-21: «сделать сразу в 0.1.16-r1"): there a
/// series has no folder — it is the series name in the books' metadata — so the merge is kept
/// by NAME. Books naming the merged series stay in the target even when the server resolves
/// their series again (a rescan, a metadata change), and un-merging gives the name its own
/// series back.
#[tokio::test]
async fn virtual_series_are_merged_by_name_and_unmerged() {
	let app = TestApp::new_with_default_user().await;
	let library = fake_data::Library {
		id: Some("meta_lib".to_string()),
		name: Some("Metadata library".to_string()),
		..Default::default()
	}
	.insert(app.conn())
	.await;

	let (target, _) =
		virtual_series_with_book(&app, &library.id, "v_target", "Discworld").await;
	let (source, source_book) =
		virtual_series_with_book(&app, &library.id, "v_source", "Disc World").await;

	let merged = app
		.execute_gql(
			r#"mutation Merge($targetId: ID!, $sourceIds: [ID!]!) {
				mergeSeries(targetId: $targetId, sourceIds: $sourceIds) {
					id
					mergedSources { name path }
				}
			}"#,
			Some(json!({ "targetId": target.id, "sourceIds": [source.id] })),
		)
		.await;
	assert!(
		merged.get("errors").is_none(),
		"mergeSeries failed: {merged:#}"
	);
	assert_eq!(
		merged["data"]["mergeSeries"]["mergedSources"],
		json!([{ "name": "Disc World", "path": null }]),
		"the merged name must be recorded, without a folder: {merged:#}"
	);

	assert_eq!(
		book_series(&app, &source_book.id).await.as_deref(),
		Some(target.id.as_str()),
		"the book moves into the target series"
	);
	assert!(
		series::Entity::find_by_id(source.id.clone())
			.one(app.conn())
			.await
			.expect("query")
			.is_none(),
		"the merged series is gone"
	);

	// What a rescan or a metadata change does: resolve the book's series by its name again.
	// The merged name must lead to the target and must not bring its own series back
	let (resolved, created) = resolve_series_membership(
		app.conn(),
		&library.id,
		&[Some("Disc World".to_string())],
	)
	.await
	.expect("resolve the merged name");
	assert_eq!(resolved, vec![Some(target.id.clone())]);
	assert_eq!(created, 0, "no series is created for a merged name");

	// merging a folder series into a metadata series is refused
	let folder_series = fake_data::Series {
		id: Some("folder_series".to_string()),
		name: Some("Folder".to_string()),
		library_id: Some(library.id.clone()),
		..Default::default()
	}
	.insert(app.conn())
	.await;
	let mixed = app
		.execute_gql(
			r#"mutation Merge($targetId: ID!, $sourceIds: [ID!]!) {
				mergeSeries(targetId: $targetId, sourceIds: $sourceIds) { id }
			}"#,
			Some(json!({ "targetId": target.id, "sourceIds": [folder_series.id] })),
		)
		.await;
	assert!(
		mixed.get("errors").is_some(),
		"a folder series must not be merged into a metadata series: {mixed:#}"
	);

	let unmerged = app
		.execute_gql(
			r#"mutation Unmerge($id: ID!) { unmergeSeries(id: $id) { id mergedSources { name } } }"#,
			Some(json!({ "id": target.id })),
		)
		.await;
	assert!(
		unmerged.get("errors").is_none(),
		"unmergeSeries failed: {unmerged:#}"
	);

	// the name has its own series again, with its book
	let restored = series::Entity::find()
		.filter(series::Column::LibraryId.eq(library.id.clone()))
		.filter(series::Column::Name.eq("Disc World"))
		.one(app.conn())
		.await
		.expect("query")
		.expect("un-merging restores a series named after the merged name");
	assert_eq!(restored.kind, SeriesKind::Virtual);
	assert_eq!(
		book_series(&app, &source_book.id).await.as_deref(),
		Some(restored.id.as_str()),
		"the book goes back to its own series"
	);
	let target_after = app
		.execute_gql(
			r#"query Series($id: ID!) { seriesById(id: $id) { mergedSources { name } } }"#,
			Some(json!({ "id": target.id })),
		)
		.await;
	assert_eq!(
		target_after["data"]["seriesById"]["mergedSources"],
		json!([]),
		"unmerge drops the recorded name: {target_after:#}"
	);
}
