//! NoirPanther: what a reader sees of a book club once they have blocked people or reported
//! something. One place on purpose: every list, count, quote and thread has to agree, or the
//! blocked person comes back through the one that was forgotten.

use sea_orm::{
	ColumnTrait, Condition,
	sea_query::{Expr, ExprTrait, Query, SelectStatement},
};

use crate::{
	entity::{
		book_club_book_suggestion, book_club_discussion_message,
		book_club_discussion_message_reaction, book_club_member, book_club_report,
		user_block,
	},
	shared::book_club::BookClubMemberRole,
};

/// The memberships, in any club, of the people the reader has blocked
fn blocked_members(reader_id: &str) -> SelectStatement {
	blocked_memberships(reader_id, book_club_member::Column::Id)
}

fn blocked_memberships(
	reader_id: &str,
	column: book_club_member::Column,
) -> SelectStatement {
	Query::select()
		.column((book_club_member::Entity, column))
		.from(book_club_member::Entity)
		.inner_join(
			user_block::Entity,
			Expr::col((user_block::Entity, user_block::Column::BlockedId))
				.equals((book_club_member::Entity, book_club_member::Column::UserId)),
		)
		.and_where(
			Expr::col((user_block::Entity, user_block::Column::BlockerId)).eq(reader_id),
		)
		.to_owned()
}

/// What the reader has reported stays out of their sight, whatever the moderators decide
fn reported_by(reader_id: &str, column: book_club_report::Column) -> SelectStatement {
	Query::select()
		.column(column)
		.from(book_club_report::Entity)
		.and_where(Expr::col(book_club_report::Column::ReporterId).eq(reader_id))
		.and_where(Expr::col(column).is_not_null())
		.to_owned()
}

/// Messages the reader may see
pub fn messages_for(reader_id: &str) -> Condition {
	use book_club_discussion_message::Column;

	Condition::all()
		.add(
			Condition::any()
				// a message can be without an author, and NULL is never "not in" anything
				.add(Column::MemberId.is_null())
				.add(Column::MemberId.not_in_subquery(blocked_members(reader_id))),
		)
		.add(
			Column::Id.not_in_subquery(reported_by(
				reader_id,
				book_club_report::Column::MessageId,
			)),
		)
}

/// Reactions the reader may see (they are counted, so a blocked person's would still show)
pub fn reactions_for(reader_id: &str) -> Condition {
	Condition::all().add(
		book_club_discussion_message_reaction::Column::MemberId
			.not_in_subquery(blocked_members(reader_id)),
	)
}

/// Book suggestions the reader may see
pub fn suggestions_for(reader_id: &str) -> Condition {
	use book_club_book_suggestion::Column;

	Condition::all()
		.add(Column::SuggestedById.not_in_subquery(blocked_members(reader_id)))
		.add(Column::Id.not_in_subquery(reported_by(
			reader_id,
			book_club_report::Column::SuggestionId,
		)))
}

/// The clubs created by the people the reader has blocked: their invitations are not shown. An
/// invitation doesn't record who sent it, the club's creator is the nearest thing
pub fn clubs_of_blocked_creators(reader_id: &str) -> SelectStatement {
	blocked_memberships(reader_id, book_club_member::Column::BookClubId)
		.and_where(
			Expr::col((book_club_member::Entity, book_club_member::Column::Role))
				.eq(BookClubMemberRole::Creator as i32),
		)
		.to_owned()
}
