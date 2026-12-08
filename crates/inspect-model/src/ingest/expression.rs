//! Finding the expression `allium plan` names in the text the author wrote.
//!
//! The CLI's `expression` is the author's text most of the time — 143 of the
//! 156 in the recordings are a verbatim slice of the obligation's span — and
//! not always. A constructor call written across lines comes back collapsed
//! onto one (`Loan.created( copy: copy, … )`), and several statements come back
//! joined with `\n` and their indentation dropped. Stipulation 3 says show what
//! the author wrote, so the text is looked for in the file:
//!
//! 1. **whole**, as one verbatim substring of the span;
//! 2. otherwise **line by line**, each reported line matched against the span
//!    with runs of whitespace treated as one space, each found at or after the
//!    end of the one before, so a line the CLI repeats is found twice in order;
//! 3. and if any line cannot be found, **nowhere**: no parts, and the CLI's
//!    words kept for the panel to show as the CLI's. A surface guarantee's
//!    always lands here: its expression is the prose under `@guarantee Name`
//!    and its span is that one line.
//!
//! Every offset is a byte offset into the file (stipulation 4), and every
//! slice is taken with `str::get`, so a span that does not fall on a character
//! boundary finds nothing rather than panicking.

use crate::{
    graph::{ObligationExpression, SourcePart},
    ingest::text,
    span::Span,
};

/// Where `reported` is in `source`, looking only inside `within`.
#[must_use]
pub fn locate(reported: &str, source: &str, within: Option<Span>) -> ObligationExpression {
    let parts = within.and_then(|span| parts(reported, source, span)).unwrap_or_default();
    let one_line = (!parts.is_empty()).then(|| {
        let joined: Vec<&str> = parts.iter().map(|part| part.text.as_str()).collect();
        text::one_line(&joined.join("\n"))
    });
    ObligationExpression { reported: reported.to_owned(), parts, one_line }
}

fn parts(reported: &str, source: &str, within: Span) -> Option<Vec<SourcePart>> {
    let scope = source.get(within.start..within.end)?;
    if let Some(at) = scope.find(reported) {
        let start = within.start + at;
        return Some(vec![part(source, start, start + reported.len())?]);
    }
    let squeezed = Squeezed::of(scope);
    let mut cursor = 0;
    let mut found = Vec::new();
    for line in reported.split('\n') {
        let target: Vec<char> = text::squeeze(line).chars().collect();
        if target.is_empty() {
            continue;
        }
        let (start, end, next) = squeezed.find(&target, cursor)?;
        found.push(part(source, within.start + start, within.start + end)?);
        cursor = next;
    }
    (!found.is_empty()).then_some(found)
}

fn part(source: &str, start: usize, end: usize) -> Option<SourcePart> {
    let text = source.get(start..end)?.to_owned();
    Some(SourcePart { span: Span::new(start, end), text })
}

/// A text with every run of whitespace read as one space, remembering where
/// each character it kept came from.
struct Squeezed {
    /// Each kept character and the byte offset of its first byte.
    chars: Vec<(char, usize)>,
}

impl Squeezed {
    fn of(text: &str) -> Self {
        let mut chars: Vec<(char, usize)> = Vec::with_capacity(text.len());
        for (at, character) in text.char_indices() {
            if character.is_whitespace() {
                if chars.last().is_some_and(|(last, _)| *last == ' ') {
                    continue;
                }
                chars.push((' ', at));
            } else {
                chars.push((character, at));
            }
        }
        Self { chars }
    }

