//! NoirPanther: reporting and blocking in book clubs, and the paging of a chat they sit in.

use chrono::{Duration, Utc};
use models::{
	entity::{
		book_club, book_club_book_suggestion, book_club_discussion,
		book_club_discussion_message, book_club_discussion_message_reaction,
		book_club_invitation, book_club_member,
	},
	shared::{
		book_club::{BookClubMemberRole, BookClubSuggestionStatus},
		enums::UserPermission,
	},
};
use sea_orm::{ActiveValue::Set, EntityTrait, prelude::DateTimeWithTimeZone};
use serde_json::{Value, json};

use crate::common::{
	TestApp,
	account::{CreateTestUser, TestUser},
};

const CLUB: &str = "reported_club";
const TALK: &str = "reported_talk";

struct Club {
	creator: TestUser,
	moderator: TestUser,
	reader: TestUser,
	/// the one who is rude
	troll: TestUser,
}

fn membership(user: &TestUser) -> String {
	format!("{}-membership", user.username)
}

async fn person(app: &TestApp, name: &str, role: Option<BookClubMemberRole>) -> TestUser {
	let user = CreateTestUser {
		username: name.to_string(),
		password: "password".to_string(),
		permissions: vec![UserPermission::AccessBookClub],
		..Default::default()
	}
	.insert(app)
	.await;
	if let Some(role) = role {
		book_club_member::Entity::insert(book_club_member::ActiveModel {
			id: Set(membership(&user)),
			hide_progress: Set(false),
			role: Set(role),
			joined_at: Set(Utc::now().into()),
			user_id: Set(user.id.clone()),
			book_club_id: Set(CLUB.to_string()),
			..Default::default()
		})
		.exec(app.conn())
		.await
		.expect("member insert");
	}
	user
}

/// A private club the server owner isn't in, with one discussion
async fn setup(app: &TestApp) -> Club {
	book_club::Entity::insert(book_club::ActiveModel {
		id: Set(CLUB.to_string()),
		name: Set("Not always polite".to_string()),
		slug: Set("not-always-polite".to_string()),
		is_private: Set(true),
		created_at: Set(Utc::now().into()),
		..Default::default()
	})
	.exec(app.conn())
	.await
	.expect("club insert");
	book_club_discussion::Entity::insert(book_club_discussion::ActiveModel {
		id: Set(TALK.to_string()),
		is_locked: Set(false),
		is_archived: Set(false),
		is_pinned: Set(false),
		title: Set(Some("The book".to_string())),
		created_at: Set(Utc::now().into()),
		book_club_id: Set(CLUB.to_string()),
		..Default::default()
	})
	.exec(app.conn())
	.await
	.expect("discussion insert");

	Club {
		creator: person(app, "creator", Some(BookClubMemberRole::Creator)).await,
		moderator: person(app, "moderator", Some(BookClubMemberRole::Moderator)).await,
		reader: person(app, "reader", Some(BookClubMemberRole::Member)).await,
		troll: person(app, "troll", Some(BookClubMemberRole::Member)).await,
	}
}

struct Said<'a> {
	by: &'a TestUser,
	/// minutes ago
	ago: i64,
	pinned: bool,
	thread_of: Option<&'a str>,
	quotes: Option<&'a str>,
}

impl<'a> Said<'a> {
	fn by(by: &'a TestUser, ago: i64) -> Self {
		Self {
			by,
			ago,
			pinned: false,
			thread_of: None,
			quotes: None,
		}
	}
}

async fn say(app: &TestApp, id: &str, said: Said<'_>) {
	say_at(
		app,
		id,
		said.by,
		(Utc::now() - Duration::minutes(said.ago)).into(),
		said.pinned,
		said.thread_of,
		said.quotes,
	)
	.await;
}

async fn say_at(
	app: &TestApp,
	id: &str,
	by: &TestUser,
	at: DateTimeWithTimeZone,
	pinned: bool,
	thread_of: Option<&str>,
	quotes: Option<&str>,
) {
	// straight into the table: the entity's hook would put "now" for the time
	book_club_discussion_message::Entity::insert(
		book_club_discussion_message::ActiveModel {
			id: Set(id.to_string()),
			content: Set(format!("text of {id}")),
			timestamp: Set(at),
			is_pinned_message: Set(pinned),
			parent_message_id: Set(thread_of.map(str::to_string)),
			reply_to_message_id: Set(quotes.map(str::to_string)),
			discussion_id: Set(TALK.to_string()),
			member_id: Set(Some(membership(by))),
			book_club_id: Set(CLUB.to_string()),
			..Default::default()
		},
	)
	.exec(app.conn())
	.await
	.expect("message insert");
}

