use async_graphql::{Context, Enum, ID, InputObject, Object, Result};
use chrono::Utc;
use models::{
	entity::{
		book_club_book_suggestion, book_club_discussion_message, book_club_member,
		book_club_report, user, user::AuthUser, user_block,
	},
	shared::{
		book_club::BookClubMemberRole,
		book_club_report::{BookClubReportKind, BookClubReportReason},
		enums::UserPermission,
	},
};
use sea_orm::{
	ActiveValue::Set, IntoActiveModel, TransactionTrait, prelude::*,
	sea_query::OnConflict,
};

use crate::{
	data::{AuthContext, CoreContext},
	guard::PermissionGuard,
	object::book_club::verify_read_access,
	query::book_club_report::{kind_of, moderated_clubs},
};

#[derive(Debug, InputObject)]
pub struct BookClubReportInput {
	pub kind: BookClubReportKind,
	/// The id of the message, the suggestion or the member
	pub target_id: ID,
	pub reason: BookClubReportReason,
}

/// What became of a report — a second one, or one about something already gone, is no error
#[derive(Debug, Copy, Clone, PartialEq, Eq, Enum)]
pub enum BookClubReportOutcome {
	Sent,
	AlreadySent,
	/// Deleted by its author or a moderator in the meantime
	Gone,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Enum)]
pub enum BookClubReportAction {
	/// Nothing wrong with it
	Dismiss,
	/// Delete the message or the suggestion
	DeleteContent,
	/// Remove the person from the club, with everything they wrote there
	RemoveMember,
}

/// NoirPanther: reporting and blocking in book clubs
#[derive(Default)]
pub struct BookClubReportMutation;

#[Object]
impl BookClubReportMutation {
	/// Report a message, a suggestion or a member to the club's moderators and the server owner.
	/// What the caller reports is no longer shown to them
	#[graphql(guard = "PermissionGuard::one(UserPermission::AccessBookClub)")]
	async fn report_book_club_content(
		&self,
		ctx: &Context<'_>,
		input: BookClubReportInput,
	) -> Result<BookClubReportOutcome> {
		let AuthContext { user, .. } = ctx.data::<AuthContext>()?;
		let conn = ctx.data::<CoreContext>()?.conn.as_ref();

		let Some(target) =
			find_target(input.kind, input.target_id.as_ref(), conn).await?
		else {
			return Ok(BookClubReportOutcome::Gone);
		};
		verify_read_access(&target.book_club_id, user, conn).await?;

		if let Some(member_id) = &target.member_id {
			let member = book_club_member::Entity::find_by_id(member_id)
				.one(conn)
				.await?;
			if member.is_some_and(|m| m.user_id == user.id) {
				return Err("You can't report yourself".into());
			}
		}

		let mut earlier = book_club_report::Entity::find()
			.filter(book_club_report::Column::ReporterId.eq(&user.id))
			.filter(same_target(input.kind, &target));
		// a person can earn a second report after the first was decided; a message says what it said
		if input.kind == BookClubReportKind::Member {
			earlier = earlier.filter(book_club_report::Column::ClosedAt.is_null());
		}
		if earlier.one(conn).await?.is_some() {
			return Ok(BookClubReportOutcome::AlreadySent);
		}

		book_club_report::ActiveModel {
			id: Set(Uuid::new_v4().to_string()),
			book_club_id: Set(target.book_club_id),
			reporter_id: Set(user.id.clone()),
			member_id: Set(target.member_id),
			message_id: Set(target.message_id),
			suggestion_id: Set(target.suggestion_id),
			reason: Set(input.reason),
			content: Set(target.content),
			created_at: Set(Utc::now().into()),
			closed_at: Set(None),
		}
		.insert(conn)
		.await?;

		Ok(BookClubReportOutcome::Sent)
	}

	/// Decide on a report (the club's moderators and the server owner). Closes every open report
	/// about the same thing
	#[graphql(guard = "PermissionGuard::one(UserPermission::AccessBookClub)")]
	async fn resolve_book_club_report(
		&self,
		ctx: &Context<'_>,
		report_id: ID,
		action: BookClubReportAction,
	) -> Result<bool> {
		let AuthContext { user, .. } = ctx.data::<AuthContext>()?;
		let conn = ctx.data::<CoreContext>()?.conn.as_ref();

		// gone with what it was about: another moderator was quicker
		let Some(report) = book_club_report::Entity::find_by_id(report_id.as_ref())
			.one(conn)
			.await?
		else {
			return Ok(false);
		};
		let role = role_in(&report.book_club_id, user, conn).await?;
		if !user.is_server_owner && role.is_none() {
			return Err("Only the club's moderators decide on its reports".into());
		}
		let accused = match &report.member_id {
			Some(id) => book_club_member::Entity::find_by_id(id).one(conn).await?,
			None => None,
		};
		if accused.as_ref().is_some_and(|m| m.user_id == user.id) {
			return Err("Someone else decides on a report about you".into());
		}

		let kind = kind_of(&report);
		let txn = conn.begin().await?;
		match action {
			BookClubReportAction::Dismiss => {},
			BookClubReportAction::DeleteContent => {
				match (&report.message_id, &report.suggestion_id) {
					(Some(id), _) => {
						let message =
							book_club_discussion_message::Entity::find_by_id(id)
								.one(&txn)
								.await?;
						if let Some(message) = message.filter(|m| m.deleted_at.is_none())
						{
							let mut message = message.into_active_model();
							message.deleted_at = Set(Some(Utc::now().to_rfc3339()));
							message.update(&txn).await?;
						}
					},
					(None, Some(id)) => {
						book_club_book_suggestion::Entity::delete_by_id(id)
							.exec(&txn)
							.await?;
					},
					(None, None) => {
						return Err(
							"There is nothing to delete in a report about a person"
								.into(),
						);
					},
				}
			},
			BookClubReportAction::RemoveMember => {
				let may = user.is_server_owner
					|| role.is_some_and(|role| role >= BookClubMemberRole::Admin);
				if !may {
					return Err("Only the club's admins remove people from it".into());
				}
				let Some(accused) = accused else {
					return Err("They are no longer in the club".into());
				};
				if accused.role == BookClubMemberRole::Creator {
					return Err("Cannot remove the creator of the book club".into());
				}
				accused.delete(&txn).await?;
			},
		}
		let target = Target {
			book_club_id: report.book_club_id,
			member_id: report.member_id,
			message_id: report.message_id,
			suggestion_id: report.suggestion_id,
			content: None,
		};
		book_club_report::Entity::update_many()
			.col_expr(
				book_club_report::Column::ClosedAt,
				Expr::value(DateTimeWithTimeZone::from(Utc::now())),
			)
			.filter(book_club_report::Column::ClosedAt.is_null())
			.filter(same_target(kind, &target))
			.exec(&txn)
			.await?;
		txn.commit().await?;

		Ok(true)
	}

