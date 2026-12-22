use async_graphql::{Context, ID, Object, Result};
use models::entity::{
	book_club_book, book_club_discussion, book_club_discussion_message,
};
use models::shared::{club_visibility, enums::UserPermission};
use sea_orm::{
	ColumnTrait, Condition, ExprTrait, QueryFilter, QueryOrder, QuerySelect,
	prelude::*,
	sea_query::{Expr, Query},
};

use crate::{
	data::{AuthContext, CoreContext},
	guard::PermissionGuard,
	object::{
		book_club::verify_read_access, book_club_discussion::BookClubDiscussion,
		book_club_discussion_message::BookClubDiscussionMessage,
	},
	pagination::{CursorPaginatedResponse, CursorPagination, CursorPaginationInfo},
};

#[derive(Default)]
pub struct BookClubDiscussionQuery;

#[Object]
impl BookClubDiscussionQuery {
	/// Get a discussion by ID
	#[graphql(guard = "PermissionGuard::one(UserPermission::AccessBookClub)")]
	async fn book_club_discussion(
		&self,
		ctx: &Context<'_>,
		id: ID,
	) -> Result<BookClubDiscussion> {
		let AuthContext { user, .. } = ctx.data::<AuthContext>()?;
		let conn = ctx.data::<CoreContext>()?.conn.as_ref();

		let discussion = book_club_discussion::Entity::find_by_id(id.as_ref())
			.one(conn)
			.await?
			.ok_or("Discussion not found")?;

		verify_read_access(&discussion.book_club_id, user, conn).await?;

		Ok(discussion.into())
	}

	/// Get the discussions by the book they're associated with
	#[graphql(guard = "PermissionGuard::one(UserPermission::AccessBookClub)")]
	async fn book_club_discussion_by_book(
		&self,
		ctx: &Context<'_>,
		book_club_book_id: ID,
	) -> Result<Vec<BookClubDiscussion>> {
		let AuthContext { user, .. } = ctx.data::<AuthContext>()?;
		let conn = ctx.data::<CoreContext>()?.conn.as_ref();

		let book = book_club_book::Entity::find_by_id(book_club_book_id.as_ref())
			.one(conn)
			.await?
			.ok_or("Book not found")?;

		verify_read_access(&book.book_club_id, user, conn).await?;

		let discussion = book_club_discussion::Entity::find()
			.filter(
				book_club_discussion::Column::BookClubBookId
					.eq(book_club_book_id.as_ref()),
			)
			.all(conn)
			.await?;

		Ok(discussion
			.into_iter()
			.map(BookClubDiscussion::from)
			.collect())
	}

	/// Get all discussions for a book club, ordered by pinned first, then by date created
	#[graphql(guard = "PermissionGuard::one(UserPermission::AccessBookClub)")]
	async fn book_club_discussions(
		&self,
		ctx: &Context<'_>,
		book_club_id: ID,
	) -> Result<Vec<BookClubDiscussion>> {
		let AuthContext { user, .. } = ctx.data::<AuthContext>()?;
		let conn = ctx.data::<CoreContext>()?.conn.as_ref();

		verify_read_access(book_club_id.as_ref(), user, conn).await?;

		let discussions = book_club_discussion::Entity::find()
			.filter(book_club_discussion::Column::BookClubId.eq(book_club_id.as_ref()))
			.order_by_desc(book_club_discussion::Column::IsPinned)
			.order_by_asc(book_club_discussion::Column::CreatedAt)
			.all(conn)
			.await?;

		Ok(discussions
			.into_iter()
			.map(BookClubDiscussion::from)
			.collect())
	}

