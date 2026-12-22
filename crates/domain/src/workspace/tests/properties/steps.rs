//! Random things a user may do.

use crate::workspace::{MAX_PANES, SplitSide};
use proptest::prelude::*;
use proptest::sample::Index;

/// Something the user does. An [`Index`] picks one of the things that exist at that point.
#[derive(Clone, Debug)]
pub(super) enum Step {
    Insert(Place),
    Arrange(Arrangement),
    PutAway(Disposal),
    Manage(Management),
}

/// A list picked among those that exist, and a position in it.
#[derive(Clone, Debug)]
pub(super) struct Place {
    pub(super) list: Index,
    pub(super) index: usize,
}

/// Steps after which the very same tabs are in the sidebar.
#[derive(Clone, Debug)]
pub(super) enum Arrangement {
    Move(Index, Place),
    TogglePin(Index),
    ToggleFavorite(Index),
    CreateFolder(Place),
    Wrap(Vec<Index>),
    Unwrap(Index),
    Split(Index, Index, SplitSide),
    AddPane(Index, Index, usize),
    RemovePane(Index),
    Separate(Index),
    Resize(Index, usize, f32),
    SetRatios(Index, Vec<f32>),
    MovePane(Index, usize),
    SwapPanes(Index, Index),
    Collapse(Index, bool),
    Navigate(Index),
    ResetHome(Index),
}

#[derive(Clone, Debug)]
pub(super) enum Disposal {
    Close(Index),
    Archive(Index),
    Remove(Index),
    CloseOthers(Index),
    CloseBelow(Index),
    Clear(Option<Index>),
    Expire(Index, i64),
    DeleteFolder(Index),
    Restore(Index),
    Reopen,
    Forget(Index),
}

#[derive(Clone, Debug)]
pub(super) enum Management {
    Duplicate(Index),
    CreateSpace(Index),
    DeleteSpace(Index),
    MoveSpace(Index, usize),
    ChangeProfile(Index, Index),
    CreateProfile,
    DeleteProfile(Index),
    Follow(Index, bool),
    Refresh(Index, Vec<u8>),
}

pub(super) fn index() -> impl Strategy<Value = Index> {
    any::<Index>()
}

fn place() -> impl Strategy<Value = Place> {
    (index(), 0..6_usize).prop_map(|(list, index)| Place { list, index })
}

fn side() -> impl Strategy<Value = SplitSide> {
    prop_oneof![
        Just(SplitSide::Left),
        Just(SplitSide::Right),
        Just(SplitSide::Top),
        Just(SplitSide::Bottom),
    ]
}

fn arrangement() -> impl Strategy<Value = Arrangement> {
    use Arrangement as A;
    prop_oneof![
        4 => (index(), place()).prop_map(|(item, to)| A::Move(item, to)),
        1 => index().prop_map(A::TogglePin),
        1 => index().prop_map(A::ToggleFavorite),
        1 => place().prop_map(A::CreateFolder),
        2 => prop::collection::vec(index(), 0..4).prop_map(A::Wrap),
        1 => index().prop_map(A::Unwrap),
        3 => (index(), index(), side()).prop_map(|(a, b, side)| A::Split(a, b, side)),
        2 => (index(), index(), 0..5_usize).prop_map(|(split, tab, at)| A::AddPane(split, tab, at)),
        1 => index().prop_map(A::RemovePane),
        1 => index().prop_map(A::Separate),
        1 => (index(), 0..4_usize, any::<f32>()).prop_map(|(split, at, to)| A::Resize(split, at, to)),
        1 => (index(), 0..4_usize, 0.0..1.0_f32).prop_map(|(split, at, to)| A::Resize(split, at, to)),
        1 => (index(), prop::collection::vec(0.0..1.0_f32, MAX_PANES))
            .prop_map(|(split, ratios)| A::SetRatios(split, ratios)),
        1 => (index(), 0..5_usize).prop_map(|(tab, at)| A::MovePane(tab, at)),
        1 => (index(), index()).prop_map(|(a, b)| A::SwapPanes(a, b)),
        1 => (index(), any::<bool>()).prop_map(|(folder, on)| A::Collapse(folder, on)),
        1 => index().prop_map(A::Navigate),
        1 => index().prop_map(A::ResetHome),
    ]
}

fn disposal() -> impl Strategy<Value = Disposal> {
    use Disposal as D;
    prop_oneof![
        2 => index().prop_map(D::Close),
        1 => index().prop_map(D::Archive),
        1 => index().prop_map(D::Remove),
        1 => index().prop_map(D::CloseOthers),
        1 => index().prop_map(D::CloseBelow),
        1 => prop::option::of(index()).prop_map(D::Clear),
        1 => (index(), 0..40_i64).prop_map(|(spared, hours)| D::Expire(spared, hours)),
        1 => index().prop_map(D::DeleteFolder),
        3 => index().prop_map(D::Restore),
        2 => Just(D::Reopen),
        1 => index().prop_map(D::Forget),
    ]
}

fn management() -> impl Strategy<Value = Management> {
    use Management as M;
    prop_oneof![
        index().prop_map(M::Duplicate),
        index().prop_map(M::CreateSpace),
        index().prop_map(M::DeleteSpace),
        (index(), 0..4_usize).prop_map(|(space, at)| M::MoveSpace(space, at)),
        (index(), index()).prop_map(|(space, profile)| M::ChangeProfile(space, profile)),
        Just(M::CreateProfile),
        index().prop_map(M::DeleteProfile),
        (index(), any::<bool>()).prop_map(|(folder, on)| M::Follow(folder, on)),
        (index(), prop::collection::vec(0..6_u8, 0..5))
            .prop_map(|(folder, entries)| M::Refresh(folder, entries)),
    ]
}

pub(super) fn steps() -> impl Strategy<Value = Vec<Step>> {
    let step = prop_oneof![
        2 => place().prop_map(Step::Insert),
        8 => arrangement().prop_map(Step::Arrange),
        3 => disposal().prop_map(Step::PutAway),
        2 => management().prop_map(Step::Manage),
    ];
    prop::collection::vec(step, 1..60)
}
