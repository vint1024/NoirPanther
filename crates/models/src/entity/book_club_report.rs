use sea_orm::entity::prelude::*;

use crate::shared::book_club_report::BookClubReportReason;

/// NoirPanther: a reader's report about a message, a book suggestion or a member of a club, for
/// the club's moderators. Exactly one of `message_id` and `suggestion_id` is set, or neither — then
/// it is about the person. `content` is what it said when it was reported: an edit afterwards
/// doesn't hide it from the moderators
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Eq)]
#[sea_orm(table_name = "book_club_reports")]
pub struct Model {
	#[sea_orm(primary_key, auto_increment = false, column_type = "Text")]
	pub id: String,
	#[sea_orm(column_type = "Text")]
	pub book_club_id: String,
	#[sea_orm(column_type = "Text")]
	pub reporter_id: String,
	/// The member the report is about
	#[sea_orm(column_type = "Text", nullable)]
	pub member_id: Option<String>,
	#[sea_orm(column_type = "Text", nullable)]
	pub message_id: Option<String>,
	#[sea_orm(column_type = "Text", nullable)]
	pub suggestion_id: Option<String>,
	pub reason: BookClubReportReason,
	#[sea_orm(column_type = "Text", nullable)]
	pub content: Option<String>,
	pub created_at: DateTimeWithTimeZone,
	/// When a moderator decided; an open report has none
	pub closed_at: Option<DateTimeWithTimeZone>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
	#[sea_orm(
		belongs_to = "super::book_club::Entity",
		from = "Column::BookClubId",
		to = "super::book_club::Column::Id",
		on_update = "Cascade",
		on_delete = "Cascade"
	)]
	BookClub,
	#[sea_orm(
		belongs_to = "super::user::Entity",
		from = "Column::ReporterId",
		to = "super::user::Column::Id",
		on_update = "Cascade",
		on_delete = "Cascade"
	)]
	Reporter,
	#[sea_orm(
		belongs_to = "super::book_club_member::Entity",
		from = "Column::MemberId",
		to = "super::book_club_member::Column::Id",
		on_update = "Cascade",
		on_delete = "Cascade"
	)]
	Member,
	#[sea_orm(
		belongs_to = "super::book_club_discussion_message::Entity",
		from = "Column::MessageId",
		to = "super::book_club_discussion_message::Column::Id",
		on_update = "Cascade",
		on_delete = "Cascade"
	)]
	Message,
	#[sea_orm(
		belongs_to = "super::book_club_book_suggestion::Entity",
		from = "Column::SuggestionId",
		to = "super::book_club_book_suggestion::Column::Id",
		on_update = "Cascade",
		on_delete = "Cascade"
	)]
	Suggestion,
}

impl ActiveModelBehavior for ActiveModel {}