async fn ask(app: &TestApp, who: &TestUser, query: &str, variables: Value) -> Value {
	app.execute_gql_with_token(query, Some(variables), &who.token)
		.await
}

async fn data(app: &TestApp, who: &TestUser, query: &str, variables: Value) -> Value {
	let response = ask(app, who, query, variables).await;
	assert!(response.get("errors").is_none(), "{response:#}");
	response["data"].clone()
}

async fn chat(app: &TestApp, who: &TestUser) -> Vec<Value> {
	data(
		app,
		who,
		r#"query Chat($id: ID!) {
            bookClubDiscussionMessages(discussionId: $id, pagination: { limit: 50 }) {
                nodes {
                    id content threadChildrenCount
                    replyTo { id }
                    reactions { emoji count }
                    threadChildren { id }
                }
            }
        }"#,
		json!({ "id": TALK }),
	)
	.await["bookClubDiscussionMessages"]["nodes"]
		.as_array()
		.expect("nodes")
		.clone()
}

fn ids(nodes: &[Value]) -> Vec<&str> {
	nodes
		.iter()
		.map(|n| n["id"].as_str().expect("id"))
		.collect()
}

async fn message_count(app: &TestApp, who: &TestUser) -> i64 {
	data(
		app,
		who,
		"query Count($id: ID!) { bookClubDiscussion(id: $id) { messageCount } }",
		json!({ "id": TALK }),
	)
	.await["bookClubDiscussion"]["messageCount"]
		.as_i64()
		.expect("count")
}

async fn report(
	app: &TestApp,
	who: &TestUser,
	kind: &str,
	target: &str,
	reason: &str,
) -> Value {
	ask(
		app,
		who,
		r#"mutation Report($input: BookClubReportInput!) {
            reportBookClubContent(input: $input)
        }"#,
		json!({ "input": { "kind": kind, "targetId": target, "reason": reason } }),
	)
	.await
}

async fn outcome(app: &TestApp, who: &TestUser, kind: &str, target: &str) -> String {
	let response = report(app, who, kind, target, "ABUSE").await;
	assert!(response.get("errors").is_none(), "{response:#}");
	response["data"]["reportBookClubContent"]
		.as_str()
		.expect("outcome")
		.to_string()
}

async fn reports(app: &TestApp, token: &str, club: Option<&str>) -> Value {
	app.execute_gql_with_token(
		r#"query Reports($club: ID) {
            bookClubReports(bookClubId: $club) {
                id kind reasons reportedBy content canRemoveMember messageId suggestionId
                member { id username userId }
                bookClub { id }
                discussion { id displayName }
            }
        }"#,
		Some(json!({ "club": club })),
		token,
	)
	.await
}

async fn open_reports(app: &TestApp, who: &TestUser) -> Vec<Value> {
	let response = reports(app, &who.token, Some(CLUB)).await;
	assert!(response.get("errors").is_none(), "{response:#}");
	response["data"]["bookClubReports"]
		.as_array()
		.expect("reports")
		.clone()
}

async fn decide(app: &TestApp, token: &str, report: &Value, action: &str) -> Value {
	app.execute_gql_with_token(
		r#"mutation Decide($id: ID!, $action: BookClubReportAction!) {
            resolveBookClubReport(reportId: $id, action: $action)
        }"#,
		Some(json!({ "id": report["id"], "action": action })),
		token,
	)
	.await
}

async fn block(app: &TestApp, who: &TestUser, whom: &TestUser, on: bool) {
	let mutation = if on { "blockUser" } else { "unblockUser" };
	data(
		app,
		who,
		&format!("mutation Block($id: ID!) {{ {mutation}(userId: $id) }}"),
		json!({ "id": whom.id }),
	)
	.await;
}

