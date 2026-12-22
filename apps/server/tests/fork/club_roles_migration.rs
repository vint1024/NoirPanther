use migrations::{Migrator, MigratorTrait};
use models::{
	entity::{book_club_invitation, book_club_member},
	shared::book_club::BookClubMemberRole,
};
use sea_orm::{ConnectionTrait, DbBackend, DbConn, EntityTrait, Statement};
use tests::fake_data;

/// The database every real server has: all migrations applied. On PostgreSQL (with
/// `TEST_DATABASE_URL`) `test_database` migrates a throwaway database; on SQLite the suite builds
/// its tables from the entities, so the migrations are run here by hand.
async fn migrated_database() -> DbConn {
	match std::env::var(tests::db::TEST_DATABASE_URL) {
		Ok(url) if url.starts_with("postgres") => tests::db::test_database().await,
		_ => {
			let db = models::db::connect_sqlite("sqlite::memory:")
				.await
				.expect("connect to SQLite");
			Migrator::up(&db, None)
				.await
				.expect("migrations failed on SQLite");
			db
		},
	}
}

/// 0.1.16 reads club roles as numbers, but every club created before it stored the role by
/// name ('CREATOR') — on PostgreSQL in the TEXT columns of the fork's
/// `m20260911_000000_pg_book_club_role_text`. `m20261221_000000_book_club_roles_to_integers`
/// must turn those into numbers, or clubs stop loading (PostgreSQL) or every creator silently
/// becomes a plain member (SQLite reads any name as 0).
#[tokio::test]
async fn club_roles_stored_by_name_become_numbers() {
	let db = migrated_database().await;
	let backend = db.get_database_backend();

	// Back to the state of a 0.1.14 server: the migration under test undone, with all after it
	let migrations = Migrator::migrations();
	let since_roles = migrations.len()
		- migrations
			.iter()
			.position(|m| m.name() == "m20261221_000000_book_club_roles_to_integers")
			.expect("the migration under test");
	Migrator::down(&db, Some(since_roles as u32))
		.await
		.expect("rolling back the fork's 0.1.16-r1 migrations");

	let owner = fake_data::User::new("club_owner").insert(&db).await;
	let guest = fake_data::User::new("club_guest").insert(&db).await;
	let club = fake_data::BookClub {
		id: Some("roles_club".to_string()),
		name: Some("Roles club".to_string()),
		..Default::default()
	}
	.insert(&db)
	.await;

	// Rows exactly as the old code wrote them: the role by name
	for (id, user_id, role) in [
		("m_owner", owner.id.as_str(), "CREATOR"),
		("m_guest", guest.id.as_str(), "MEMBER"),
	] {
		db.execute_raw(Statement::from_string(
			backend,
			format!(
				"INSERT INTO book_club_members (id, user_id, book_club_id, role, hide_progress, joined_at) \
				 VALUES ('{id}', '{user_id}', '{}', '{role}', FALSE, '2026-12-01T10:00:00+00:00')",
				club.id
			),
		))
		.await
		.expect("insert a member with a role by name");
	}
	db.execute_raw(Statement::from_string(
		backend,
		format!(
			"INSERT INTO book_club_invitations (id, user_id, book_club_id, role) \
			 VALUES ('inv_guest', '{}', '{}', 'ADMIN')",
			guest.id, club.id
		),
	))
	.await
	.expect("insert an invitation with a role by name");

	Migrator::up(&db, None)
		.await
		.expect("the fork's migrations apply on top of roles stored by name");

	// The entities decode the numbers back into the roles they were
	let members = book_club_member::Entity::find()
		.all(&db)
		.await
		.expect("club members load after the migration");
	let role_of = |id: &str| {
		members
			.iter()
			.find(|member| member.id == id)
			.map(|member| member.role)
	};
	assert_eq!(role_of("m_owner"), Some(BookClubMemberRole::Creator));
	assert_eq!(role_of("m_guest"), Some(BookClubMemberRole::Member));

	let invitation = book_club_invitation::Entity::find_by_id("inv_guest".to_string())
		.one(&db)
		.await
		.expect("invitations load after the migration")
		.expect("the invitation is still there");
	assert_eq!(invitation.role, BookClubMemberRole::Admin);

	// …and the database holds real numbers, not names that happen to decode
	let type_query = match backend {
		DbBackend::Postgres => {
			"SELECT data_type AS kind FROM information_schema.columns \
			 WHERE table_name IN ('book_club_members', 'book_club_invitations') AND column_name = 'role'"
		},
		_ => {
			"SELECT typeof(role) AS kind FROM book_club_members \
			 UNION ALL SELECT typeof(role) AS kind FROM book_club_invitations"
		},
	};
	let kinds = db
		.query_all_raw(Statement::from_string(backend, type_query))
		.await
		.expect("read the role column types")
		.into_iter()
		.map(|row| row.try_get::<String>("", "kind").expect("a type name"))
		.collect::<Vec<_>>();
	assert!(!kinds.is_empty());
	assert!(
		kinds.iter().all(|kind| kind == "integer"),
		"roles must be stored as integers: {kinds:?}"
	);
}
