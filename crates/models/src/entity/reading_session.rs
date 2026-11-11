use async_graphql::SimpleObject;
use chrono::Utc;
use sea_orm::{
	entity::prelude::*,
	prelude::async_trait::async_trait,
	sea_query::{Alias, ConditionType, Query, SelectStatement},
	ActiveValue, Condition, DbBackend, DeriveEntityModel, ExprTrait, FromJsonQueryResult,
	FromQueryResult, JoinType, QueryOrder, QuerySelect, RelationDef,
};
use serde::{Deserialize, Serialize};

use crate::{
	entity::reading_device,
	prefixer::{parse_query_to_model, parse_query_to_model_optional, Prefixer},
	shared::{enums::ReadingStatus, readium::ReadiumLocator},
};

use super::{
	media,
	user::{self, AuthUser},
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, FromJsonQueryResult)]
pub struct DeviceIds(pub Vec<String>);

// TODO: add optional timezone
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Eq, SimpleObject)]
#[graphql(name = "ReadingSessionModel")]
#[sea_orm(table_name = "reading_sessions")]
pub struct Model {
	#[sea_orm(primary_key, auto_increment = true)]
	pub id: i32,

	/// the "logical" date of this session, based on user prefs and start time
	pub session_date: Date,

	#[sea_orm(column_type = "Json", nullable)]
	pub start_locator: Option<ReadiumLocator>,
	#[sea_orm(column_type = "Json", nullable)]
	pub end_locator: Option<ReadiumLocator>,

	pub start_page: Option<i32>,
	pub end_page: Option<i32>,

	pub start_percentage: Option<Decimal>,
	pub end_percentage: Option<Decimal>,

	#[sea_orm(column_type = "Text", nullable)]
	pub koreader_progress: Option<String>,
	/// accumulated reading time for this session, updated via deltas (not overwritten)
	pub elapsed_seconds: Option<i64>,

	/// which read-through of this book this session belongs to (1-indexed)
	#[sea_orm(default_value = "1")]
	pub readthrough_number: i32,

	/// the status of this session. this might feel confusing when considering that sessions will
	/// remain in place even after completion/dnf, but the idea is that the status represents the
	/// state of the session when it was last updated
	#[sea_orm(column_type = "Text")]
	pub status: ReadingStatus,

	/// all device ids that contributed updates to this session
	#[graphql(skip)]
	#[sea_orm(column_type = "Json", nullable)]
	pub device_ids: Option<DeviceIds>,

	#[sea_orm(column_type = "Text")]
	pub media_id: String,
	#[sea_orm(column_type = "Text")]
	pub user_id: String,

	pub created_at: DateTimeWithTimeZone,
	pub updated_at: Option<DateTimeWithTimeZone>,
	#[sea_orm(
		belongs_to,
		from = "media_id",
		to = "id",
		on_update = "Cascade",
		on_delete = "Cascade"
	)]
	#[graphql(skip)]
	pub media: BelongsTo<media::Entity>,
	#[sea_orm(
		belongs_to,
		from = "user_id",
		to = "id",
		on_update = "Cascade",
		on_delete = "Cascade"
	)]
	#[graphql(skip)]
	pub user: BelongsTo<user::Entity>,
}

impl Model {
	/// whether this session is "finalized"
	pub fn is_finalized(&self) -> bool {
		matches!(
			self.status,
			ReadingStatus::Finished | ReadingStatus::Abandoned
		)
	}

	/// whether this session represents a completed readthrough (i.e. status = Finished)
	pub fn is_complete(&self) -> bool {
		self.status == ReadingStatus::Finished
	}
}

// TODO(devices): sessions now store multiple devices, so not sure how to approach this.
// we don't use it for now, so it's fine, but should be revisited. i also don't know if some of the integrations
// which this is meant to support (e.g. koreader) care about multiple devices. maybe i just add e.g.
// find_with_kind("koreader") or something
#[derive(Debug, Clone)]
pub struct ModelWithDevice {
	pub model: Model,
	pub device: Option<reading_device::Model>,
}

/// The `reading_sessions` → `reading_devices` LEFT JOIN on the session's first
/// device id. `device_ids` is a JSON array, and extracting its first element is
/// backend-specific SQL (`json_extract` on SQLite, `->>` on PostgreSQL, …), so
/// the caller passes the active [`DbBackend`].
///
/// Since Stump 0.1.12 a reading device is keyed by `(id, user_id)`: two users
/// may each have a device with the same id. The relation's own `from = to`
/// predicate is therefore the owner (`reading_sessions.user_id =
/// reading_devices.user_id`), AND-ed with the first-device match, so a session
/// never picks up another user's device of the same name. (Before, the
/// predicate was a never-matching placeholder OR-ed with the real condition;
/// `device_ids = id` itself is `json = text`, an error on PostgreSQL.)
pub fn device_join(backend: DbBackend) -> RelationDef {
	let first_device_matches = match backend {
		DbBackend::Postgres => {
			"reading_sessions.device_ids->>0 = reading_devices.id"
		},
		DbBackend::MySql => {
			"JSON_UNQUOTE(JSON_EXTRACT(reading_sessions.device_ids, '$[0]')) = reading_devices.id"
		},
		// https://sqlite.org/json1.html#the_json_extract_function
		DbBackend::Sqlite | _ => {
			"json_extract(reading_sessions.device_ids, '$[0]') = reading_devices.id"
		},
	};
	Entity::belongs_to(reading_device::Entity)
		.from(Column::UserId)
		.to(reading_device::Column::UserId)
		.condition_type(ConditionType::All)
		.on_condition(move |_left, _right| {
			Condition::all().add(Expr::cust(first_device_matches))
		})
		.into()
}

