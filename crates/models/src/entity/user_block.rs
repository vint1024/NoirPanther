use sea_orm::entity::prelude::*;

/// NoirPanther: `blocker_id` doesn't want to read `blocked_id`. Kept on the server so it holds on
/// every device; the blocked person isn't told. What it hides is in
/// [`crate::shared::club_visibility`]
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Eq)]
#[sea_orm(table_name = "user_blocks")]
pub struct Model {
	#[sea_orm(primary_key, auto_increment = false, column_type = "Text")]
	pub blocker_id: String,
	#[sea_orm(primary_key, auto_increment = false, column_type = "Text")]
	pub blocked_id: String,
	pub created_at: DateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
	#[sea_orm(
		belongs_to = "super::user::Entity",
		from = "Column::BlockedId",
		to = "super::user::Column::Id",
		on_update = "Cascade",
		on_delete = "Cascade"
	)]
	Blocked,
	#[sea_orm(
		belongs_to = "super::user::Entity",
		from = "Column::BlockerId",
		to = "super::user::Column::Id",
		on_update = "Cascade",
		on_delete = "Cascade"
	)]
	Blocker,
}

impl ActiveModelBehavior for ActiveModel {}
