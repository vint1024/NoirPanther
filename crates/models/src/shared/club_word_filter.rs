//! NoirPanther: the word filter of the book clubs. Apple asks an app where people read each other
//! for "a method for filtering objectionable material from being posted" (1.2); whether a server
//! uses it is up to whoever runs it (`server_config.club_word_filter`, off by default).
//!
//! Simple on purpose: short Russian and English lists of obscene words, slurs and plain threats,
//! and the usual ways around them — a letter behind an asterisk ("х*й"), a letter of the other
//! alphabet or a digit in its place, a letter held down. A word that is also a name, a book's
//! title or an ordinary word stays out of the lists: in a book club "Moby Dick" has to pass.

use std::iter::once;

use unicode_normalization::UnicodeNormalization;

/// Obscene wherever it stands in a word; no ordinary word has these letters in a row
const RU_ANYWHERE: &[&str] = &["пизд", "бляд"];

/// Obscene or a slur when a word begins with it. The two shortest roots only behind their prefixes
/// and with their own endings: they are also in "страхует" and "психуй", "хлеб" and "употреблять"
const RU_START: &[&str] = &[
	"хуй",
	"хуя",
	"хуе",
	"хуит",
	"хуил",
	"нахуй",
	"нахуя",
	"нахуе",
	"похуй",
	"похуя",
	"похуи",
	"похуе",
	"дохуя",
	"дохуи",
	"охуе",
	"охуи",
	"охуя",
	"нихуя",
	"нихуе",
	"нехуй",
	"нехуя",
	"захуя",
	"выхуя",
	"расхуя",
	"прихуя",
	"отхуя",
	"перехуя",
	// the verb and what is made of it
	"еба",
	"ебе",
	"еби",
	"ебл",
	"ебн",
	"ебош",
	"ебуч",
	"ебут",
	"ебущ",
	"заеб",
	"наеб",
	"выеб",
	"поеб",
	"доеб",
	"уеб",
	"отъеб",
	"отьеб",
	"объеб",
	"обьеб",
	"разъеб",
	"разьеб",
	"съеб",
	"сьеб",
	"въеб",
	"вьеб",
	"взъеб",
	"взьеб",
	"подъеб",
	"подьеб",
	"недоеб",
	"перееб",
	"проеб",
	"приеб",
	"изъеб",
	"изьеб",
	"долбоеб",
	"далбаеб",
	"мозгоеб",
	"остоеб",
	"невъеб",
	"невьеб",
	// the rest
	"блят",
	"мудак",
	"мудач",
	"мудил",
	"мудозв",
	"мудоеб",
	"гандон",
	"гондон",
	"залуп",
	"мандавош", // slurs
	"пидор",
	"пидар",
	"пидер",
	"пидр",
	"педрил",
	"гомосек",
	"ниггер",
	"негритос",
	"черномаз",
	"черножоп",
	"узкоглаз",
	"жидяр",
	"жидовн",
	"жидовск",
	"кацап",
	"пиндос",
	"чуркобес",
	"чуркест",
	"хохлосвин",
];

const RU_WHOLE: &[&str] = &[
	"бля",
	"еб",
	"ебу",
	"пиздец",
	"блядь",
	"блять",
	"педик",
	"педики",
	"педика",
	"педиков",
	"педику",
	"педикам",
	"педиком",
	"педиками",
	"жиды",
	"жидов",
	"жидам",
	"жидами",
	"жидовка",
	"жидовки",
	"хачи",
	"хачей",
	"хачам",
	"хачами",
	"чурки",
	"чуркам",
	"чурками",
	"хохлы",
	"хохлам",
	"хохлами",
	"москали",
	"москалей",
	"азеры",
	"убейся",
	"повесься",
	"сдохни",
	"сдохните",
];

const EN_ANYWHERE: &[&str] = &["fuck"];

const EN_START: &[&str] = &[
	"nigger",
	"faggot",
	"cocksuck",
	"asshole",
	"arsehole",
	"dickhead",
	"wanker",
	"bullshit",
	"shithead",
	"shithole",
	"shitface",
	"wetback",
	"raghead",
	"towelhead",
];

