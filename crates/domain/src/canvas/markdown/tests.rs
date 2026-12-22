use super::*;
use proptest::prelude::*;

fn text(text: &str) -> Inline {
    Inline::Text(text.into())
}

fn paragraph(content: &str) -> Block {
    Block::Paragraph(vec![text(content)])
}

fn link(target: &str, content: &str) -> Inline {
    Inline::Link {
        target: target.into(),
        content: vec![text(content)],
    }
}

fn item(content: Vec<Block>) -> ListItem {
    ListItem {
        task: None,
        content,
    }
}

fn bullets(items: Vec<ListItem>) -> Block {
    Block::List { start: None, items }
}

/// The content of a note made of a single paragraph.
fn inlines(source: &str) -> Vec<Inline> {
    match parse(source).as_slice() {
        [Block::Paragraph(content)] => content.clone(),
        other => panic!("{source:?} is not a paragraph: {other:?}"),
    }
}

/// Every task as its line and state, from top to bottom.
fn tasks(blocks: &[Block]) -> Vec<(usize, bool)> {
    let mut found = Vec::new();
    for block in blocks {
        match block {
            Block::Quote(content) => found.extend(tasks(content)),
            Block::List { items, .. } => {
                for item in items {
                    found.extend(item.task.map(|task| (task.line, task.done)));
                    found.extend(tasks(&item.content));
                }
            }
            _ => {}
        }
    }
    found
}

#[test]
fn headings_go_from_one_to_six() {
    let heading = |source: &str| match parse(source).remove(0) {
        Block::Heading { level, content } => Some((level, content)),
        _ => None,
    };
    assert_eq!(heading("# One"), Some((1, vec![text("One")])));
    assert_eq!(heading("###### Six ###"), Some((6, vec![text("Six")])));
    assert_eq!(heading("## About C#"), Some((2, vec![text("About C#")])));
    assert_eq!(heading("#"), Some((1, vec![])));
    assert_eq!(heading("####### Seven"), None);
    assert_eq!(heading("#tag"), None);
}

#[test]
fn paragraphs_are_separated_by_blank_lines_and_keep_their_line_breaks() {
    assert_eq!(
        parse("one\r\ntwo\n \nthree\n"),
        [
            Block::Paragraph(vec![text("one"), Inline::Break, text("two")]),
            paragraph("three")
        ]
    );
    assert_eq!(parse(" \n\n"), []);
}

#[test]
fn a_rule_is_three_marks_or_more() {
    for source in ["---", "* * *", "______"] {
        assert_eq!(parse(source), [Block::Rule], "{source}");
    }
    assert_eq!(parse("--"), [paragraph("--")]);
}

#[test]
fn fenced_code_is_left_as_written() {
    assert_eq!(
        parse("```rust\nfn a() {\n\n    *b* }\n```\nafter"),
        [
            Block::Code {
                language: Some("rust".into()),
                text: "fn a() {\n\n    *b* }".into()
            },
            paragraph("after")
        ]
    );
}

#[test]
fn a_fence_that_is_never_closed_goes_to_the_end() {
    let code = |text: &str| Block::Code {
        language: None,
        text: text.into(),
    };
    assert_eq!(parse("~~~\n```\n# a"), [code("```\n# a")]);
    assert_eq!(
        parse("~~~ `\n# a\n~~~").len(),
        1,
        "backquotes are for backquotes"
    );
    assert_eq!(parse("```"), [code("")]);
}

#[test]
fn quotes_hold_blocks_and_other_quotes() {
    assert_eq!(
        parse("> # Title\n>> deep\n> \n> - a\nafter"),
        [
            Block::Quote(vec![
                Block::Heading {
                    level: 1,
                    content: vec![text("Title")]
                },
                Block::Quote(vec![paragraph("deep")]),
                bullets(vec![item(vec![paragraph("a")])]),
            ]),
            paragraph("after"),
        ]
    );
}

#[test]
fn lists_nest_by_indentation() {
    let expected = bullets(vec![
        item(vec![
            paragraph("a"),
            bullets(vec![item(vec![paragraph("b")]), item(vec![paragraph("c")])]),
        ]),
        item(vec![paragraph("d")]),
    ]);
    for source in ["- a\n  - b\n  - c\n- d", "- a\n\t- b\n\t- c\n\n- d"] {
        assert_eq!(parse(source), std::slice::from_ref(&expected), "{source}");
    }
}

#[test]
fn a_numbered_list_starts_where_it_says() {
    assert_eq!(
        parse("3. three\n4. four\n  - inside"),
        [Block::List {
            start: Some(3),
            items: vec![
                item(vec![paragraph("three")]),
                item(vec![
                    paragraph("four"),
                    bullets(vec![item(vec![paragraph("inside")])])
                ]),
            ]
        }]
    );
}

#[test]
fn an_item_keeps_the_paragraphs_aligned_with_it() {
    assert_eq!(
        parse("- a\n\n  still a\n\nafter"),
        [
            bullets(vec![item(vec![paragraph("a"), paragraph("still a")])]),
            paragraph("after")
        ]
    );
}

#[test]
fn another_bullet_starts_another_list() {
    let one = |content| bullets(vec![item(vec![paragraph(content)])]);
    assert_eq!(parse("- a\n+ b"), [one("a"), one("b")]);
}

#[test]
fn a_year_at_the_start_of_a_line_is_not_a_list() {
    assert_eq!(
        inlines("It was in\n2024. A good year"),
        [text("It was in"), Inline::Break, text("2024. A good year")]
    );
}

