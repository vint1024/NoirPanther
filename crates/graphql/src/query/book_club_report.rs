use async_graphql::{Context, ID, Object, Result};
use models::{
	entity::{
		book_club_discussion_message, book_club_member, book_club_report, user,
		user::AuthUser, user_block,
	},
	shared::{
		book_club::BookClubMemberRole, book_club_report::BookClubReportKind,
		enums::UserPermission,
	},
};
use sea_orm::{QueryOrder, QuerySelect, prelude::*};
use std::collections::HashMap;

use crate::{
	data::{AuthContext, CoreContext, ServiceContext},
	guard::PermissionGuard,
	object::{
		book_club_member::BookClubMember,
		book_club_report::{BlockedUser, BookClubReport},
	},
};

/// NoirPanther: reports in book clubs and blocked people
#[derive(Default)]
pub struct BookClubReportQuery;

#[Object]
impl BookClubReportQuery {
	/// Open reports for the caller to decide on, the latest first: of one club, or of every club
	/// they moderate (for the server owner — every club there is). A report about the caller is
	/// left to the others
	#[graphql(guard = "PermissionGuard::one(UserPermission::AccessBookClub)")]
	async fn book_club_reports(
		&self,
		ctx: &Context<'_>,
		book_club_id: Option<ID>,
	) -> Result<Vec<BookClubReport>> {
		let AuthContext { user, .. } = ctx.data::<AuthContext>()?;
		let conn = ctx.data::<CoreContext>()?.conn.as_ref();

		let roles = moderated_clubs(user, conn).await?;
		let mut query = book_club_report::Entity::find()
			.filter(book_club_report::Column::ClosedAt.is_null())
			.order_by_desc(book_club_report::Column::CreatedAt)
			.order_by_desc(book_club_report::Column::Id);
		if let Some(club_id) = &book_club_id {
			if !user.is_server_owner && !roles.contains_key(club_id.as_ref()) {
				return Err("Only the club's moderators see its reports".into());
			}
			query =
				query.filter(book_club_report::Column::BookClubId.eq(club_id.as_ref()));
		} else if !user.is_server_owner {
			query = query.filter(
				book_club_report::Column::BookClubId
					.is_in(roles.keys().cloned().collect::<Vec<_>>()),
			);
		}
		let reports = query.all(conn).await?;
		if reports.is_empty() {
			return Ok(vec![]);
		}

		let accused = book_club_member::Entity::find()
			.filter(
				book_club_member::Column::Id
					.is_in(reports.iter().filter_map(|r| r.member_id.clone())),
			)
			.all(conn)
			.await?
			.into_iter()
			.map(|m| (m.id.clone(), m))
			.collect::<HashMap<_, _>>();
		// upstream's own delete leaves the row: such a report has been dealt with
		let gone = book_club_discussion_message::Entity::find()
			.select_only()
			.column(book_club_discussion_message::Column::Id)
			.filter(
				book_club_discussion_message::Column::Id
					.is_in(reports.iter().filter_map(|r| r.message_id.clone())),
			)
			.filter(book_club_discussion_message::Column::DeletedAt.is_not_null())
			.into_tuple::<String>()
			.all(conn)
			.await?;
		let reporters = reporter_names(&reports, conn).await?;

		let mut items: Vec<BookClubReport> = Vec::new();
		for report in reports {
			let about = report.member_id.as_ref().and_then(|id| accused.get(id));
			if about.is_some_and(|m| m.user_id == user.id)
				|| report
					.message_id
					.as_ref()
					.is_some_and(|id| gone.contains(id))
			{
				continue;
			}
			let reporter = reporters
				.get(&(report.book_club_id.clone(), report.reporter_id.clone()))
				.cloned()
				.unwrap_or_default();
			let kind = kind_of(&report);
			let same = items.iter_mut().find(|item| {
				item.kind == kind
					&& item.message_id == report.message_id
					&& item.suggestion_id == report.suggestion_id
					&& (kind != BookClubReportKind::Member
						|| item.member.as_ref().map(BookClubMember::id)
							== report.member_id.as_deref())
			});
			if let Some(item) = same {
				if !item.reasons.contains(&report.reason) {
					item.reasons.push(report.reason);
				}
				item.reported_by.push(reporter);
				continue;
			}
			let can_remove_member = about.is_some_and(|m| {
				m.role != BookClubMemberRole::Creator
					&& (user.is_server_owner
						|| roles
							.get(&report.book_club_id)
							.is_some_and(|role| *role >= BookClubMemberRole::Admin))
			});
			items.push(BookClubReport {
				id: report.id.into(),
				kind,
				reasons: vec![report.reason],
				reported_by: vec![reporter],
				content: report.content,
				created_at: report.created_at,
				member: about.cloned().map(BookClubMember::from),
				can_remove_member,
				message_id: report.message_id,
				suggestion_id: report.suggestion_id,
				book_club_id: report.book_club_id,
			});
		}

		Ok(items)
	}