/// "shit" and the like only as whole words: "Matsushita", "Scunthorpe"
const EN_WHOLE: &[&str] = &[
	"shit", "shits", "shitty", "cunt", "cunts", "bitch", "bitches", "bitchy", "twat",
	"twats", "nigga", "niggas", "kike", "kikes", "gook", "gooks", "tranny", "trannies",
	"paki", "pakis", "kys", // Russian in Latin letters
	"blyat", "blyad", "pizda", "pizdec", "pidor", "pidoras", "pidaras", "nahuy", "nahui",
];

/// Threats, as the words that follow one another
const THREATS: &[&[&str]] = &[
	&["убью", "тебя"],
	&["тебя", "убью"],
	&["убью", "вас"],
	&["вас", "убью"],
	&["зарежу", "тебя"],
	&["тебя", "зарежу"],
	&["прирежу", "тебя"],
	&["тебя", "прирежу"],
	&["изнасилую", "тебя"],
	&["тебя", "изнасилую"],
	&["убей", "себя"],
	&["убейте", "себя"],
	&["чтоб", "ты", "сдох"],
	&["чтобы", "ты", "сдох"],
	&["чтоб", "вы", "сдохли"],
	&["чтобы", "вы", "сдохли"],
	&["kill", "yourself"],
	&["kill", "urself"],
	&["i", "will", "kill", "you"],
	&["i", "ll", "kill", "you"],
	&["ill", "kill", "you"],
	&["m", "gonna", "kill", "you"],
	&["im", "gonna", "kill", "you"],
	&["m", "going", "to", "kill", "you"],
	&["am", "going", "to", "kill", "you"],
	&["im", "going", "to", "kill", "you"],
	&["hope", "you", "die"],
	&["rape", "you"],
	&["slit", "your", "throat"],
];

/// Whether the text has a word (or a threat) that a club with the filter on doesn't take
pub fn has_unacceptable_words(text: &str) -> bool {
	let words = split_words(text);
	words.iter().any(|word| is_unacceptable(word)) || {
		let plain: Vec<String> = words.iter().map(|word| plain(word)).collect();
		THREATS.iter().any(|threat| {
			plain
				.windows(threat.len())
				.any(|said| said.iter().zip(*threat).all(|(a, b)| a == b))
		})
	}
}

/// Stands for a letter someone didn't want to write out
fn is_mask(c: char) -> bool {
	matches!(c, '*' | '#')
}

fn is_cyrillic(c: char) -> bool {
	matches!(c, '\u{0400}'..='\u{04FF}')
}

/// Nothing to see, or a mark over a letter: neither may come between the letters of a word
fn is_invisible(c: char) -> bool {
	matches!(
		c,
		'\u{00AD}'
			| '\u{0300}'..='\u{036F}'
			| '\u{0483}'..='\u{0489}'
			| '\u{061C}'
			| '\u{115F}'
			| '\u{1160}'
			| '\u{17B4}'
			| '\u{17B5}'
			| '\u{180B}'..='\u{180F}'
			| '\u{200B}'..='\u{200F}'
			| '\u{202A}'..='\u{202E}'
			| '\u{2060}'..='\u{206F}'
			| '\u{20D0}'..='\u{20FF}'
			| '\u{FE00}'..='\u{FE0F}'
			| '\u{FEFF}'
			| '\u{FFF0}'..='\u{FFFB}'
			| '\u{E0000}'..='\u{E0FFF}'
	)
}

/// The text's words in lower case, with letters of other styles ("ｆ", "𝐟") as plain ones, marks and
/// invisible characters dropped ("ё" is "е"), a letter held down ("бляяяядь") written once
fn split_words(text: &str) -> Vec<Vec<char>> {
	let mut words = vec![];
	let mut word: Vec<char> = vec![];
	// Taken apart, a letter with a mark is the letter and the mark: "ú" is read as "u"
	for c in text.nfkd().flat_map(char::to_lowercase).chain(once(' ')) {
		match c {
			// …but "й" is a letter of its own
			'\u{0306}' if word.last() == Some(&'и') => {
				word.pop();
				word.push('й');
			},
			_ if is_invisible(c) => {},
			_ if c.is_alphanumeric() || is_mask(c) || matches!(c, '@' | '$') => {
				word.push(c)
			},
			_ => {
				// "#книга", "@name", "**bold**"
				let start = word
					.iter()
					.position(|c| !is_mask(*c) && *c != '@')
					.unwrap_or(word.len());
				if start < word.len() {
					words.push(once_each(&word[start..]));
				}
				word.clear();
			},
		}
	}
	words
}

