//! What the parser upstream actually does, recorded rather than believed.
//!
//! Stipulation 5 says a library is preferred because an upstream shape change
//! becomes a compile error. That covers shapes. It does not cover a shape that
//! is *wrong* — the types still line up, and this crate reports the tree it was
//! handed, faithfully and uselessly.
//!
//! So a workaround for an upstream defect gets a test that asserts the defect
//! is still there. The day it is fixed, this fails, and the workaround it
//! guards becomes dead code loudly instead of quietly.
//!
//! ## A defect, fixed
//!
//! `allium-parser` 3.5.3 through 3.6.1 read the module separator in
//! `exists membership/Membership{group: g}` as *division* — an `Exists` over
//! the module name, divided by a bare `JoinLookup`. A recovery in the evaluator
//! rebuilt the lookup from that shape, and a test here asserted the misparse
//! was still there.
//!
//! 3.7.2 parses it as an `Exists` over a `JoinLookup` whose entity is a
//! `QualifiedName`, the recovery was deleted, and the test below now pins the
//! fixed shape instead: the evaluator reads that shape and no other, so a
//! regression upstream would otherwise reach a reader as "nothing is bound to `membership`".

#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

use allium_parser::ast::{BlockItemKind, Decl, Expr};

/// The smallest spec that shows it.
const SOURCE: &str = "\
-- allium: 3
use \"./other.allium\" as other

entity Thing {
    owner: other/Person
    status: draft | live
}

rule Qualified {
    when: SomebodyActs(person)
    requires: exists other/Person{name: person}
    ensures: ThingHappened(person: person)
}

rule Bare {
    when: SomebodyElseActs(person)
    requires: exists Thing{owner: person}
    ensures: ThingHappened(person: person)
}
";

/// The `requires` expression of the named rule.
fn requires(rule: &str) -> Expr {
    let module = allium_parser::parse(SOURCE).module;

    for declaration in &module.declarations {
        let Decl::Block(block) = declaration else { continue };
        if block.name.as_ref().is_none_or(|name| name.name != rule) {
            continue;
        }
        for item in &block.items {
            if let BlockItemKind::Clause { keyword, value } = &item.kind
                && keyword == "requires"
            {
                return value.clone();
            }
        }
    }
    panic!("no `requires` on rule `{rule}`");
}

/// What used to be the bug: the qualified name is the lookup's entity.
#[test]
fn a_qualified_join_lookup_parses_as_an_exists_over_the_lookup() {
    let expr = requires("Qualified");

    let Expr::Exists { operand, .. } = &expr else {
        panic!("expected an `exists`, got {expr:?}");
    };
    let Expr::JoinLookup { entity, .. } = operand.as_ref() else {
        panic!("expected a join lookup under the `exists`, got {operand:?}");
    };
    let Expr::QualifiedName(name) = entity.as_ref() else {
        panic!("expected a qualified entity, got {entity:?}");
    };
    assert_eq!(name.qualifier.as_deref(), Some("other"));
    assert_eq!(name.name, "Person");
}

/// The unqualified form, which always parsed this way.
#[test]
fn an_unqualified_join_lookup_parses_correctly() {
    let expr = requires("Bare");
    let Expr::Exists { operand, .. } = &expr else { panic!("expected an `exists`, got {expr:?}") };
    assert!(matches!(operand.as_ref(), Expr::JoinLookup { .. }), "operand is {operand:?}");
}

/// And the same qualified name in type position, which always worked.
#[test]
fn a_qualified_name_in_type_position_parses_correctly() {
    let printed = format!("{:?}", allium_parser::parse(SOURCE).module);

    assert!(
        printed.contains("QualifiedName"),
        "`owner: other/Person` no longer produces a QualifiedName"
    );
}