	/// The people the caller has blocked, the latest first
	#[graphql(guard = "PermissionGuard::one(UserPermission::AccessBookClub)")]
	async fn blocked_users(&self, ctx: &Context<'_>) -> Result<Vec<BlockedUser>> {
		let AuthContext { user, .. } = ctx.data::<AuthContext>()?;
		let conn = ctx.data::<CoreContext>()?.conn.as_ref();
		let service = ctx.data::<ServiceContext>()?;

		let blocks = user_block::Entity::find()
			.filter(user_block::Column::BlockerId.eq(&user.id))
			.order_by_desc(user_block::Column::CreatedAt)
			.all(conn)
			.await?;
		let people = user::Entity::find()
			.select_only()
			.columns([
				user::Column::Id,
				user::Column::Username,
				user::Column::AvatarPath,
			])
			.filter(user::Column::Id.is_in(blocks.iter().map(|b| b.blocked_id.clone())))
			.into_tuple::<(String, String, Option<String>)>()
			.all(conn)
			.await?
			.into_iter()
			.map(|(id, name, avatar)| (id, (name, avatar)))
			.collect::<HashMap<_, _>>();
		let my_clubs = book_club_member::Entity::find()
			.select_only()
			.column(book_club_member::Column::BookClubId)
			.filter(book_club_member::Column::UserId.eq(&user.id))
			.into_tuple::<String>()
			.all(conn)
			.await?;
		let club_names = book_club_member::Entity::find()
			.filter(
				book_club_member::Column::UserId
					.is_in(blocks.iter().map(|b| b.blocked_id.clone())),
			)
			.filter(book_club_member::Column::BookClubId.is_in(my_clubs))
			.order_by_asc(book_club_member::Column::JoinedAt)
			.all(conn)
			.await?
			.into_iter()
			.filter_map(|m| Some((m.user_id, m.display_name.filter(|n| !n.is_empty())?)))
			.collect::<HashMap<_, _>>();

		Ok(blocks
			.into_iter()
			.filter_map(|block| {
				let (username, avatar) = people.get(&block.blocked_id)?.clone();
				let avatar_url = avatar.map(|_| {
					service
						.format_url(format!("/api/v2/users/{}/avatar", block.blocked_id))
				});
				Some(BlockedUser {
					display_name: club_names.get(&block.blocked_id).cloned(),
					id: block.blocked_id.into(),
					username,
					avatar_url,
					blocked_at: block.created_at,
				})
			})
			.collect())
	}
}

/// The clubs where the user is a moderator, an admin or the creator, with that role
pub(crate) async fn moderated_clubs(
	user: &AuthUser,
	conn: &DatabaseConnection,
) -> Result<HashMap<String, BookClubMemberRole>> {
	Ok(book_club_member::Entity::find()
		.filter(book_club_member::Column::UserId.eq(&user.id))
		.filter(book_club_member::Column::Role.gte(BookClubMemberRole::Moderator))
		.all(conn)
		.await?
		.into_iter()
		.map(|m| (m.book_club_id, m.role))
		.collect())
}

pub(crate) fn kind_of(report: &book_club_report::Model) -> BookClubReportKind {
	if report.message_id.is_some() {
		BookClubReportKind::Message
	} else if report.suggestion_id.is_some() {
		BookClubReportKind::Suggestion
	} else {
		BookClubReportKind::Member
	}
}

/// (club, user) → the name to show the moderators: the one they go by in the club, else on the
/// server (they may have left the club since)
async fn reporter_names(
	reports: &[book_club_report::Model],
	conn: &DatabaseConnection,
) -> Result<HashMap<(String, String), String>> {
	let ids = reports
		.iter()
		.map(|r| r.reporter_id.clone())
		.collect::<Vec<_>>();
	let usernames = user::Entity::find()
		.select_only()
		.columns([user::Column::Id, user::Column::Username])
		.filter(user::Column::Id.is_in(ids.clone()))
		.into_tuple::<(String, String)>()
		.all(conn)
		.await?
		.into_iter()
		.collect::<HashMap<_, _>>();
	let in_club = book_club_member::Entity::find()
		.filter(book_club_member::Column::UserId.is_in(ids))
		.all(conn)
		.await?
		.into_iter()
		.filter_map(|m| Some(((m.book_club_id, m.user_id), m.display_name?)))
		.collect::<HashMap<_, _>>();

	Ok(reports
		.iter()
		.map(|r| {
			let key = (r.book_club_id.clone(), r.reporter_id.clone());
			let name = in_club
				.get(&key)
				.or_else(|| usernames.get(&r.reporter_id))
				.cloned()
				.unwrap_or_default();
			(key, name)
		})
		.collect())
}