/// Whoever is blocked is gone for the one who blocked them — not only from the list, but from the
/// counts, quotes, threads and reactions, any of which would bring them back — and for nobody else.
#[tokio::test]
async fn a_blocked_person_is_gone_everywhere_for_the_one_who_blocked_them() {
	let app = TestApp::new_with_default_user().await;
	let club = setup(&app).await;
	say(&app, "polite", Said::by(&club.creator, 30)).await;
	say(&app, "rude", Said::by(&club.troll, 20)).await;
	let answer = Said {
		quotes: Some("rude"),
		..Said::by(&club.creator, 10)
	};
	say(&app, "answer", answer).await;
	for (id, by) in [
		("thread-troll", &club.troll),
		("thread-creator", &club.creator),
	] {
		let reply = Said {
			thread_of: Some("polite"),
			..Said::by(by, 5)
		};
		say(&app, id, reply).await;
	}
	for by in [&club.troll, &club.creator] {
		book_club_discussion_message_reaction::Entity::insert(
			book_club_discussion_message_reaction::ActiveModel {
				id: Set(format!("reaction-{}", by.username)),
				created_at: Set(Utc::now().into()),
				emoji: Set(Some("👍".to_string())),
				custom_emoji_id: Set(None),
				member_id: Set(membership(by)),
				message_id: Set("polite".to_string()),
			},
		)
		.exec(app.conn())
		.await
		.expect("reaction insert");
	}
	suggest(&app, "troll-book", &club.troll).await;
	suggest(&app, "creator-book", &club.creator).await;

	assert_eq!(
		ids(&chat(&app, &club.reader).await),
		["answer", "rude", "polite"]
	);
	assert_eq!(message_count(&app, &club.reader).await, 5);

	block(&app, &club.reader, &club.troll, true).await;
	block(&app, &club.reader, &club.troll, true).await; // twice is once

	let seen = chat(&app, &club.reader).await;
	assert_eq!(ids(&seen), ["answer", "polite"]);
	assert!(
		seen[0]["replyTo"].is_null(),
		"the quote shows them: {seen:#?}"
	);
	assert_eq!(seen[1]["threadChildrenCount"], 1);
	assert_eq!(
		ids(seen[1]["threadChildren"].as_array().unwrap()),
		["thread-creator"]
	);
	assert_eq!(seen[1]["reactions"][0]["count"], 1);
	assert_eq!(message_count(&app, &club.reader).await, 3);
	assert_eq!(suggestions(&app, &club.reader).await, ["creator-book"]);
	let direct = ask(
		&app,
		&club.reader,
		"query { bookClubDiscussionMessage(id: \"rude\") { content } }",
		json!({}),
	)
	.await;
	assert!(direct.get("errors").is_some(), "{direct:#}");

	// nobody else notices, the blocked person least of all
	for other in [&club.creator, &club.troll] {
		assert_eq!(ids(&chat(&app, other).await), ["answer", "rude", "polite"]);
	}

	// listed under the name they go by in the club, which is all the reader knows them by
	book_club_member::Entity::update(book_club_member::ActiveModel {
		id: Set(membership(&club.troll)),
		display_name: Set(Some("Billy Goat".to_string())),
		..Default::default()
	})
	.exec(app.conn())
	.await
	.expect("give the troll a name");
	let blocked = data(
		&app,
		&club.reader,
		"query { blockedUsers { id username displayName } }",
		json!({}),
	)
	.await;
	assert_eq!(
		blocked["blockedUsers"],
		json!([{ "id": club.troll.id, "username": "troll", "displayName": "Billy Goat" }])
	);

	block(&app, &club.reader, &club.troll, false).await;
	assert_eq!(
		ids(&chat(&app, &club.reader).await),
		["answer", "rude", "polite"]
	);
}

#[tokio::test]
async fn nobody_blocks_themselves_or_someone_who_is_not_there() {
	let app = TestApp::new_with_default_user().await;
	let club = setup(&app).await;
	for id in [club.reader.id.as_str(), "nobody"] {
		let response = ask(
			&app,
			&club.reader,
			"mutation Block($id: ID!) { blockUser(userId: $id) }",
			json!({ "id": id }),
		)
		.await;
		assert!(
			response.get("errors").is_some(),
			"blocked {id}: {response:#}"
		);
	}
}