#[test]
fn tasks_know_their_line_and_state() {
    let source = "- [ ] a\n  - [x] b\n- [X]\n\n> 1. [ ] c\n- [y] d\n- [ ]e";
    assert_eq!(
        tasks(&parse(source)),
        [(0, false), (1, true), (2, true), (4, false)]
    );
}

#[test]
fn a_line_has_at_most_one_task() {
    assert_eq!(tasks(&parse("- [ ] - [ ] twice")), [(0, false)]);
}

#[test]
fn emphasis_can_be_combined() {
    let bold = |content| Inline::Strong(vec![text(content)]);
    let italic = |content| Inline::Emphasis(vec![text(content)]);
    assert_eq!(
        inlines("a *b* __c__ d"),
        [text("a "), italic("b"), text(" "), bold("c"), text(" d")]
    );
    assert_eq!(inlines("***a***"), [Inline::Emphasis(vec![bold("a")])]);
    assert_eq!(
        inlines("**a *b***"),
        [Inline::Strong(vec![text("a "), italic("b")])]
    );
}

#[test]
fn marks_that_do_not_match_are_text() {
    for source in [
        "2 * 3 * 4",
        "*a",
        "a**",
        "snake_case_name",
        "** a **",
        "[a",
        "a]",
        "[a](",
        "[a] (b)",
        "[a](b c)",
        "`a",
        "a < b",
        "`` ` ```",
        "why http",
        "http://",
    ] {
        assert_eq!(inlines(source), [text(source)]);
    }
    assert_eq!(
        inlines("*a **b*"),
        [text("*a *"), Inline::Emphasis(vec![text("b")])],
        "the nearest opening mark is closed first"
    );
}

#[test]
fn a_backslash_takes_the_meaning_of_a_mark_away() {
    assert_eq!(inlines(r"\*a\* \[b\] c\d"), [text(r"*a* [b] c\d")]);
}

#[test]
fn code_hides_every_other_mark() {
    let code = |content: &str| Inline::Code(content.into());
    assert_eq!(inlines("`*a* [b](c)`"), [code("*a* [b](c)")]);
    assert_eq!(inlines("`` a`b ``"), [code("a`b")]);
    assert_eq!(
        inlines("*a `b*`"),
        [text("*a "), code("b*")],
        "code binds tighter"
    );
}

#[test]
fn links_have_a_target_and_a_text() {
    assert_eq!(
        inlines("[a](https://a.example/x_(y)) b"),
        [link("https://a.example/x_(y)", "a"), text(" b")]
    );
    assert_eq!(inlines("[a](/b \"A title\")"), [link("/b", "a")]);
    assert_eq!(
        inlines("[**a**](b)"),
        [Inline::Link {
            target: "b".into(),
            content: vec![Inline::Strong(vec![text("a")])]
        }]
    );
    assert_eq!(
        inlines("[a [b](c)](d)"),
        [text("[a "), link("c", "b"), text("](d)")],
        "links do not nest"
    );
}

#[test]
fn bare_addresses_become_links_without_the_punctuation_around() {
    let address = "https://a.example/b?c=d_e";
    let itself = || link(address, address);
    assert_eq!(
        inlines(&format!("see {address}.")),
        [text("see "), itself(), text(".")]
    );
    assert_eq!(
        inlines(&format!("({address})")),
        [text("("), itself(), text(")")]
    );
    let disambiguated = "https://a.example/sun_(star)";
    assert_eq!(
        inlines(&format!("({disambiguated})")),
        [text("("), link(disambiguated, disambiguated), text(")")]
    );
    assert_eq!(inlines(&format!("<{address}>")), [itself()]);
    assert_eq!(inlines(&format!("[{address}](b)")), [link("b", address)]);
}

#[test]
fn the_text_of_a_block_has_no_marks() {
    let source = "- *a* `b`\n  > [c](d)\n- e";
    assert_eq!(parse(source)[0].plain_text(), "a b\nc\ne");
}

#[test]
fn extreme_nesting_is_read_without_harm() {
    let length = 50_000;
    for pattern in [
        "> ", "- ", "*a ", "_", "[", "**a", "](", "`a``", "<http://", "* ",
    ] {
        let source = pattern.repeat(length / pattern.len());
        assert!(!parse(&source).is_empty(), "{pattern}");
    }
}

proptest! {
    #[test]
    fn any_text_can_be_read(source in "\\PC{0,80}") {
        parse(&source);
    }

    #[test]
    fn any_mix_of_marks_can_be_read(
        pieces in prop::collection::vec(
            prop::sample::select(vec![
                "*", "**", "_", "`", "``", "[", "]", "(", ")", "](b)", "\\", "<", ">", "#", "-",
                "1.", "[ ]", "[x]", "```", "~~~", " ", "  ", "\t", "\n", "\r\n", "é", "a", "http://a",
            ]),
            0..60,
        ),
    ) {
        let source = pieces.concat();
        let blocks = parse(&source);
        for (line, done) in tasks(&blocks) {
            let toggled = with_task_toggled(&source, line);
            prop_assert!(toggled.is_some());
            let after = tasks(&parse(&toggled.unwrap_or_default()));
            prop_assert!(after.contains(&(line, !done)), "{source:?}: {after:?}");
        }
    }

    #[test]
    fn plain_words_are_never_lost(words in prop::collection::vec("[a-z]{1,8}", 1..20)) {
        let source = words.join(" ");
        prop_assert_eq!(parse(&source), [paragraph(&source)]);
    }
}
