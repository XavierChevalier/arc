use crate::support::RED;
use solstice_ui::prelude::*;
use solstice_ui::testing::{Harness, key};

fn rows(ids: &[u64]) -> Element<()> {
    let rows = ids.iter().map(|id| {
        row()
            .key(("row", *id))
            .label(format!("Row {id}"))
            .height(20.0)
            .focusable()
    });
    column().children(rows)
}

fn list(ids: Vec<u64>) -> Harness<Vec<u64>, ()> {
    Harness::new(ids, |ids: &Vec<u64>| rows(ids))
}

#[test]
fn focus_follows_a_row_that_moves() {
    let mut screen = list(vec![1, 2, 3]);
    screen.click("Row 1");
    screen.set(|ids| ids.rotate_left(1));
    assert!(screen.is_focused("Row 1"));
    assert!((screen.bounds("Row 1").y - 40.0).abs() < 0.01);
}

#[test]
fn the_same_key_under_two_parents_is_two_elements() {
    let screen = Harness::<_, ()>::of(|| {
        let list = |name: &'static str| column().key(name).child(row().key("first").height(10.0));
        column().child(list("a")).child(list("b"))
    });
    let found = screen.find_all(key("first"));
    assert_eq!(found.len(), 2);
    assert_ne!(found[0].id, found[1].id);
    assert!(screen.exists(key("first").within(key("b"))));
}

#[test]
fn a_named_sibling_does_not_shift_the_identity_of_the_others() {
    let mut screen = Harness::new(false, |banner: &bool| {
        let banner = banner.then(|| row().key("banner").height(10.0));
        column::<()>()
            .children(banner)
            .child(row().label("Field").height(20.0).focusable())
    });
    let before = screen.find("Field").id;
    screen.set(|banner| *banner = true);
    assert_eq!(screen.find("Field").id, before);
}

#[test]
fn a_key_used_twice_is_reported_and_harmless() {
    let mut screen = list(vec![1, 1, 2]);
    assert_eq!(screen.ui().duplicate_keys(), ["row:1"]);
    let ids: Vec<_> = screen.find_all("Row 1").iter().map(|row| row.id).collect();
    assert_ne!(ids[0], ids[1]);
}

#[test]
fn identities_do_not_depend_on_the_run() {
    let id = || list(vec![1, 2]).find("Row 2").id;
    assert_eq!(id(), id());
}

#[test]
fn children_can_be_optional_or_conditional() {
    let screen = Harness::<_, ()>::of(|| {
        column()
            .child("plain words")
            .children(Some(text("yes")))
            .children(None::<Element<()>>)
            .when(true, |parent| parent.child(text("always")))
            .when(false, |parent| parent.child(text("never")))
            .when_some(Some(3), |parent, count| {
                parent.child(text(format!("{count}")))
            })
            .fill(RED)
    });
    assert_eq!(
        screen.dump(),
        "Label \"plain words\"\nLabel \"yes\"\nLabel \"always\"\nLabel \"3\"\n"
    );
}
