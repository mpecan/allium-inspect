//! Case-insensitive matching that still cuts the author's text in the right
//! place.
//!
//! Lowercasing changes byte length: `İ` is two bytes and its lowercase, `i̇`,
//! is three; `ẞ` is three and `ß` two. An offset found in lowercased text is
//! therefore not an offset into the original, and slicing the original with
//! it lands a character off — or mid-character, where `&text[a..b]` panics
//! (stipulation 4, one layer in). So matching happens in a folded copy, and
//! the original is cut through a map from each folded byte back to the start
//! of the character it came from, and only ever through `str::get`.
//!
//! Folding is character by character, query and text alike. `str::to_lowercase`
//! treats a final `Σ` differently from one mid-word, so folding the query one
//! way and the text the other would make `ΟΔΟΣ` fail to find itself.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How many characters of context an excerpt keeps either side of a match.
pub const CONTEXT: usize = 40;

/// `text` lowercased one character at a time.
#[must_use]
pub fn fold(text: &str) -> String {
    text.chars().flat_map(char::to_lowercase).collect()
}

/// `text` folded, and for each byte of the result, the byte offset in `text`
/// of the character that produced it.
fn fold_mapped(text: &str) -> (String, Vec<usize>) {
    let mut folded = String::with_capacity(text.len());
    let mut origin = Vec::with_capacity(text.len());
    for (at, character) in text.char_indices() {
        for lower in character.to_lowercase() {
            folded.push(lower);
            origin.extend(std::iter::repeat_n(at, lower.len_utf8()));
        }
    }
    (folded, origin)
}

/// A match and the author's text around it, cut on character boundaries.
///
/// Three strings rather than one string and two offsets: an offset sent to the
/// browser would be a byte count read as a UTF-16 index, which is the drift
/// stipulation 4 exists to prevent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../ui/src/lib/api/")]
pub struct Excerpt {
    /// Up to forty characters before the match.
    pub before: String,
    /// The matched text, as the author wrote it — capitals and all.
    pub hit: String,
    /// Up to forty characters after the match.
    pub after: String,
    /// Whether `before` stops short of the start of the text.
    pub clipped_before: bool,
    /// Whether `after` stops short of the end of the text.
    pub clipped_after: bool,
}

/// The first occurrence of the folded `term` in `text`, with its context.
///
/// `None` when `term` is empty or does not occur. Never panics on any text:
/// every slice is taken through `str::get`, and an offset that would not be a
/// boundary yields `None` rather than a wrong cut.
#[must_use]
pub fn excerpt(text: &str, term: &str) -> Option<Excerpt> {
    if term.is_empty() {
        return None;
    }
    let (folded, origin) = fold_mapped(text);
    let at = folded.find(term)?;
    let start = *origin.get(at)?;
    // The last folded byte of the match came from some character of `text`;
    // the match ends where that character does.
    let last = *origin.get(at + term.len() - 1)?;
    let end = last + text.get(last..)?.chars().next()?.len_utf8();

    let from = text.get(..start)?.char_indices().rev().nth(CONTEXT - 1).map_or(0, |(i, _)| i);
    let after = text.get(end..)?;
    let to = end + after.char_indices().nth(CONTEXT).map_or(after.len(), |(i, _)| i);

    Some(Excerpt {
        before: text.get(from..start)?.to_owned(),
        hit: text.get(start..end)?.to_owned(),
        after: text.get(end..to)?.to_owned(),
        clipped_before: from > 0,
        clipped_after: to < text.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folding_is_per_character_so_a_final_sigma_finds_itself() {
        // `to_lowercase` would make this `οδος`, and a text folded per
        // character would hold `οδοσ`: the word would not find itself.
        assert_eq!(fold("ΟΔΟΣ"), "οδοσ");
        assert!(excerpt("Η ΟΔΟΣ", &fold("ΟΔΟΣ")).is_some());
        assert_eq!(fold("Copy"), "copy");
    }

    #[test]
    fn a_short_text_is_returned_whole_and_unclipped() {
        let found = excerpt("Overdue loans are chased", "loans").expect("found");
        assert_eq!(found.before, "Overdue ");
        assert_eq!(found.hit, "loans");
        assert_eq!(found.after, " are chased");
        assert!(!found.clipped_before);
        assert!(!found.clipped_after);
    }

    #[test]
    fn the_hit_keeps_the_authors_capitals() {
        let found = excerpt("Overdue loans", "overdue").expect("found");
        assert_eq!(found.hit, "Overdue");
        assert_eq!(found.before, "");
    }

    #[test]
    fn an_excerpt_after_a_dotted_capital_i_is_cut_in_the_authors_text() {
        // `İ` folds to three bytes from two, `ẞ` to two from three: an offset
        // read off the folded copy is off by one either way.
        for text in ["İİİ overdue loans", "ẞẞẞ overdue loans", "İẞ—İ overdue loans"]
        {
            let found = excerpt(text, "overdue").expect("found");
            assert_eq!(found.hit, "overdue", "{text}");
            assert_eq!(format!("{}{}{}", found.before, found.hit, found.after), text);
        }
    }

    #[test]
    fn a_match_inside_an_expanded_character_takes_the_whole_character() {
        // `İ` folds to `i` and a combining dot; searching `i` matches the first
        // byte of that, and the author's character is the whole `İ`.
        let found = excerpt("xİy", "i").expect("found");
        assert_eq!(found.hit, "İ");
        assert_eq!(found.before, "x");
        assert_eq!(found.after, "y");
    }

    #[test]
    fn context_is_counted_in_characters_and_clipped_either_side() {
        let left = "é".repeat(CONTEXT + 5);
        let right = "ü".repeat(CONTEXT + 5);
        let text = format!("{left}hit{right}");
        let found = excerpt(&text, "hit").expect("found");
        assert_eq!(found.before.chars().count(), CONTEXT);
        assert_eq!(found.after.chars().count(), CONTEXT);
        assert!(found.clipped_before);
        assert!(found.clipped_after);

        let exact = format!("{}hit{}", "é".repeat(CONTEXT), "ü".repeat(CONTEXT));
        let found = excerpt(&exact, "hit").expect("found");
        assert_eq!(found.before.chars().count(), CONTEXT);
        assert_eq!(found.after.chars().count(), CONTEXT);
        assert!(!found.clipped_before, "exactly the context is not clipped");
        assert!(!found.clipped_after, "exactly the context is not clipped");
    }

    #[test]
    fn one_character_past_the_context_is_clipped() {
        let text = format!("{}hit{}", "a".repeat(CONTEXT + 1), "b".repeat(CONTEXT + 1));
        let found = excerpt(&text, "hit").expect("found");
        assert!(found.clipped_before);
        assert!(found.clipped_after);
        assert_eq!(found.before, "a".repeat(CONTEXT));
    }

    #[test]
    fn nothing_is_found_for_an_absent_or_empty_term() {
        assert_eq!(excerpt("Overdue", "loan"), None);
        assert_eq!(excerpt("Overdue", ""), None);
    }

    #[test]
    fn the_first_occurrence_is_the_one_shown() {
        let found = excerpt("a loan, then another loan", "loan").expect("found");
        assert_eq!(found.before, "a ");
    }
}