/// An invitation doesn't say who sent it; one to a blocked person's own club is theirs for sure.
#[tokio::test]
async fn an_invitation_to_a_blocked_persons_club_is_not_shown() {
	let app = TestApp::new_with_default_user().await;
	let club = setup(&app).await;
	let guest = person(&app, "guest", None).await;
	book_club_invitation::Entity::insert(book_club_invitation::ActiveModel {
		id: Set("invitation".to_string()),
		role: Set(BookClubMemberRole::Member),
		user_id: Set(guest.id.clone()),
		book_club_id: Set(CLUB.to_string()),
	})
	.exec(app.conn())
	.await
	.expect("invitation insert");
	let count = async || {
		data(
			&app,
			&guest,
			"query { myBookClubInvitations { id } }",
			json!({}),
		)
		.await["myBookClubInvitations"]
			.as_array()
			.unwrap()
			.len()
	};

	assert_eq!(count().await, 1);
	block(&app, &guest, &club.troll, true).await;
	assert_eq!(count().await, 1, "the club isn't the troll's");
	block(&app, &guest, &club.creator, true).await;
	assert_eq!(count().await, 0);
}

/// What someone reported leaves their chat at once and stays away; a second report and one about
/// something already deleted are answers, not errors.
#[tokio::test]
async fn a_reported_message_leaves_the_reporters_chat_only() {
	let app = TestApp::new_with_default_user().await;
	let club = setup(&app).await;
	say(&app, "rude", Said::by(&club.troll, 20)).await;
	say(&app, "ruder", Said::by(&club.troll, 10)).await;

	assert_eq!(outcome(&app, &club.reader, "MESSAGE", "rude").await, "SENT");
	assert_eq!(ids(&chat(&app, &club.reader).await), ["ruder"]);
	assert_eq!(message_count(&app, &club.reader).await, 1);
	assert_eq!(ids(&chat(&app, &club.creator).await), ["ruder", "rude"]);
	assert_eq!(
		outcome(&app, &club.reader, "MESSAGE", "rude").await,
		"ALREADY_SENT"
	);

	data(
		&app,
		&club.troll,
		"mutation { deleteMessage(messageId: \"ruder\") { id } }",
		json!({}),
	)
	.await;
	assert_eq!(
		outcome(&app, &club.reader, "MESSAGE", "ruder").await,
		"GONE"
	);
	assert_eq!(
		outcome(&app, &club.reader, "MESSAGE", "never-was").await,
		"GONE"
	);

	let own = report(&app, &club.troll, "MESSAGE", "rude", "SPAM").await;
	assert!(own.get("errors").is_some(), "{own:#}");
	let outsider = person(&app, "outsider", None).await;
	let private = report(&app, &outsider, "MESSAGE", "rude", "SPAM").await;
	assert!(
		private.get("errors").is_some(),
		"an outsider reached into a private club: {private:#}"
	);
}

/// Several reports about one message are one item with everyone's name on it. The club's staff and
/// the server owner see it — the owner without being in the club; members and the accused don't.
#[tokio::test]
async fn reports_reach_the_clubs_staff_and_the_server_owner() {
	let app = TestApp::new_with_default_user().await;
	let club = setup(&app).await;
	say(&app, "rude", Said::by(&club.troll, 20)).await;
	say(&app, "staff-rude", Said::by(&club.moderator, 10)).await;
	report(&app, &club.reader, "MESSAGE", "rude", "ABUSE").await;
	report(&app, &club.creator, "MESSAGE", "rude", "SPAM").await;

	// edited afterwards: the moderators still read what was reported
	data(
		&app,
		&club.troll,
		"mutation { editMessage(messageId: \"rude\", input: { content: \"sorry\" }) { id } }",
		json!({}),
	)
	.await;

	let seen = open_reports(&app, &club.moderator).await;
	assert_eq!(seen.len(), 1, "{seen:#?}");
	let item = &seen[0];
	assert_eq!(item["kind"], "MESSAGE");
	assert_eq!(item["content"], "text of rude");
	assert_eq!(item["reasons"], json!(["SPAM", "ABUSE"]));
	assert_eq!(item["reportedBy"], json!(["creator", "reader"]));
	assert_eq!(item["member"]["username"], "troll");
	assert_eq!(item["discussion"]["displayName"], "The book");
	assert_eq!(
		item["canRemoveMember"], false,
		"a moderator doesn't remove people"
	);
	assert_eq!(
		open_reports(&app, &club.creator).await[0]["canRemoveMember"],
		true
	);

	let owner = app.login_as("initial-server-admin", "password").await;
	let all = reports(&app, &owner, None).await;
	assert_eq!(
		all["data"]["bookClubReports"].as_array().map(Vec::len),
		Some(1),
		"{all:#}"
	);
	assert_eq!(all["data"]["bookClubReports"][0]["bookClub"]["id"], CLUB);

	let member = reports(&app, &club.reader.token, Some(CLUB)).await;
	assert!(member.get("errors").is_some(), "{member:#}");
	let member = reports(&app, &club.reader.token, None).await;
	assert_eq!(member["data"]["bookClubReports"], json!([]), "{member:#}");

	// about the moderator: the others decide
	report(&app, &club.reader, "MESSAGE", "staff-rude", "ABUSE").await;
	assert_eq!(open_reports(&app, &club.moderator).await.len(), 1);
	let theirs = open_reports(&app, &club.creator).await;
	assert_eq!(theirs.len(), 2);
	let self_judged = decide(&app, &club.moderator.token, &theirs[0], "DISMISS").await;
	assert!(self_judged.get("errors").is_some(), "{self_judged:#}");
	let by_member = decide(&app, &club.reader.token, &theirs[1], "DISMISS").await;
	assert!(by_member.get("errors").is_some(), "{by_member:#}");
}

