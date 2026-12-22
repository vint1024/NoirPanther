//! NoirPanther: the book clubs' word filter at the door, for everything a person writes into a club:
//! messages, suggestions and other books, the club's own name, description and roles, a discussion's
//! title, the name a member goes by.

use async_graphql::{Error, ErrorExtensions, Result};
use models::{
	entity::{server_config, user::AuthUser},
	shared::club_word_filter::has_unacceptable_words,
};
use sea_orm::{DatabaseConnection, EntityTrait};

/// How the apps tell this refusal from a failure: they ask to change the text
const REFUSED: &str = "CLUB_WORDS_REFUSED";

/// Refuses the texts if the server has the filter on and one of them has such words
pub async fn refuse_unacceptable_words(
	conn: &DatabaseConnection,
	texts: &[Option<&str>],
) -> Result<()> {
	// The words first: almost every text is fine, and then the settings needn't be read
	if !texts.iter().flatten().any(|t| has_unacceptable_words(t)) {
		return Ok(());
	}
	let config = server_config::Entity::find().one(conn).await?;
	if !config.is_some_and(|config| config.club_word_filter) {
		return Ok(());
	}
	Err(Error::new(
		"This server doesn't accept some of these words, please change the text",
	)
	.extend_with(|_, e| e.set("code", REFUSED)))
}

/// The name a person chose to go by in a club. Their username isn't one: the apps send it for a
/// member who chose none, whoever runs the server gave it, and they couldn't change it here
pub fn chosen_name<'a>(user: &AuthUser, name: Option<&'a str>) -> Option<&'a str> {
	name.filter(|name| *name != user.username)
}
