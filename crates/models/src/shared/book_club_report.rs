use async_graphql::Enum;
use sea_orm::entity::prelude::*;

/// NoirPanther: why something in a book club was reported
#[derive(Eq, Copy, Hash, Debug, Clone, EnumIter, PartialEq, DeriveActiveEnum, Enum)]
#[sea_orm(
	rs_type = "String",
	rename_all = "SCREAMING_SNAKE_CASE",
	db_type = "String(StringLen::None)"
)]
pub enum BookClubReportReason {
	/// Insults, harassment
	Abuse,
	/// Threats, violence
	Violence,
	/// Sexual content
	Sexual,
	Spam,
	Other,
}

/// NoirPanther: what a report is about
#[derive(Eq, Copy, Hash, Debug, Clone, PartialEq, Enum)]
pub enum BookClubReportKind {
	Message,
	Suggestion,
	Member,
}
