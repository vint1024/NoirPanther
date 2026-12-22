use async_graphql::{Context, Object, Result};
use models::{
	entity::book_club_invitation,
	shared::{club_visibility, enums::UserPermission},
};
use sea_orm::{ColumnTrait, QueryFilter};

use crate::{
	data::{AuthContext, CoreContext},
	guard::PermissionGuard,
	object::book_club_invitation::BookClubInvitation,
};

#[derive(Default)]
pub struct BookClubInvitationQuery;

#[Object]
impl BookClubInvitationQuery {
	/// Get all pending invitations for the current user
	#[graphql(guard = "PermissionGuard::one(UserPermission::AccessBookClub)")]
	async fn my_book_club_invitations(
		&self,
		ctx: &Context<'_>,
	) -> Result<Vec<BookClubInvitation>> {
		let AuthContext { user, .. } = ctx.data::<AuthContext>()?;
		let conn = ctx.data::<CoreContext>()?.conn.as_ref();

		let invitations =
			book_club_invitation::Entity::find_for_user(user)
				// NoirPanther: not to a club of someone the reader has blocked
				.filter(book_club_invitation::Column::BookClubId.not_in_subquery(
					club_visibility::clubs_of_blocked_creators(&user.id),
				))
				.all(conn)
				.await?;

		Ok(invitations
			.into_iter()
			.map(BookClubInvitation::from)
			.collect())
	}
}
