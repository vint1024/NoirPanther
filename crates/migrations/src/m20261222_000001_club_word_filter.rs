use sea_orm_migration::prelude::*;

/// NoirPanther: whether the server's book clubs refuse messages with obscene words, slurs and
/// threats (`models::shared::club_word_filter`). Off: it is for whoever runs the server to turn on.
#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
	async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
		if manager
			.has_column("server_config", "club_word_filter")
			.await?
		{
			return Ok(());
		}

		manager
			.alter_table(
				Table::alter()
					.table(ServerConfig::Table)
					.add_column(
						ColumnDef::new(ServerConfig::ClubWordFilter)
							.boolean()
							.not_null()
							.default(false),
					)
					.to_owned(),
			)
			.await
	}

	async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
		manager
			.alter_table(
				Table::alter()
					.table(ServerConfig::Table)
					.drop_column(ServerConfig::ClubWordFilter)
					.to_owned(),
			)
			.await
	}
}

#[derive(DeriveIden)]
enum ServerConfig {
	Table,
	ClubWordFilter,
}