	/// Discussions for a club, cursor-paginated (by id) — for clubs with many
	/// discussions. Ordered by id ascending; the `isPinned` flag is on each node.
	#[graphql(guard = "PermissionGuard::one(UserPermission::AccessBookClub)")]
	async fn book_club_discussions_paginated(
		&self,
		ctx: &Context<'_>,
		book_club_id: ID,
		#[graphql(default)] pagination: CursorPagination,
	) -> Result<CursorPaginatedResponse<BookClubDiscussion>> {
		let AuthContext { user, .. } = ctx.data::<AuthContext>()?;
		let conn = ctx.data::<CoreContext>()?.conn.as_ref();

		verify_read_access(book_club_id.as_ref(), user, conn).await?;

		let limit = std::cmp::min(pagination.limit, 100);
		let mut query = book_club_discussion::Entity::find()
			.filter(book_club_discussion::Column::BookClubId.eq(book_club_id.as_ref()))
			.order_by_asc(book_club_discussion::Column::Id);
		if let Some(after) = &pagination.after {
			query = query.filter(book_club_discussion::Column::Id.gt(after.as_str()));
		}

		let discussions = query.limit(limit).all(conn).await?;

		let current_cursor = pagination
			.after
			.or_else(|| discussions.first().map(|d| d.id.clone()));
		let next_cursor = match discussions.last().map(|d| d.id.clone()) {
			Some(id) if discussions.len() == limit as usize => Some(id),
			_ => None,
		};

		Ok(CursorPaginatedResponse {
			nodes: discussions
				.into_iter()
				.map(BookClubDiscussion::from)
				.collect(),
			cursor_info: CursorPaginationInfo {
				current_cursor,
				next_cursor,
				limit,
			},
		})
	}

	/// Get a single message by ID
	#[graphql(guard = "PermissionGuard::one(UserPermission::AccessBookClub)")]
	async fn book_club_discussion_message(
		&self,
		ctx: &Context<'_>,
		id: ID,
	) -> Result<BookClubDiscussionMessage> {
		let AuthContext { user, .. } = ctx.data::<AuthContext>()?;
		let conn = ctx.data::<CoreContext>()?.conn.as_ref();

		let message = book_club_discussion_message::Entity::find_by_id(id.as_ref())
			// NoirPanther: what the reader blocked or reported is not there for them
			.filter(club_visibility::messages_for(&user.id))
			.one(conn)
			.await?
			.ok_or("Message not found")?;

		let discussion = book_club_discussion::Entity::find_by_id(&message.discussion_id)
			.one(conn)
			.await?
			.ok_or("Discussion not found")?;

		verify_read_access(&discussion.book_club_id, user, conn).await?;

		Ok(message.into())
	}

	/// Get messages in a discussion
	#[graphql(guard = "PermissionGuard::one(UserPermission::AccessBookClub)")]
	async fn book_club_discussion_messages(
		&self,
		ctx: &Context<'_>,
		discussion_id: ID,
		parent_id: Option<ID>,
		#[graphql(default)] pagination: CursorPagination,
	) -> Result<CursorPaginatedResponse<BookClubDiscussionMessage>> {
		let AuthContext { user, .. } = ctx.data::<AuthContext>()?;
		let conn = ctx.data::<CoreContext>()?.conn.as_ref();

		let discussion = book_club_discussion::Entity::find_by_id(discussion_id.as_ref())
			.one(conn)
			.await?
			.ok_or("Discussion not found")?;

		verify_read_access(&discussion.book_club_id, user, conn).await?;

		let mut query = book_club_discussion_message::Entity::find()
			.filter(
				book_club_discussion_message::Column::DiscussionId
					.eq(discussion_id.as_ref()),
			)
			.filter(book_club_discussion_message::Column::DeletedAt.is_null())
			// NoirPanther: without what the reader blocked or reported
			.filter(club_visibility::messages_for(&user.id));

		if let Some(parent_id) = parent_id {
			query = query.filter(
				book_club_discussion_message::Column::ParentMessageId
					.eq(parent_id.as_ref()),
			);
		} else {
			query = query.filter(
				book_club_discussion_message::Column::ParentMessageId
					.is_null()
					.or(book_club_discussion_message::Column::IsPinnedMessage.eq(true)),
			);
		}

		query = query
			.order_by_desc(book_club_discussion_message::Column::IsPinnedMessage)
			.order_by_desc(book_club_discussion_message::Column::Timestamp)
			.order_by_desc(book_club_discussion_message::Column::Id);

		let limit = Ord::min(pagination.limit, 100);
		if let Some(after) = &pagination.after {
			query = query.filter(older_than(after, conn).await?);
		}

		let messages = query.limit(limit).all(conn).await?;

		let current_cursor = pagination
			.after
			.or_else(|| messages.first().map(|m| m.id.clone()));

		let next_cursor = match messages.last().map(|m| m.id.clone()) {
			Some(id) if messages.len() == limit as usize => Some(id),
			_ => None,
		};

		Ok(CursorPaginatedResponse {
			nodes: messages
				.into_iter()
				.map(BookClubDiscussionMessage::from)
				.collect(),
			cursor_info: CursorPaginationInfo {
				current_cursor,
				next_cursor,
				limit,
			},
		})
	}

