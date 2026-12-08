use serde_json::json;
use tests::fake_data;

use crate::common::{TestApp, book::create_nth_readthrough};

/// `myReadingStats` adds up the seconds of each finished readthrough in SQL. On PostgreSQL the
/// SUM of a bigint column comes back as NUMERIC, which does not decode into an i64, so the whole
/// request failed there — the web's Stats page showed "Failed to load" and the apps got an error —
/// while SQLite, where this suite usually runs, answered happily. The assertions below hold on
/// both; run the suite with `TEST_DATABASE_URL` to see what this guards.
#[tokio::test]
async fn reading_stats_answer_once_a_book_is_finished() {
	let app = TestApp::new_with_default_user().await;
	let db = app.conn();

	let library = fake_data::Library {
		id: Some("stats_library".to_string()),
		name: Some("Stats".to_string()),
		..Default::default()
	}
	.insert(db)
	.await;
	let series = fake_data::Series {
		id: Some("stats_series".to_string()),
		name: Some("Stats".to_string()),
		library_id: Some(library.id.clone()),
		..Default::default()
	}
	.insert(db)
	.await;
	fake_data::Media {
		series_id: series.id.clone(),
		id: Some("stats_book".to_string()),
		name: Some("A finished book".to_string()),
		pages: Some(100),
		..Default::default()
	}
	.insert(db)
	.await;

	// one finished readthrough: two progress updates of 300 seconds each
	create_nth_readthrough(&app, "stats_book", 1).await;

	let response = app
		.execute_gql(
			r#"query Stats($range: DateRangeInput!) {
                myReadingStats(range: $range) {
                    totals { totalSeconds sessionCount finishedCount activeDayCount }
                    dailyActivity { date totalSeconds }
                    dayOfWeek { isoWeekday averageSeconds }
                    timeToFinish { libraryType sampleSize medianActiveSeconds medianCalendarDays }
                }
                myReadingStreaks { currentDays longestDays }
            }"#,
			Some(json!({ "range": { "start": null, "end": null } })),
		)
		.await;
	assert!(
		response.get("errors").is_none(),
		"the reading stats did not load: {response:#}"
	);

	let stats = &response["data"]["myReadingStats"];
	assert_eq!(stats["totals"]["totalSeconds"], 600, "{stats:#}");
	assert_eq!(stats["totals"]["finishedCount"], 1, "{stats:#}");

	let time_to_finish = stats["timeToFinish"].as_array().expect("timeToFinish");
	assert_eq!(time_to_finish.len(), 1, "{stats:#}");
	assert_eq!(time_to_finish[0]["sampleSize"], 1, "{stats:#}");
	assert_eq!(time_to_finish[0]["medianActiveSeconds"], 600, "{stats:#}");

	assert!(
		response["data"]["myReadingStreaks"]["longestDays"]
			.as_i64()
			.is_some(),
		"streaks did not load: {response:#}"
	);
}
