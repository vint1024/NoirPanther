use async_graphql::{ComplexObject, Context, ID, Result, SimpleObject};
use models::{
	entity::{book_club, book_club_discussion, book_club_discussion_message},
	shared::book_club_report::{BookClubReportKind, BookClubReportReason},
};
use sea_orm::prelude::*;

use crate::{
	data::CoreContext,
	object::{
		book_club::BookClub, book_club_discussion::BookClubDiscussion,
		book_club_member::BookClubMember,
	},
};

/// NoirPanther: what several people may have reported, as one item for the club's moderators
#[derive(Debug, SimpleObject)]
#[graphql(complex)]
pub struct BookClubReport {
	/// The latest report about it — `resolveBookClubReport` takes this and closes them all
	pub id: ID,
	pub kind: BookClubReportKind,
	/// Why, without repeats
	pub reasons: Vec<BookClubReportReason>,
	/// Who reported it: their names in the club, or on the server
	pub reported_by: Vec<String>,
	/// What it said when it was reported; nothing for a report about a person
	pub content: Option<String>,
	/// When it was reported last
	pub created_at: DateTimeWithTimeZone,
	/// The person it is about
	pub member: Option<BookClubMember>,
	/// May the caller remove that person from the club? (its admins and the server owner, and
	/// never the club's creator)
	pub can_remove_member: bool,
	pub message_id: Option<String>,
	pub suggestion_id: Option<String>,
	#[graphql(skip)]
	pub(crate) book_club_id: String,
}

#[ComplexObject]
impl BookClubReport {
	async fn book_club(&self, ctx: &Context<'_>) -> Result<BookClub> {
		let conn = ctx.data::<CoreContext>()?.conn.as_ref();
		let club = book_club::Entity::find_by_id(&self.book_club_id)
			.one(conn)
			.await?
			.ok_or("Book club not found")?;
		Ok(club.into())
	}

	/// The discussion a reported message is in
	async fn discussion(&self, ctx: &Context<'_>) -> Result<Option<BookClubDiscussion>> {
		let Some(message_id) = &self.message_id else {
			return Ok(None);
		};
		let conn = ctx.data::<CoreContext>()?.conn.as_ref();
		let Some(message) = book_club_discussion_message::Entity::find_by_id(message_id)
			.one(conn)
			.await?
		else {
			return Ok(None);
		};
		let discussion = book_club_discussion::Entity::find_by_id(message.discussion_id)
			.one(conn)
			.await?;
		Ok(discussion.map(BookClubDiscussion::from))
	}
}

/// NoirPanther: a person the caller has blocked
#[derive(Debug, SimpleObject)]
pub struct BlockedUser {
	pub id: ID,
	pub username: String,
	/// What they go by in a club the caller is in too — the name the caller blocked them under
	pub display_name: Option<String>,
	pub avatar_url: Option<String>,
	pub blocked_at: DateTimeWithTimeZone,
}