#[tokio::test]
async fn a_moderator_deletes_or_dismisses_and_the_report_is_closed() {
	let app = TestApp::new_with_default_user().await;
	let club = setup(&app).await;
	say(&app, "rude", Said::by(&club.troll, 20)).await;
	say(&app, "harmless", Said::by(&club.troll, 10)).await;
	suggest(&app, "troll-book", &club.troll).await;
	report(&app, &club.reader, "MESSAGE", "harmless", "OTHER").await;
	report(&app, &club.reader, "SUGGESTION", "troll-book", "SPAM").await;
	report(&app, &club.reader, "MESSAGE", "rude", "ABUSE").await;
	report(&app, &club.creator, "MESSAGE", "rude", "ABUSE").await;
	assert!(suggestions(&app, &club.reader).await.is_empty());

	let open = open_reports(&app, &club.moderator).await;
	assert_eq!(
		open.iter()
			.map(|r| r["content"].as_str().unwrap())
			.collect::<Vec<_>>(),
		[
			"text of rude",
			"Book troll-book · Somebody",
			"text of harmless"
		]
	);
	for (item, action) in open
		.iter()
		.zip(["DELETE_CONTENT", "DELETE_CONTENT", "DISMISS"])
	{
		let done = decide(&app, &club.moderator.token, item, action).await;
		assert_eq!(done["data"]["resolveBookClubReport"], true, "{done:#}");
	}

	assert!(open_reports(&app, &club.creator).await.is_empty());
	assert_eq!(ids(&chat(&app, &club.troll).await), ["harmless"]);
	assert!(suggestions(&app, &club.troll).await.is_empty());
	assert!(
		chat(&app, &club.reader).await.is_empty(),
		"a dismissed report brought the message back to the one who reported it"
	);
	assert_eq!(
		outcome(&app, &club.reader, "MESSAGE", "harmless").await,
		"ALREADY_SENT"
	);
}

/// Upstream's own delete (the message's menu) settles a report too.
#[tokio::test]
async fn a_message_deleted_from_its_menu_is_no_longer_reported() {
	let app = TestApp::new_with_default_user().await;
	let club = setup(&app).await;
	say(&app, "rude", Said::by(&club.troll, 20)).await;
	report(&app, &club.reader, "MESSAGE", "rude", "ABUSE").await;
	data(
		&app,
		&club.moderator,
		"mutation { deleteMessage(messageId: \"rude\") { id } }",
		json!({}),
	)
	.await;
	assert!(open_reports(&app, &club.moderator).await.is_empty());
}