	#[graphql(guard = "PermissionGuard::one(UserPermission::AccessBookClub)")]
	async fn previous_book_club_discussions(
		&self,
		ctx: &Context<'_>,
		book_club_id: ID,
	) -> Result<Vec<BookClubDiscussion>> {
		let AuthContext { user, .. } = ctx.data::<AuthContext>()?;
		let conn = ctx.data::<CoreContext>()?.conn.as_ref();

		verify_read_access(book_club_id.as_ref(), user, conn).await?;

		let current_book_position =
			match book_club_book::Entity::get_current_or_next_position(
				book_club_id.as_ref(),
				conn,
			)
			.await?
			{
				Some(pos) => pos,
				// No books exist at all, so there can be no previous discussions
				None => return Ok(vec![]),
			};

		let discussions = book_club_discussion::Entity::find()
			.filter(book_club_discussion::Column::BookClubId.eq(book_club_id.as_ref()))
			.filter(book_club_discussion::Column::IsPinned.eq(false))
			// If the discussion is linked to a book, it should only be included if it is linked to a book BEFORE
			// the current book.
			.filter(
				book_club_discussion::Column::BookClubBookId
					.is_not_null()
					.and(
						book_club_discussion::Column::BookClubBookId.in_subquery(
							Query::select()
								.column(book_club_book::Column::Id)
								.from(book_club_book::Entity)
								.and_where(
									sea_orm::sea_query::Expr::col(
										book_club_book::Column::BookClubId,
									)
									.eq(book_club_id.as_ref()),
								)
								.and_where(
									sea_orm::sea_query::Expr::col(
										book_club_book::Column::Position,
									)
									.lt(current_book_position),
								)
								.take(),
						),
					),
			)
			.order_by_desc(book_club_discussion::Column::CreatedAt)
			.all(conn)
			.await?;

		Ok(discussions
			.into_iter()
			.map(BookClubDiscussion::from)
			.collect())
	}
}

/// NoirPanther: the messages after `cursor` in the order they are listed in — pinned first, then
/// the newest. Upstream compared ids here, and message ids are random: the second page of a chat
/// repeated the first and lost the rest
async fn older_than(cursor: &str, conn: &DatabaseConnection) -> Result<Condition> {
	use book_club_discussion_message::{Column, Entity};

	let last = Entity::find_by_id(cursor)
		.one(conn)
		.await?
		.ok_or("Invalid cursor")?;
	// compared inside the database, as stored: SQLite keeps dates as text
	let timestamp = || {
		Expr::from(
			Query::select()
				.column(Column::Timestamp)
				.from(Entity)
				.and_where(Expr::col(Column::Id).eq(cursor))
				.to_owned(),
		)
	};
	let older = Condition::any()
		.add(Column::Timestamp.into_expr().lt(timestamp()))
		.add(
			Condition::all()
				.add(Column::Timestamp.into_expr().eq(timestamp()))
				.add(Column::Id.lt(cursor)),
		);
	let same_part = Condition::all()
		.add(Column::IsPinnedMessage.eq(last.is_pinned_message))
		.add(older);

	Ok(if last.is_pinned_message {
		// the rest of the pinned ones, then everything that isn't
		Condition::any()
			.add(same_part)
			.add(Column::IsPinnedMessage.eq(false))
	} else {
		same_part
	})
}
