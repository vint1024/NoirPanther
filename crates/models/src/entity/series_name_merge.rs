use std::collections::HashMap;

use sea_orm::entity::prelude::*;

/// NoirPanther: a merge of a virtual series (metadata-organized libraries): books whose
/// metadata names `source_name` belong to the target series instead of a series of their own.
/// The membership resolver consults this map, so the source series is not re-created when the
/// books are scanned or their metadata changes, and un-merging restores it. Folder merges live
/// in [`super::series_merge`]
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Eq)]
#[sea_orm(table_name = "series_name_merges")]
pub struct Model {
	#[sea_orm(primary_key)]
	pub id: i32,
	#[sea_orm(column_type = "Text")]
	pub library_id: String,
	#[sea_orm(column_type = "Text")]
	pub target_series_id: String,
	#[sea_orm(column_type = "Text")]
	pub source_name: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
	#[sea_orm(
		belongs_to = "super::series::Entity",
		from = "Column::TargetSeriesId",
		to = "super::series::Column::Id",
		on_update = "Cascade",
		on_delete = "Cascade"
	)]
	TargetSeries,
	#[sea_orm(
		belongs_to = "super::library::Entity",
		from = "Column::LibraryId",
		to = "super::library::Column::Id",
		on_update = "Cascade",
		on_delete = "Cascade"
	)]
	Library,
}

impl Related<super::series::Entity> for Entity {
	fn to() -> RelationDef {
		Relation::TargetSeries.def()
	}
}

impl ActiveModelBehavior for ActiveModel {}

impl Entity {
	/// The merged names of a library: source name → target series id
	pub async fn fetch_map_for_library<C: ConnectionTrait>(
		conn: &C,
		library_id: &str,
	) -> Result<HashMap<String, String>, DbErr> {
		Ok(Entity::find()
			.filter(Column::LibraryId.eq(library_id))
			.all(conn)
			.await?
			.into_iter()
			.map(|row| (row.source_name, row.target_series_id))
			.collect())
	}
}