#[tokio::test]
async fn only_admins_remove_a_person_and_never_the_creator() {
	let app = TestApp::new_with_default_user().await;
	let club = setup(&app).await;
	say(&app, "rude", Said::by(&club.troll, 20)).await;
	assert_eq!(
		outcome(&app, &club.reader, "MEMBER", &membership(&club.troll)).await,
		"SENT"
	);
	assert_eq!(
		outcome(&app, &club.reader, "MEMBER", &membership(&club.creator)).await,
		"SENT"
	);
	let owner = app.login_as("initial-server-admin", "password").await;

	let open = open_reports(&app, &club.moderator).await;
	assert_eq!(open.len(), 2, "{open:#?}");
	let about_creator = &open[0];
	let about_troll = &open[1];
	assert_eq!(about_creator["canRemoveMember"], false);
	assert!(about_troll["content"].is_null());
	for (token, item) in [
		(club.moderator.token.as_str(), about_troll),
		(owner.as_str(), about_creator),
	] {
		let refused = decide(&app, token, item, "REMOVE_MEMBER").await;
		assert!(refused.get("errors").is_some(), "{refused:#}");
	}
	let nothing = decide(&app, &club.creator.token, about_troll, "DELETE_CONTENT").await;
	assert!(nothing.get("errors").is_some(), "{nothing:#}");

	// the server owner isn't in the club and still can
	let done = decide(&app, &owner, about_troll, "REMOVE_MEMBER").await;
	assert_eq!(done["data"]["resolveBookClubReport"], true, "{done:#}");
	assert!(
		chat(&app, &club.reader).await.is_empty(),
		"what they wrote stayed"
	);
	assert_eq!(open_reports(&app, &club.moderator).await.len(), 1);
	// someone else pressed the button a moment later
	let late = decide(&app, &club.creator.token, about_troll, "DISMISS").await;
	assert_eq!(late["data"]["resolveBookClubReport"], false, "{late:#}");
}

/// Upstream cut the next page by `id > cursor` while listing by time; message ids are random, so
/// the second page repeated the first and part of the history never showed. Every message must
/// come exactly once and in order, whatever the ids, with equal times and pinned ones among them.
#[tokio::test]
async fn paging_through_a_chat_yields_every_message_once_and_in_order() {
	let app = TestApp::new_with_default_user().await;
	let club = setup(&app).await;
	let start = Utc::now() - Duration::hours(10);
	let mut expected: Vec<(bool, i64, String)> = Vec::new();
	for i in 0..23_i64 {
		// ids that don't follow the time; every third message shares its minute with the next
		let id = format!("{:02x}-message", (i * 97 + 41) % 251);
		let minute = i - i64::from(i % 3 == 1);
		let pinned = i == 4 || i == 15 || i == 16;
		let by = if i % 5 == 0 {
			&club.troll
		} else {
			&club.creator
		};
		say_at(
			&app,
			&id,
			by,
			(start + Duration::minutes(minute)).into(),
			pinned,
			None,
			None,
		)
		.await;
		if i % 5 != 0 {
			expected.push((pinned, minute, id));
		}
	}
	expected.sort();
	expected.reverse();
	let expected = expected
		.into_iter()
		.map(|(_, _, id)| id)
		.collect::<Vec<_>>();
	block(&app, &club.reader, &club.troll, true).await;

	let mut seen: Vec<String> = Vec::new();
	let mut cursor: Option<String> = None;
	for _ in 0..12 {
		let page = data(
			&app,
			&club.reader,
			r#"query Page($id: ID!, $after: String) {
                bookClubDiscussionMessages(discussionId: $id, pagination: { limit: 4, after: $after }) {
                    nodes { id }
                    cursorInfo { nextCursor }
                }
            }"#,
			json!({ "id": TALK, "after": cursor }),
		)
		.await["bookClubDiscussionMessages"]
			.clone();
		seen.extend(
			ids(page["nodes"].as_array().unwrap())
				.iter()
				.map(|s| s.to_string()),
		);
		match page["cursorInfo"]["nextCursor"].as_str() {
			Some(next) => cursor = Some(next.to_string()),
			None => break,
		}
	}
	assert_eq!(seen, expected);
}

async fn suggest(app: &TestApp, id: &str, by: &TestUser) {
	book_club_book_suggestion::Entity::insert(book_club_book_suggestion::ActiveModel {
		id: Set(id.to_string()),
		book_club_id: Set(CLUB.to_string()),
		title: Set(Some(format!("Book {id}"))),
		author: Set(Some("Somebody".to_string())),
		status: Set(BookClubSuggestionStatus::Pending),
		created_at: Set(Utc::now().into()),
		suggested_by_id: Set(membership(by)),
		..Default::default()
	})
	.exec(app.conn())
	.await
	.expect("suggestion insert");
}

async fn suggestions(app: &TestApp, who: &TestUser) -> Vec<String> {
	data(
		app,
		who,
		"query Books($id: ID!) { bookClubSuggestions(bookClubId: $id) { id } }",
		json!({ "id": CLUB }),
	)
	.await["bookClubSuggestions"]
		.as_array()
		.expect("suggestions")
		.iter()
		.map(|s| s["id"].as_str().unwrap().to_string())
		.collect()
}