	/// Stop seeing a person's messages, reactions, book suggestions and invitations, on every
	/// device. They aren't told
	#[graphql(guard = "PermissionGuard::one(UserPermission::AccessBookClub)")]
	async fn block_user(&self, ctx: &Context<'_>, user_id: ID) -> Result<bool> {
		let AuthContext { user, .. } = ctx.data::<AuthContext>()?;
		let conn = ctx.data::<CoreContext>()?.conn.as_ref();

		if user_id.as_ref() == user.id {
			return Err("You can't block yourself".into());
		}
		user::Entity::find_by_id(user_id.as_ref())
			.one(conn)
			.await?
			.ok_or("User not found")?;

		user_block::Entity::insert(user_block::ActiveModel {
			blocker_id: Set(user.id.clone()),
			blocked_id: Set(user_id.to_string()),
			created_at: Set(Utc::now().into()),
		})
		.on_conflict(
			OnConflict::columns([
				user_block::Column::BlockerId,
				user_block::Column::BlockedId,
			])
			.do_nothing()
			.to_owned(),
		)
		.exec_without_returning(conn)
		.await?;

		Ok(true)
	}

	/// See a blocked person again
	#[graphql(guard = "PermissionGuard::one(UserPermission::AccessBookClub)")]
	async fn unblock_user(&self, ctx: &Context<'_>, user_id: ID) -> Result<bool> {
		let AuthContext { user, .. } = ctx.data::<AuthContext>()?;
		let conn = ctx.data::<CoreContext>()?.conn.as_ref();

		user_block::Entity::delete_many()
			.filter(user_block::Column::BlockerId.eq(&user.id))
			.filter(user_block::Column::BlockedId.eq(user_id.as_ref()))
			.exec(conn)
			.await?;

		Ok(true)
	}
}

/// What a report points at
struct Target {
	book_club_id: String,
	member_id: Option<String>,
	message_id: Option<String>,
	suggestion_id: Option<String>,
	content: Option<String>,
}

async fn find_target(
	kind: BookClubReportKind,
	id: &str,
	conn: &DatabaseConnection,
) -> Result<Option<Target>> {
	Ok(match kind {
		BookClubReportKind::Message => {
			book_club_discussion_message::Entity::find_by_id(id)
				.one(conn)
				.await?
				.filter(|message| message.deleted_at.is_none())
				.map(|message| Target {
					book_club_id: message.book_club_id,
					member_id: message.member_id,
					message_id: Some(message.id),
					suggestion_id: None,
					content: Some(message.content),
				})
		},
		BookClubReportKind::Suggestion => {
			book_club_book_suggestion::Entity::find_by_id(id)
				.one(conn)
				.await?
				.map(|suggestion| Target {
					book_club_id: suggestion.book_club_id,
					member_id: Some(suggestion.suggested_by_id),
					message_id: None,
					suggestion_id: Some(suggestion.id),
					content: Some(
						[suggestion.title, suggestion.author, suggestion.notes]
							.into_iter()
							.flatten()
							.filter(|part| !part.trim().is_empty())
							.collect::<Vec<_>>()
							.join(" · "),
					),
				})
		},
		BookClubReportKind::Member => book_club_member::Entity::find_by_id(id)
			.one(conn)
			.await?
			.map(|member| Target {
				book_club_id: member.book_club_id,
				member_id: Some(member.id),
				message_id: None,
				suggestion_id: None,
				content: None,
			}),
	})
}

/// Reports about the same message, suggestion or person
fn same_target(kind: BookClubReportKind, target: &Target) -> sea_orm::Condition {
	use book_club_report::Column;

	let condition = sea_orm::Condition::all();
	match kind {
		BookClubReportKind::Message => {
			condition.add(Column::MessageId.eq(target.message_id.clone()))
		},
		BookClubReportKind::Suggestion => {
			condition.add(Column::SuggestionId.eq(target.suggestion_id.clone()))
		},
		BookClubReportKind::Member => condition
			.add(Column::MemberId.eq(target.member_id.clone()))
			.add(Column::MessageId.is_null())
			.add(Column::SuggestionId.is_null()),
	}
}

/// The caller's role in the club if it is a moderator's or higher
async fn role_in(
	book_club_id: &str,
	user: &AuthUser,
	conn: &DatabaseConnection,
) -> Result<Option<BookClubMemberRole>> {
	Ok(moderated_clubs(user, conn).await?.remove(book_club_id))
}
