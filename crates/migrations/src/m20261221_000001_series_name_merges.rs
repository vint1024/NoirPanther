use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

/// NoirPanther: series merging in metadata-organized libraries (Stump 0.1.16). There a series
/// has no folder — it is the series name from the books' metadata, and the server creates and
/// removes such series itself — so a merge is remembered by NAME: books whose metadata names
/// `source_name` belong to the target series. The folder merges of `series_merges` stay as
/// they are; this table only holds merges of virtual series, one name per library.
#[async_trait::async_trait]
impl MigrationTrait for Migration {
	async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
		manager
			.create_table(
				Table::create()
					.table(SeriesNameMerges::Table)
					.if_not_exists()
					.col(
						ColumnDef::new(SeriesNameMerges::Id)
							.integer()
							.not_null()
							.auto_increment()
							.primary_key(),
					)
					.col(
						ColumnDef::new(SeriesNameMerges::LibraryId)
							.text()
							.not_null(),
					)
					.col(
						ColumnDef::new(SeriesNameMerges::TargetSeriesId)
							.text()
							.not_null(),
					)
					.col(
						ColumnDef::new(SeriesNameMerges::SourceName)
							.text()
							.not_null(),
					)
					.foreign_key(
						ForeignKey::create()
							.name("fk-series_name_merges-library")
							.from(SeriesNameMerges::Table, SeriesNameMerges::LibraryId)
							.to(Libraries::Table, Libraries::Id)
							.on_delete(ForeignKeyAction::Cascade)
							.on_update(ForeignKeyAction::Cascade),
					)
					.foreign_key(
						ForeignKey::create()
							.name("fk-series_name_merges-target")
							.from(
								SeriesNameMerges::Table,
								SeriesNameMerges::TargetSeriesId,
							)
							.to(Series::Table, Series::Id)
							.on_delete(ForeignKeyAction::Cascade)
							.on_update(ForeignKeyAction::Cascade),
					)
					.to_owned(),
			)
			.await?;

		manager
			.create_index(
				Index::create()
					.if_not_exists()
					.name("idx-series_name_merges-library-name")
					.table(SeriesNameMerges::Table)
					.col(SeriesNameMerges::LibraryId)
					.col(SeriesNameMerges::SourceName)
					.unique()
					.to_owned(),
			)
			.await?;

		manager
			.create_index(
				Index::create()
					.if_not_exists()
					.name("idx-series_name_merges-target")
					.table(SeriesNameMerges::Table)
					.col(SeriesNameMerges::TargetSeriesId)
					.to_owned(),
			)
			.await?;

		Ok(())
	}

	async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
		manager
			.drop_table(Table::drop().table(SeriesNameMerges::Table).to_owned())
			.await?;

		Ok(())
	}
}

#[derive(DeriveIden)]
enum SeriesNameMerges {
	Table,
	Id,
	LibraryId,
	TargetSeriesId,
	SourceName,
}

#[derive(DeriveIden)]
enum Series {
	Table,
	Id,
}

#[derive(DeriveIden)]
enum Libraries {
	Table,
	Id,
}