const SEND: &str = "mutation($talk: ID!, $text: String!) {
	sendMessage(discussionId: $talk, input: { content: $text }) { id content }
}";
const SET_FILTER: &str =
	"mutation($on: Boolean!) { updateClubWordFilter(enabled: $on) { clubWordFilter } }";
const REFUSED: &str = "CLUB_WORDS_REFUSED";

fn code(response: &Value) -> Option<&str> {
	response["errors"][0]["extensions"]["code"].as_str()
}

#[tokio::test]
async fn the_word_filter_is_off_until_the_server_owner_turns_it_on() {
	let app = TestApp::new_with_default_user().await;
	let club = setup(&app).await;
	let rude = json!({ "talk": TALK, "text": "what the f*ck" });

	let config = app
		.execute_gql("query { serverConfig { clubWordFilter } }", None)
		.await;
	assert_eq!(config["data"]["serverConfig"]["clubWordFilter"], false);
	data(&app, &club.troll, SEND, rude.clone()).await;

	// a member doesn't decide for the server
	let refused = ask(&app, &club.creator, SET_FILTER, json!({ "on": true })).await;
	assert!(refused.get("errors").is_some(), "{refused:#}");
	data(&app, &club.troll, SEND, rude.clone()).await;

	let on = app
		.execute_gql(SET_FILTER, Some(json!({ "on": true })))
		.await;
	assert_eq!(on["data"]["updateClubWordFilter"]["clubWordFilter"], true);
	let refused = ask(&app, &club.troll, SEND, rude.clone()).await;
	assert_eq!(code(&refused), Some(REFUSED), "{refused:#}");

	app.execute_gql(SET_FILTER, Some(json!({ "on": false })))
		.await;
	data(&app, &club.troll, SEND, rude).await;
}

#[tokio::test]
async fn with_the_word_filter_on_nothing_rude_is_written_into_a_club() {
	let app = TestApp::new_with_default_user().await;
	let club = setup(&app).await;
	app.execute_gql(SET_FILTER, Some(json!({ "on": true })))
		.await;

	let sent = data(
		&app,
		&club.reader,
		SEND,
		json!({ "talk": TALK, "text": "Moby Dick страхует хлеб" }),
	)
	.await;
	let id = sent["sendMessage"]["id"].as_str().unwrap().to_string();

	let refused = ask(
		&app,
		&club.reader,
		"mutation($id: ID!, $text: String!) {
			editMessage(messageId: $id, input: { content: $text }) { id }
		}",
		json!({ "id": id, "text": "Да иди ты нахуй" }),
	)
	.await;
	assert_eq!(code(&refused), Some(REFUSED), "{refused:#}");
	let messages = chat(&app, &club.moderator).await;
	assert_eq!(messages.len(), 1);
	assert_eq!(messages[0]["content"], "Moby Dick страхует хлеб");

	for input in [
		json!({ "title": "Fuck", "author": "Someone" }),
		json!({ "title": "A book", "author": "Мудак" }),
		json!({ "title": "A book", "author": "Someone", "notes": "kill yourself" }),
	] {
		let refused = ask(
			&app,
			&club.reader,
			"mutation($club: ID!, $input: SuggestBookInput!) {
				suggestBook(bookClubId: $club, input: $input) { id }
			}",
			json!({ "club": CLUB, "input": input }),
		)
		.await;
		assert_eq!(code(&refused), Some(REFUSED), "{refused:#}");
	}
	assert!(suggestions(&app, &club.moderator).await.is_empty());
}