/// Three and more of one letter in a row are one; two may be the word's own ("nigger", "Niger")
fn once_each(word: &[char]) -> Vec<char> {
	word.chunk_by(|a, b| a == b)
		.flat_map(|run| {
			let kept = if run.len() > 2 && !is_mask(run[0]) {
				1
			} else {
				run.len()
			};
			&run[..kept]
		})
		.copied()
		.collect()
}

fn is_unacceptable(word: &[char]) -> bool {
	let any = |list: &[&str], word: &[char], found: fn(&[char], &[char]) -> bool| {
		list.iter()
			.any(|stem| found(word, &stem.chars().collect::<Vec<_>>()))
	};
	if word.iter().any(|c| is_cyrillic(*c)) {
		let word: Vec<char> = word.iter().map(|c| to_cyrillic(*c)).collect();
		if any(RU_ANYWHERE, &word, anywhere)
			|| any(RU_START, &word, at_start)
			|| any(RU_WHOLE, &word, whole)
		{
			return true;
		}
	}
	if word.iter().any(char::is_ascii_alphabetic) {
		let word: Vec<char> = word.iter().map(|c| to_latin(*c)).collect();
		return any(EN_ANYWHERE, &word, anywhere)
			|| any(EN_START, &word, at_start)
			|| any(EN_WHOLE, &word, whole);
	}
	false
}

/// Letter by letter; a masked one fits any, as long as two are written out
fn fits(letters: &[char], stem: &[char]) -> bool {
	letters.len() == stem.len()
		&& letters.iter().zip(stem).all(|(c, s)| c == s || is_mask(*c))
		&& letters.iter().filter(|c| !is_mask(**c)).count() >= 2
}

fn anywhere(word: &[char], stem: &[char]) -> bool {
	word.windows(stem.len()).any(|letters| fits(letters, stem))
}

fn at_start(word: &[char], stem: &[char]) -> bool {
	word.get(..stem.len())
		.is_some_and(|letters| fits(letters, stem))
}

/// With and without the asterisks at its end: "бл*" and "**бля**"
fn whole(word: &[char], stem: &[char]) -> bool {
	let end = word
		.iter()
		.rposition(|c| !is_mask(*c))
		.map_or(0, |last| last + 1);
	fits(word, stem) || fits(&word[..end], stem)
}

/// The word as the lists of threats have it
fn plain(word: &[char]) -> String {
	let cyrillic = word.iter().filter(|c| is_cyrillic(**c)).count();
	let latin = word.iter().filter(|c| c.is_ascii_alphabetic()).count();
	word.iter()
		.filter(|c| !is_mask(**c))
		.map(|c| {
			if cyrillic > latin {
				to_cyrillic(*c)
			} else {
				to_latin(*c)
			}
		})
		.collect()
}

/// A Latin letter or a digit that looks like a Russian one
fn to_cyrillic(c: char) -> char {
	match c {
		'a' | '@' => 'а',
		'c' => 'с',
		'e' => 'е',
		'h' => 'н',
		'k' => 'к',
		'm' => 'м',
		'o' | '0' => 'о',
		'p' => 'р',
		't' => 'т',
		'x' => 'х',
		'y' => 'у',
		'3' => 'з',
		'4' => 'ч',
		'6' => 'б',
		_ => c,
	}
}