impl ModelWithDevice {
	pub fn find(backend: DbBackend) -> Select<Entity> {
		Prefixer::new(Entity::find().select_only())
			.add_columns(Entity)
			.add_columns(reading_device::Entity)
			.selector
			.join(JoinType::LeftJoin, device_join(backend))
	}
}

impl FromQueryResult for ModelWithDevice {
	fn from_query_result(
		res: &sea_orm::QueryResult,
		_pre: &str,
	) -> Result<Self, sea_orm::DbErr> {
		let model = parse_query_to_model::<Model, Entity>(res)?;
		let device = parse_query_to_model_optional::<
			reading_device::Model,
			reading_device::Entity,
		>(res)?;
		Ok(Self { model, device })
	}
}

// note: because DeviceIds is a JSON col we can't derive the relation, to do that we'd
// need a junction table instead, but i don't wanna deal with that rn so it's fine
impl Entity {
	/// subquery used to detect if there is a newer session row for the same
	/// `(user_id, media_id)` as the outer `reading_sessions` row
	pub fn newer_session_exists_subquery() -> SelectStatement {
		let inner_alias = Alias::new("rs2");

		// select 1 from reading_sessions as rs2
		Query::select()
			.expr(Expr::val(1))
			.from_as(Entity, inner_alias.clone())
			// where the book/media is matching
			.and_where(
				Expr::col((inner_alias.clone(), Column::UserId))
					.eq(Expr::col((Entity, Column::UserId))),
			)
			.and_where(
				Expr::col((inner_alias.clone(), Column::MediaId))
					.eq(Expr::col((Entity, Column::MediaId))),
			)
			// some of these may feel odd, but there are some edge cases that are more plausible.
			// in particular, i know there are multiple places in the codebase where i set
			// updated_at/created_at to the same timestamp (e.g., for newly created ones)
			.cond_where(
				// and one of the following is true:
				Condition::any()
					// the updated_at is newer than outer row's (i.e., more recent session update)
					.add(
						Expr::col((inner_alias.clone(), Column::UpdatedAt))
							.gt(Expr::col((Entity, Column::UpdatedAt))),
					)
					// or, if updated_at is the same, the created_at is newer (i.e., a new session created after the outer row)
					// ^ realistically this feels like it should never happen
					.add(
						Expr::col((inner_alias.clone(), Column::UpdatedAt))
							.eq(Expr::col((Entity, Column::UpdatedAt)))
							.and(
								Expr::col((inner_alias.clone(), Column::CreatedAt))
									.gt(Expr::col((Entity, Column::CreatedAt))),
							),
					)
					// if timestamps are all equal fallback to ids, relying on insert order
					.add(
						Expr::col((inner_alias.clone(), Column::UpdatedAt))
							.eq(Expr::col((Entity, Column::UpdatedAt)))
							.and(
								Expr::col((inner_alias.clone(), Column::CreatedAt))
									.eq(Expr::col((Entity, Column::CreatedAt)))
									.and(
										Expr::col((inner_alias, Column::Id))
											.gt(Expr::col((Entity, Column::Id))),
									),
							),
					),
			)
			.to_owned()
	}

	pub fn find_for_user(user: &AuthUser) -> Select<Entity> {
		Entity::find().filter(Column::UserId.eq(&user.id))
	}

	pub fn find_for_user_and_media(user: &AuthUser, media_id: &str) -> Select<Entity> {
		Entity::find()
			.filter(Column::UserId.eq(&user.id))
			.filter(Column::MediaId.eq(media_id))
	}

	pub fn find_latest_for_user_and_media(
		user: &AuthUser,
		media_id: &str,
	) -> Select<Entity> {
		Entity::find_for_user_and_media(user, media_id)
			.order_by_desc(Column::CreatedAt)
			.limit(1)
	}
}

#[async_trait]
impl ActiveModelBehavior for ActiveModel {
	async fn before_save<C>(mut self, _db: &C, insert: bool) -> Result<Self, DbErr>
	where
		C: ConnectionTrait,
	{
		let now = Utc::now();
		if insert {
			self.created_at = ActiveValue::Set(DateTimeWithTimeZone::from(now));
			self.status = match self.status {
				ActiveValue::Set(s) => ActiveValue::Set(s),
				_ => ActiveValue::Set(ReadingStatus::Reading),
			};
		}
		self.updated_at = ActiveValue::Set(Some(DateTimeWithTimeZone::from(now)));

		Ok(self)
	}
}

#[cfg(test)]
mod device_join_tests {
	use sea_orm::{DbBackend, QueryTrait};

	use super::ModelWithDevice;

	#[test]
	fn join_renders_backend_specific_first_device_lookup() {
		let pg = ModelWithDevice::find(DbBackend::Postgres)
			.build(DbBackend::Postgres)
			.to_string();
		assert!(pg.contains(r#"LEFT JOIN "reading_devices" ON "reading_sessions"."user_id" = "reading_devices"."user_id" AND (reading_sessions.device_ids->>0 = reading_devices.id)"#), "{pg}");
		assert!(
			!pg.contains("device_ids\" ="),
			"json = text comparison must not be emitted: {pg}"
		);

		let sqlite = ModelWithDevice::find(DbBackend::Sqlite)
			.build(DbBackend::Sqlite)
			.to_string();
		assert!(sqlite.contains(r#""reading_sessions"."user_id" = "reading_devices"."user_id" AND (json_extract(reading_sessions.device_ids, '$[0]') = reading_devices.id)"#), "{sqlite}");
	}
}
