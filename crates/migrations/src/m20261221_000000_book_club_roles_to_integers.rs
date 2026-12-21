use sea_orm::{DbBackend, Statement};
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

/// NoirPanther: Stump 0.1.16 stores `BookClubMemberRole` as a number (`Member` = 0 …
/// `Creator` = 3) instead of its name, but leaves the roles already in the database as they
/// were — names. Its own migration (`m20261208_192120_roles_to_integers`) converts only the
/// smart-list roles, and only on SQLite. Without this one:
///
/// - PostgreSQL: the fork's `m20260911_000000_pg_book_club_role_text` made the club role
///   columns TEXT (the names did not fit the INTEGER columns), so every club query would fail
///   to decode the role as a number;
/// - SQLite: the names sit in INTEGER-affinity columns and SQLite reads any of them as 0, so
///   every club's creator and admins would silently become plain members.
///
/// Both backends end with INTEGER columns holding the numbers upstream's enum expects.
const TABLES: [&str; 2] = ["book_club_members", "book_club_invitations"];

const NAME_TO_NUMBER: &str = "CASE role
	WHEN 'MEMBER' THEN 0
	WHEN 'MODERATOR' THEN 1
	WHEN 'ADMIN' THEN 2
	WHEN 'CREATOR' THEN 3
	ELSE CAST(role AS INTEGER)
END";

#[async_trait::async_trait]
impl MigrationTrait for Migration {
	async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
		let conn = manager.get_connection();
		match conn.get_database_backend() {
			DbBackend::Postgres => {
				for table in TABLES {
					// Only a TEXT column needs it (every database that ran the fork's TEXT
					// migration); a column that is already INTEGER is left alone
					let is_text = conn
						.query_one_raw(Statement::from_sql_and_values(
							DbBackend::Postgres,
							"SELECT 1 FROM information_schema.columns
							 WHERE table_name = $1 AND column_name = 'role' AND data_type = 'text'",
							[table.into()],
						))
						.await?
						.is_some();
					if !is_text {
						continue;
					}
					conn.execute_raw(Statement::from_string(
						DbBackend::Postgres,
						format!(
							"ALTER TABLE {table} ALTER COLUMN role TYPE INTEGER USING ({NAME_TO_NUMBER})"
						),
					))
					.await?;
				}
			},
			DbBackend::Sqlite => {
				for table in TABLES {
					conn.execute_raw(Statement::from_string(
						DbBackend::Sqlite,
						format!(
							"UPDATE {table} SET role = {NAME_TO_NUMBER} WHERE typeof(role) = 'text'"
						),
					))
					.await?;
				}
			},
			_ => {},
		}
		Ok(())
	}

	async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
		// Back to the names the fork stored before 0.1.16-r1
		let number_to_name = "CASE role
			WHEN 0 THEN 'MEMBER'
			WHEN 1 THEN 'MODERATOR'
			WHEN 2 THEN 'ADMIN'
			WHEN 3 THEN 'CREATOR'
			ELSE CAST(role AS TEXT)
		END";
		let conn = manager.get_connection();
		match conn.get_database_backend() {
			DbBackend::Postgres => {
				for table in TABLES {
					conn.execute_raw(Statement::from_string(
						DbBackend::Postgres,
						format!(
							"ALTER TABLE {table} ALTER COLUMN role TYPE TEXT USING ({number_to_name})"
						),
					))
					.await?;
				}
			},
			DbBackend::Sqlite => {
				for table in TABLES {
					conn.execute_raw(Statement::from_string(
						DbBackend::Sqlite,
						format!(
							"UPDATE {table} SET role = {number_to_name} WHERE typeof(role) = 'integer'"
						),
					))
					.await?;
				}
			},
			_ => {},
		}
		Ok(())
	}
}
