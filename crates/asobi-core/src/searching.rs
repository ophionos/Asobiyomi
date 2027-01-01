//! What someone types to search the library. Each word must be found somewhere, in any order. `"two words"` belong together, `-word`
//! must not be found, and `genre:word` looks only there. The names are Mihon's, but for `notes`, which it finds only without one. Nothing that can be typed is an error: what is only
//! half there, such as `-` or `genre:`, counts as not typed yet.

use asobi_db::Manga;

#[derive(Clone, Copy, PartialEq)]
enum Place {
    Any,
    Title,
    Author,
    Artist,
    Genre,
    Description,
    Notes,
    Source,
    Language,
}

const PLACES: &[(&str, Place)] = &[
    ("title", Place::Title),
    ("author", Place::Author),
    ("artist", Place::Artist),
    ("genre", Place::Genre),
    ("desc", Place::Description),
    ("description", Place::Description),
    ("notes", Place::Notes),
    ("src", Place::Source),
    ("source", Place::Source),
    ("lang", Place::Language),
];

struct Term {
    place: Place,
    not: bool,
    typed: String,
    /// In small letters.
    wanted: String,
}

pub(crate) struct Search(Vec<Term>);

fn is_quote(c: char) -> bool {
    matches!(c, '"' | '“' | '”' | '„' | '＂')
}

fn is_gap(c: char) -> bool {
    c.is_whitespace() || matches!(c, ',' | '，' | '、')
}

fn small(text: &str) -> String {
    text.to_lowercase()
}

/// A description has line breaks where a reader sees a space.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Search {
    pub fn new(query: &str) -> Search {
        let mut terms = Vec::new();
        let mut rest = query.trim_start_matches(is_gap);
        while !rest.is_empty() {
            let after = rest.trim_start_matches(['-', '－']);
            let not = after.len() < rest.len();
            rest = after;
            let mut place = Place::Any;
            if let Some((name, after)) = rest.split_once([':', '：']) {
                if let Some((_, named)) = PLACES.iter().find(|(known, _)| name.eq_ignore_ascii_case(known)) {
                    (place, rest) = (*named, after);
                }
            }
            let typed;
            if let Some(inside) = rest.strip_prefix(is_quote) {
                // Without a second quote it goes on to the end: it is still being typed.
                (typed, rest) = inside.split_once(is_quote).unwrap_or((inside, ""));
            } else {
                (typed, rest) = rest.split_at(rest.find(is_gap).unwrap_or(rest.len()));
            }
            let typed = one_line(typed);
            if !typed.is_empty() {
                terms.push(Term { place, not, wanted: small(&typed), typed });
            }
            rest = rest.trim_start_matches(is_gap);
        }
        Search(terms)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Descriptions are long, so they are read only for a search that looks there.
    pub fn needs_descriptions(&self) -> bool {
        self.0.iter().any(|t| matches!(t.place, Place::Any | Place::Description))
    }

    /// `source` and `language`: empty if nobody knows them.
    pub fn fits(&self, m: &Manga, description: &str, source: &str, language: &str) -> bool {
        let (i, notes) = (&m.info, one_line(&m.notes));
        let [title, author, artist, genre, notes, source, language] =
            [&i.title, &i.author, &i.artist, &i.genre, &notes, source, language].map(|t| small(t));
        // Made only when the short texts don't decide.
        let mut long = None;
        let mut described = |wanted: &str| long.get_or_insert_with(|| small(&one_line(description))).contains(wanted);
        self.0.iter().all(|t| {
            let wanted = t.wanted.as_str();
            let found = match t.place {
                Place::Any => [&title, &author, &artist, &genre, &notes, &source].iter().any(|text| text.contains(wanted)) || described(wanted),
                Place::Title => title.contains(wanted),
                Place::Author => author.contains(wanted),
                Place::Artist => artist.contains(wanted),
                Place::Genre => genre.contains(wanted),
                Place::Description => described(wanted),
                Place::Notes => notes.contains(wanted),
                Place::Source => source.contains(wanted),
                // "pt" is also "pt-BR", but "s" is not "es".
                Place::Language => language.starts_with(wanted),
            };
            found != t.not
        })
    }

    /// What of it a source could be asked for: sources know neither `-word` nor `genre:`. Perhaps nothing.
    pub fn for_sources(&self) -> String {
        let asked = self.0.iter().filter(|t| !t.not && matches!(t.place, Place::Any | Place::Title | Place::Author | Place::Artist));
        asked.map(|t| t.typed.as_str()).collect::<Vec<_>>().join(" ")
    }
}
