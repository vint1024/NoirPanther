use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

/// NoirPanther: people in book clubs can report what someone wrote and block that person — the
/// app stores require both of an app where people read each other (Apple 1.2, Google Play "User
/// Generated Content").
///
/// `user_blocks`: whom a user doesn't want to read, on every device of theirs.
/// `book_club_reports`: what was reported and why, for the club's moderators; `closed_at` once one
/// of them has decided. What is reported goes with its row: a removed member, message or
/// suggestion takes its reports along.
#[async_trait::async_trait]
impl MigrationTrait for Migration {
	async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
		manager
			.create_table(
				Table::create()
					.table(UserBlocks::Table)
					.if_not_exists()
					.col(ColumnDef::new(UserBlocks::BlockerId).text().not_null())
					.col(ColumnDef::new(UserBlocks::BlockedId).text().not_null())
					.col(
						ColumnDef::new(UserBlocks::CreatedAt)
							.timestamp_with_time_zone()
							.not_null(),
					)
					.primary_key(
						Index::create()
							.col(UserBlocks::BlockerId)
							.col(UserBlocks::BlockedId),
					)
					.foreign_key(
						ForeignKey::create()
							.name("fk-user_blocks-blocker")
							.from(UserBlocks::Table, UserBlocks::BlockerId)
							.to(Users::Table, Users::Id)
							.on_delete(ForeignKeyAction::Cascade)
							.on_update(ForeignKeyAction::Cascade),
					)
					.foreign_key(
						ForeignKey::create()
							.name("fk-user_blocks-blocked")
							.from(UserBlocks::Table, UserBlocks::BlockedId)
							.to(Users::Table, Users::Id)
							.on_delete(ForeignKeyAction::Cascade)
							.on_update(ForeignKeyAction::Cascade),
					)
					.to_owned(),
			)
			.await?;

		manager
			.create_table(
				Table::create()
					.table(BookClubReports::Table)
					.if_not_exists()
					.col(
						ColumnDef::new(BookClubReports::Id)
							.text()
							.not_null()
							.primary_key(),
					)
					.col(
						ColumnDef::new(BookClubReports::BookClubId)
							.text()
							.not_null(),
					)
					.col(
						ColumnDef::new(BookClubReports::ReporterId)
							.text()
							.not_null(),
					)
					.col(ColumnDef::new(BookClubReports::MemberId).text())
					.col(ColumnDef::new(BookClubReports::MessageId).text())
					.col(ColumnDef::new(BookClubReports::SuggestionId).text())
					.col(ColumnDef::new(BookClubReports::Reason).text().not_null())
					.col(ColumnDef::new(BookClubReports::Content).text())
					.col(
						ColumnDef::new(BookClubReports::CreatedAt)
							.timestamp_with_time_zone()
							.not_null(),
					)
					.col(
						ColumnDef::new(BookClubReports::ClosedAt)
							.timestamp_with_time_zone(),
					)
					.foreign_key(
						ForeignKey::create()
							.name("fk-book_club_reports-club")
							.from(BookClubReports::Table, BookClubReports::BookClubId)
							.to(BookClubs::Table, BookClubs::Id)
							.on_delete(ForeignKeyAction::Cascade)
							.on_update(ForeignKeyAction::Cascade),
					)
					.foreign_key(
						ForeignKey::create()
							.name("fk-book_club_reports-reporter")
							.from(BookClubReports::Table, BookClubReports::ReporterId)
							.to(Users::Table, Users::Id)
							.on_delete(ForeignKeyAction::Cascade)
							.on_update(ForeignKeyAction::Cascade),
					)
					.foreign_key(
						ForeignKey::create()
							.name("fk-book_club_reports-member")
							.from(BookClubReports::Table, BookClubReports::MemberId)
							.to(BookClubMembers::Table, BookClubMembers::Id)
							.on_delete(ForeignKeyAction::Cascade)
							.on_update(ForeignKeyAction::Cascade),
					)
					.foreign_key(
						ForeignKey::create()
							.name("fk-book_club_reports-message")
							.from(BookClubReports::Table, BookClubReports::MessageId)
							.to(
								BookClubDiscussionMessage::Table,
								BookClubDiscussionMessage::Id,
							)
							.on_delete(ForeignKeyAction::Cascade)
							.on_update(ForeignKeyAction::Cascade),
					)
					.foreign_key(
						ForeignKey::create()
							.name("fk-book_club_reports-suggestion")
							.from(BookClubReports::Table, BookClubReports::SuggestionId)
							.to(
								BookClubBookSuggestions::Table,
								BookClubBookSuggestions::Id,
							)
							.on_delete(ForeignKeyAction::Cascade)
							.on_update(ForeignKeyAction::Cascade),
					)
					.to_owned(),
			)
			.await?;

		manager
			.create_index(
				Index::create()
					.if_not_exists()
					.name("idx-book_club_reports-club")
					.table(BookClubReports::Table)
					.col(BookClubReports::BookClubId)
					.to_owned(),
			)
			.await?;

		// every read of a chat asks what this reader has reported
		manager
			.create_index(
				Index::create()
					.if_not_exists()
					.name("idx-book_club_reports-reporter")
					.table(BookClubReports::Table)
					.col(BookClubReports::ReporterId)
					.to_owned(),
			)
			.await?;

		Ok(())
	}

	async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
		manager
			.drop_table(Table::drop().table(BookClubReports::Table).to_owned())
			.await?;
		manager
			.drop_table(Table::drop().table(UserBlocks::Table).to_owned())
			.await?;

		Ok(())
	}
}

#[derive(DeriveIden)]
enum UserBlocks {
	Table,
	BlockerId,
	BlockedId,
	CreatedAt,
}

#[derive(DeriveIden)]
enum BookClubReports {
	Table,
	Id,
	BookClubId,
	ReporterId,
	MemberId,
	MessageId,
	SuggestionId,
	Reason,
	Content,
	CreatedAt,
	ClosedAt,
}

#[derive(DeriveIden)]
enum Users {
	Table,
	Id,
}

#[derive(DeriveIden)]
enum BookClubs {
	Table,
	Id,
}

#[derive(DeriveIden)]
enum BookClubMembers {
	Table,
	Id,
}

#[derive(DeriveIden)]
enum BookClubDiscussionMessage {
	Table,
	Id,
}

#[derive(DeriveIden)]
enum BookClubBookSuggestions {
	Table,
	Id,
}