    /// The first occurrence of `target` at or after kept index `from`: its
    /// byte range, and the kept index just past it.
    ///
    /// `target` has no whitespace at either end, so the range begins and ends
    /// on a character the author typed and never takes in the space around it.
    fn find(&self, target: &[char], from: usize) -> Option<(usize, usize, usize)> {
        let last = target.len().checked_sub(1)?;
        let at = (from..self.chars.len()).find(|&start| {
            self.chars.get(start..start + target.len()).is_some_and(|window| {
                window.iter().map(|(character, _)| character).eq(target.iter())
            })
        })?;
        let (_, start) = *self.chars.get(at)?;
        let (end_char, end_at) = *self.chars.get(at + last)?;
        Some((start, end_at + end_char.len_utf8(), at + target.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A span from byte offsets, the way the parser counts.
    fn span_of(source: &str, needle: &str) -> Span {
        let start = source.find(needle).unwrap_or_else(|| panic!("no {needle:?}"));
        Span::new(start, start + needle.len())
    }

    fn texts(expression: &ObligationExpression) -> Vec<&str> {
        expression.parts.iter().map(|part| part.text.as_str()).collect()
    }

    /// Every part is exactly the source at its span, the property stipulation
    /// 3 and 4 together ask for.
    fn assert_sliced(source: &str, expression: &ObligationExpression) {
        for part in &expression.parts {
            assert_eq!(source.get(part.span.start..part.span.end), Some(part.text.as_str()));
        }
    }

    #[test]
    fn a_failure_obligations_expression_is_located_without_its_keyword() {
        let source = "rule R {\n    requires: copy.status = available\n}\n";
        let clause = span_of(source, "requires: copy.status = available");
        let found = locate("copy.status = available", source, Some(clause));
        assert_eq!(texts(&found), ["copy.status = available"]);
        assert_eq!(found.parts[0].span, span_of(source, "copy.status = available"));
        assert_eq!(found.one_line.as_deref(), Some("copy.status = available"));
        assert_eq!(found.reported, "copy.status = available");
    }

    #[test]
    fn a_multi_line_expression_present_verbatim_is_one_part() {
        let body = "for c in Copies:\n        c.status = available";
        let source = format!("invariant I {{\n    {body}\n}}\n");
        let found = locate(body, &source, Some(span_of(&source, body)));
        assert_eq!(texts(&found), [body], "one part, not one per line");
        assert_eq!(found.one_line.as_deref(), Some("for c in Copies: c.status = available"));
    }

    #[test]
    fn a_collapsed_multi_line_expression_is_found_across_lines() {
        let written = "Loan.created(\n        copy: copy,\n        status: open\n    )";
        let source = format!("rule R {{\n    ensures: {written}\n}}\n");
        let clause = span_of(&source, &format!("ensures: {written}"));
        let found = locate("Loan.created( copy: copy, status: open )", &source, Some(clause));
        assert_eq!(texts(&found), [written], "the newlines and indentation are the author's");
        assert_eq!(found.parts[0].span, span_of(&source, written));
        assert_eq!(found.one_line.as_deref(), Some("Loan.created( copy: copy, status: open )"));
        assert_sliced(&source, &found);
    }

    #[test]
    fn rejoined_statements_are_found_one_part_each() {
        let source = "rule R {\n    ensures:\n        let review = Review.created(body: body)\n        \
                      Comment.created(body: \"first\")\n        Comment.created(body: \"second\")\n}\n";
        let clause = Span::new(source.find("ensures").unwrap_or(0), source.len() - 2);
        let found = locate(
            "Comment.created(body: \"first\")\nComment.created(body: \"second\")",
            source,
            Some(clause),
        );
        assert_eq!(
            texts(&found),
            ["Comment.created(body: \"first\")", "Comment.created(body: \"second\")"],
            "the `let` line between is not the CLI's and is not shown"
        );
        assert_eq!(
            found.one_line.as_deref(),
            Some("Comment.created(body: \"first\") Comment.created(body: \"second\")")
        );
        assert_sliced(source, &found);
    }

    #[test]
    fn a_line_the_cli_repeats_is_found_twice_in_order() {
        let source = "    ensures:\n        Issue.created(n: 1)\n        Issue.created(n: 1)\n";
        let found = locate(
            "Issue.created(n: 1)\nIssue.created(n: 1)",
            source,
            Some(Span::new(0, source.len())),
        );
        assert_eq!(found.parts.len(), 2);
        assert!(found.parts[0].span.end <= found.parts[1].span.start, "{found:?}");
        assert_sliced(source, &found);
    }

    #[test]
    fn an_expression_the_source_does_not_contain_keeps_no_parts_and_keeps_the_cli_text() {
        let source = "rule R {\n    requires: a = b\n}\n";
        let clause = span_of(source, "requires: a = b");
        for reported in ["c = d", "a = b\nc = d"] {
            let found = locate(reported, source, Some(clause));
            assert!(found.parts.is_empty(), "{reported:?}: {found:?}");
            assert_eq!(found.one_line, None);
            assert_eq!(found.reported, reported);
        }
    }

    #[test]
    fn nothing_is_looked_for_outside_the_span() {
        let source = "requires: a = b\nrequires: c = d\n";
        let found = locate("a = b", source, Some(span_of(source, "requires: c = d")));
        assert!(found.parts.is_empty(), "found outside its span: {found:?}");
        let collapsed = locate("x( y )", "x(\n y\n)", Some(Span::new(0, 3)));
        assert!(collapsed.parts.is_empty(), "the per-line path is held to the span too");
    }

    #[test]
    fn no_span_or_a_span_off_the_text_finds_nothing() {
        let source = "requires: a = b";
        assert!(locate("a = b", source, None).parts.is_empty());
        assert!(locate("a = b", source, Some(Span::new(0, 400))).parts.is_empty());
        let dash = "— a = b";
        assert!(locate("a = b", dash, Some(Span::new(1, dash.len()))).parts.is_empty());
    }

    #[test]
    fn blank_reported_lines_are_skipped_and_an_all_blank_one_finds_nothing() {
        let source = "    ensures:\n        A.created()\n        B.created()\n";
        let whole = Some(Span::new(0, source.len()));
        let found = locate("A.created()\n\n  \nB.created()", source, whole);
        assert_eq!(texts(&found), ["A.created()", "B.created()"]);
        let blank = locate("\n  \n", source, whole);
        assert!(blank.parts.is_empty());
        assert_eq!(blank.one_line, None);
    }

    #[test]
    fn non_ascii_inside_the_clause_before_the_expression_does_not_shift_the_part() {
        // An em-dash in a comment and a non-ASCII string literal, both inside
        // the clause and before the expression: a char count or a UTF-16 count
        // would put the part a few bytes early.
        let exact = "rule R {\n    requires: -- naïve — check\n        name = \"Zoë\" and copy.status = available\n}\n";
        let clause = Span::new(exact.find("requires").unwrap_or(0), exact.len() - 2);
        let found = locate("copy.status = available", exact, Some(clause));
        let at = exact.find("copy.status").unwrap_or(0);
        assert_eq!(found.parts[0].span, Span::new(at, at + "copy.status = available".len()));
        assert_sliced(exact, &found);

        let lines = "rule R {\n    ensures: -- naïve — check\n        Tag.created(\n            label: \"Zoë\",\n            seen: false\n        )\n}\n";
        let clause = Span::new(lines.find("ensures").unwrap_or(0), lines.len() - 2);
        let found = locate("Tag.created( label: \"Zoë\", seen: false )", lines, Some(clause));
        let start = lines.find("Tag.created").unwrap_or(0);
        let end = lines.rfind(')').unwrap_or(0) + 1;
        assert_eq!(found.parts.len(), 1, "{found:?}");
        assert_eq!(found.parts[0].span, Span::new(start, end));
        assert_sliced(lines, &found);
        assert_eq!(found.one_line.as_deref(), Some("Tag.created( label: \"Zoë\", seen: false )"));
    }

    #[test]
    fn a_comment_inside_a_collapsed_call_is_not_matched_through() {
        // The CLI drops the comment; matching through it would need a guess at
        // what a comment is inside a string, so it is reported unlocated.
        let source = "ensures: A.created(\n    x: 1, -- why\n    y: 2\n)";
        let found = locate("A.created( x: 1, y: 2 )", source, Some(Span::new(0, source.len())));
        assert!(found.parts.is_empty(), "{found:?}");
    }
}