fn to_latin(c: char) -> char {
	match c {
		'а' | '@' | '4' => 'a',
		'с' => 'c',
		'е' | '3' => 'e',
		'н' => 'h',
		'і' | '1' => 'i',
		'к' => 'k',
		'м' => 'm',
		'о' | '0' => 'o',
		'р' => 'p',
		'$' | '5' => 's',
		'т' | '7' => 't',
		'х' => 'x',
		'у' => 'y',
		_ => c,
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn refused(texts: &[&str]) {
		for text in texts {
			assert!(has_unacceptable_words(text), "should be refused: {text}");
		}
	}

	fn accepted(texts: &[&str]) {
		for text in texts {
			assert!(!has_unacceptable_words(text), "should pass: {text}");
		}
	}

	#[test]
	fn refuses_obscene_words_and_slurs() {
		refused(&[
			"Да иди ты на хуй",
			"НАХУЙ",
			"охуенная книга",
			"нихуя себе",
			"похуй",
			"какой-то пиздец",
			"Распиздяй",
			"блядь, снова",
			"ну бля",
			"Ёб твою мать",
			"заебал уже",
			"наёбывают",
			"Долбоёб",
			"съебись",
			"мудак",
			"пидорас",
			"эти чурки",
			"what the fuck",
			"Motherfucker!",
			"you piece of shit",
			"stupid bitch",
			"nigger",
			"faggots",
			"blyat",
		]);
	}

	#[test]
	fn refuses_the_usual_ways_around() {
		refused(&[
			"х*й",
			"п**да",
			"п****ц",
			"б***ь",
			"бл*",
			"**бля**",
			"#хуй",
			// Latin letters among the Russian ones, and the other way round
			"xуй",
			"пи3да",
			"6лядь",
			"fuсk",
			"f*ck",
			"f**k",
			"sh1t",
			"$hit",
			"хууууй",
			"fuuuuck",
			"ху\u{200B}й",
			"fu\u{200E}ck",
			"f\u{2063}uck",
			"fuc\u{FE0F}k",
			"х\u{E0020}уй",
			// a stress mark, other styles of the same letters
			"бля\u{0301}дь",
			"ху\u{0306}й",
			"fu\u{0301}ck",
			"fúck",
			"fü\u{0308}ck",
			"šhít",
			"\u{0438}\u{0306}, х\u{0443}\u{0438}\u{0306}",
			"ｆｕｃｋ",
			"𝐟𝐮𝐜𝐤",
			"ⓕⓤⓒⓚ",
			// "й" as a letter and its mark
			"хуи\u{0306}",
		]);
	}

	#[test]
	fn refuses_threats() {
		refused(&[
			"Я тебя убью!",
			"убью  тебя, понял?",
			"Чтоб ты сдох",
			"лучше убей себя",
			"Сдохни",
			"kill yourself",
			"I'll kill you",
			"I’m gonna kill you",
			"KYS",
		]);
	}

	/// Ordinary words, names and titles with the same letters in them
	#[test]
	fn lets_ordinary_words_pass() {
		accepted(&[
			"",
			"***",
			"Хлеб, небо, ребёнок, учебник, серебро и мебель",
			"Употреблять, оскорблять, ослаблять, три рубля, полкорабля, сабля",
			"Требовать, погребальный, хребет, гребень, колебание, себе, тебе",
			"Команда, мандарин, мандат, мудрый, педикюр, спидораннер",
			"Застрахуй, страхует, страхуя, не психуй, психуя, штрихует, подхуже",
			"Екатеринбург, он же Ебург",
			"Мой, твой, край, Йошкар-Ола, café, naïve, Küche, garçon, piñata, Dvořák",
			"Хохлов и Жидков, хохол на голове, чихуахуа, хочу",
			"Я убью время за книгой, а тебя подожду",
			"Он сказал, что сдох телефон",
			"Moby Dick, Scunthorpe, Matsushita, shiitake, Niger, Nigeria",
			"assassin, cocktail, class, Hancock, analysis, Essex",
			"This book is killing me; who will kill you off in chapter 3?",
			"C#, 10*5, a*b*c, **bold**, #книга, @cat, $5",
			"стр. 5*, см. с. 12**",
			"за\u{0301}мок, 👍🏽, 👨\u{200D}👩\u{200D}👧, №5, 1½, ＡＢＣ",
		]);
	}

	/// The text of a library, to see what ordinary prose the filter would refuse:
	/// `CLUB_WORDS_CORPUS=<dir of .txt> cargo test -p models corpus -- --ignored --nocapture`
	#[test]
	#[ignore = "needs a folder of texts"]
	fn corpus() {
		let dir = std::env::var("CLUB_WORDS_CORPUS").expect("CLUB_WORDS_CORPUS");
		let (mut lines, mut hits) = (0, 0);
		for file in std::fs::read_dir(dir).unwrap().flatten() {
			let text = std::fs::read(file.path()).unwrap();
			for line in String::from_utf8_lossy(&text).lines() {
				lines += 1;
				if has_unacceptable_words(line) {
					hits += 1;
					let words: Vec<String> = split_words(line)
						.iter()
						.filter(|w| is_unacceptable(w))
						.map(|w| w.iter().collect())
						.collect();
					println!("{:?} {words:?} {}", file.file_name(), {
						let short: String = line.chars().take(160).collect();
						short
					});
				}
			}
		}
		println!("{hits} of {lines} lines");
	}
}