/// Everything else in a club that is somebody's own words, not only what is said in the chat
#[tokio::test]
async fn with_the_word_filter_on_names_and_titles_are_decent_too() {
	let app = TestApp::new_with_default_user().await;
	let club = setup(&app).await;
	app.execute_gql(SET_FILTER, Some(json!({ "on": true })))
		.await;

	let update = "mutation($club: ID!, $input: UpdateBookClubInput!) {
		updateBookClub(id: $club, input: $input) { id }
	}";
	let talk = "mutation($club: ID!, $input: BookClubDiscussionInput!) {
		createDiscussion(bookClubId: $club, input: $input) { id }
	}";
	let book = "mutation($club: ID!, $input: AddBookToClubInput!) {
		addBookToClub(bookClubId: $club, input: $input) { id }
	}";
	let suggestion = "mutation($club: ID!, $input: SuggestBookInput!) {
		suggestBook(bookClubId: $club, input: $input) { id }
	}";
	let external = |title: &str, url: &str| json!({ "book": { "external": { "title": title, "author": "Someone", "url": url } } });
	for (query, rude, fine) in [
		(
			update,
			json!({ "name": "Мудаки" }),
			json!({ "name": "Readers" }),
		),
		(
			update,
			json!({ "name": "Readers", "description": "For assholes" }),
			json!({ "name": "Readers", "description": "For everyone" }),
		),
		(
			update,
			json!({ "name": "Readers", "memberRoleSpec": { "MEMBER": "Bitches" } }),
			json!({ "name": "Readers", "memberRoleSpec": { "MEMBER": "Friends" } }),
		),
		(
			talk,
			json!({ "title": "WTF, ｆｕｃｋ", "isPinned": false }),
			json!({ "title": "Moby Dick", "isPinned": false }),
		),
		(
			book,
			external("Fuck", "https://example.com"),
			external("Emma", "https://example.com"),
		),
		(
			book,
			external("Emma", "https://example.com/fuck-you"),
			external("Emma", "https://example.com/emma"),
		),
		(
			suggestion,
			json!({ "title": "Emma", "author": "Austen", "url": "https://fuck.example" }),
			json!({ "title": "Emma", "author": "Austen", "url": "https://books.example" }),
		),
	] {
		let refused = ask(
			&app,
			&club.creator,
			query,
			json!({ "club": CLUB, "input": rude }),
		)
		.await;
		assert_eq!(code(&refused), Some(REFUSED), "{rude}: {refused:#}");
		data(
			&app,
			&club.creator,
			query,
			json!({ "club": CLUB, "input": fine }),
		)
		.await;
	}

	// the note of whoever decides on a suggestion
	let decided = ask(
		&app,
		&club.creator,
		"mutation($id: ID!) {
			updateSuggestionStatus(suggestionId: $id, status: REJECTED, notes: \"bullshit\") { id }
		}",
		json!({ "id": suggestions(&app, &club.creator).await[0] }),
	)
	.await;
	assert_eq!(code(&decided), Some(REFUSED), "{decided:#}");

	// a club that would begin with such a name
	let founder = CreateTestUser {
		username: "founder".to_string(),
		password: "password".to_string(),
		permissions: vec![
			UserPermission::AccessBookClub,
			UserPermission::CreateBookClub,
		],
		..Default::default()
	}
	.insert(&app)
	.await;
	let create =
		"mutation($input: CreateBookClubInput!) { createBookClub(input: $input) { id } }";
	for (name, goes_by, ok) in [
		("Fuck off", None, false),
		("Emma", Some("Мудак"), false),
		("Emma", Some("Anna"), true),
	] {
		let created = ask(
			&app,
			&founder,
			create,
			json!({ "input": {
				"name": name, "creatorDisplayName": goes_by, "creatorHideProgress": false
			} }),
		)
		.await;
		if ok {
			assert!(created.get("errors").is_none(), "{created:#}");
		} else {
			assert_eq!(code(&created), Some(REFUSED), "{created:#}");
		}
	}
}

/// The apps send the username for whoever chose no name, and its owner can't change it there
#[tokio::test]
async fn a_username_never_keeps_someone_out_of_a_club() {
	let app = TestApp::new_with_default_user().await;
	setup(&app).await;
	app.execute_gql(SET_FILTER, Some(json!({ "on": true })))
		.await;
	let guest = person(&app, "wanker", None).await;
	book_club_invitation::Entity::insert(book_club_invitation::ActiveModel {
		id: Set("invited".to_string()),
		role: Set(BookClubMemberRole::Member),
		user_id: Set(guest.id.clone()),
		book_club_id: Set(CLUB.to_string()),
		..Default::default()
	})
	.exec(app.conn())
	.await
	.expect("invitation insert");

	let join = "mutation($input: BookClubInvitationResponseInput!) {
		respondToBookClubInvitation(id: \"invited\", input: $input) { id }
	}";
	let as_name = |name: &str| {
		json!({ "input": {
			"accept": true, "member": { "userId": guest.id, "displayName": name }
		} })
	};
	let refused = ask(&app, &guest, join, as_name("Asshole")).await;
	assert_eq!(code(&refused), Some(REFUSED), "{refused:#}");
	data(&app, &guest, join, as_name("wanker")).await;
}
