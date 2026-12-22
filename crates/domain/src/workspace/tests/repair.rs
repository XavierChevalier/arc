use super::*;
use proptest::prelude::*;
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn load(file: &Value) -> Workspace {
    let workspace: Workspace = serde_json::from_str(&file.to_string()).unwrap();
    assert_eq!(workspace.violations(), []);
    workspace
}

fn tab(id: u64) -> Value {
    json!({
        "id": id, "url": format!("https://site{id}.test/"), "title": "", "custom_title": null,
        "favicon": null, "home_url": null, "created_at": 0, "last_active_at": 0
    })
}

fn folder(id: u64, children: &Value) -> Value {
    json!({
        "id": id, "name": "Folder", "icon": null, "collapsed": false, "children": children,
        "feed": null
    })
}

fn split(id: u64, panes: &Value, ratios: &Value) -> Value {
    json!({ "id": id, "axis": "row", "panes": panes, "ratios": ratios, "custom_title": null })
}

fn profile(id: u64, favorites: &Value) -> Value {
    json!({ "id": id, "name": "Me", "favorites": favorites, "archive_after": "one-day" })
}

fn space(id: u64, profile: u64, pinned: &Value, today: &Value) -> Value {
    json!({
        "id": id, "name": "Home", "icon": "sun", "profile": profile, "pinned": pinned,
        "today": today,
        "theme": {
            "colors": ["#112233"], "angle": 0.0, "intensity": 0.5, "grain": 0.0,
            "appearance": "auto"
        }
    })
}

fn archived(id: u64, at: i64) -> Value {
    json!({ "tab": tab(id), "space": 1, "archived_at": at, "reason": "closed" })
}

/// A file with one profile (1) and one space (2).
fn file(pinned: &Value, today: &Value, tabs: &[u64]) -> Value {
    json!({
        "profiles": [profile(1, &json!([]))],
        "spaces": [space(2, 1, pinned, today)],
        "tabs": tabs.iter().map(|id| tab(*id)).collect::<Vec<_>>(),
    })
}

#[test]
fn an_empty_file_gives_an_unnamed_profile_and_space() {
    let workspace = load(&json!({}));
    assert_eq!(workspace.profiles().len(), 1);
    assert_eq!(workspace.spaces().len(), 1);
    assert_eq!(workspace.spaces()[0].name, "");
}

#[test]
fn a_reference_to_nothing_is_dropped() {
    let workspace = load(&file(&json!([{"tab": 7}, {"folder": 8}]), &json!([]), &[]));
    assert_eq!(workspace.spaces()[0].pinned, []);
}

#[test]
fn an_item_listed_twice_stays_at_its_first_place() {
    let listed = json!([{"tab": 7}]);
    let workspace = load(&file(&listed, &listed, &[7]));
    assert_eq!(workspace.spaces()[0].pinned, items(&[TabId(7)]));
    assert_eq!(workspace.spaces()[0].today, []);
}

#[test]
fn a_tab_that_is_listed_nowhere_joins_the_first_space() {
    let mut data = file(&json!([]), &json!([]), &[7, 8]);
    data["tabs"][1]["home_url"] = json!("https://home.test/");
    let workspace = load(&data);
    assert_eq!(workspace.spaces()[0].today, items(&[TabId(7)]));
    assert_eq!(workspace.spaces()[0].pinned, items(&[TabId(8)]));
}

#[test]
fn an_unreadable_entry_costs_nothing_but_itself() {
    let mut data = file(&json!([]), &json!([{"tab": 7}, {"tab": 8}]), &[7, 8]);
    data["tabs"][1]["url"] = json!(12);
    data["folders"] = json!(["what is this?", null]);
    let workspace = load(&data);
    assert_eq!(workspace.spaces()[0].today, items(&[TabId(7)]));
}

#[test]
fn a_space_whose_profile_is_lost_gets_it_back_under_the_same_id() {
    let mut data = file(&json!([]), &json!([]), &[]);
    data["profiles"] = json!([]);
    let workspace = load(&data);
    assert_eq!(workspace.profiles()[0].id, ProfileId(1));
}

#[test]
fn a_theme_that_cannot_be_painted_is_replaced() {
    let mut data = file(&json!([]), &json!([]), &[]);
    data["spaces"][0]["theme"]["colors"] = json!([]);
    data["spaces"][0]["theme"]["angle"] = json!(90.0);
    let workspace = load(&data);
    let theme = &workspace.spaces()[0].theme;
    assert_eq!(theme.colors, SpaceTheme::default().colors);
    assert!(
        (theme.angle - 90.0).abs() < f32::EPSILON,
        "what is fine stays"
    );
}

#[test]
fn a_space_created_by_a_repair_uses_a_surviving_profile() {
    let mut data = file(&json!([]), &json!([]), &[]);
    data["spaces"] = json!([]);
    let workspace = load(&data);
    assert_eq!(workspace.spaces()[0].profile, ProfileId(1));
    assert_ne!(workspace.spaces()[0].id.0, 1);
}

#[test]
fn folders_that_contain_each_other_are_untangled() {
    let mut data = file(&json!([]), &json!([]), &[7]);
    data["folders"] = json!([
        folder(3, &json!([{"folder": 4}])),
        folder(4, &json!([{"folder": 3}, {"tab": 7}])),
    ]);
    let workspace = load(&data);
    assert_eq!(workspace.spaces()[0].pinned, items(&[FolderId(3)]));
    assert_eq!(workspace.tabs_in(FolderId(3)), [TabId(7)]);
}

#[test]
fn a_folder_found_in_the_wrong_place_is_pinned_with_its_content() {
    let mut data = file(&json!([]), &json!([{"folder": 3}]), &[7]);
    data["folders"] = json!([folder(3, &json!([{"tab": 7}]))]);
    let workspace = load(&data);
    assert_eq!(workspace.spaces()[0].pinned, items(&[FolderId(3)]));
    assert_eq!(workspace.tabs_in(FolderId(3)), [TabId(7)]);
}

#[test]
fn folders_nested_too_deep_come_back_to_the_top() {
    let mut data = file(&json!([{"folder": 101}]), &json!([]), &[]);
    let chain = (1..20).map(|n| folder(100 + n, &json!([{"folder": 101 + n}])));
    data["folders"] = chain.collect();
    let workspace = load(&data);
    assert_eq!(workspace.folders().count(), 19);
}

#[test]
fn a_split_left_with_one_tab_becomes_that_tab() {
    let mut data = file(&json!([]), &json!([{"split": 3}]), &[7]);
    data["splits"] = json!([split(3, &json!([7, 8]), &json!([0.5, 0.5]))]);
    let workspace = load(&data);
    assert_eq!(workspace.spaces()[0].today, items(&[TabId(7)]));
    assert_eq!(workspace.splits().count(), 0);
}

#[test]
fn the_sizes_of_a_split_are_brought_back_to_a_whole() {
    let mut data = file(
        &json!([]),
        &json!([{"split": 3}, {"split": 4}]),
        &[5, 6, 7, 8],
    );
    data["splits"] = json!([
        split(3, &json!([5, 6]), &json!([3.0, 1.0])),
        split(4, &json!([7, 8]), &json!([1.0])),
    ]);
    let workspace = load(&data);
    assert_eq!(workspace.split(SplitId(3)).unwrap().ratios, [0.75, 0.25]);
    assert_eq!(workspace.split(SplitId(4)).unwrap().ratios, [0.5, 0.5]);
}

#[test]
fn a_split_with_too_many_tabs_lets_the_last_ones_go() {
    let mut data = file(&json!([]), &json!([{"split": 3}]), &[5, 6, 7, 8, 9]);
    data["splits"] = json!([split(3, &json!([5, 6, 7, 8, 9]), &json!([]))]);
    let workspace = load(&data);
    assert_eq!(
        workspace.spaces()[0].today,
        [ItemId::Split(SplitId(3)), TabId(9).into()]
    );
}

#[test]
fn favourites_beyond_the_limit_are_pinned() {
    let ids: Vec<u64> = (100..101 + MAX_FAVORITES as u64).collect();
    let mut data = file(&json!([]), &json!([]), &ids);
    data["profiles"] = json!([profile(1, &json!(ids))]);
    for tab in data["tabs"].as_array_mut().unwrap() {
        tab["home_url"] = json!("https://home.test/");
    }
    let workspace = load(&data);
    assert_eq!(workspace.profiles()[0].favorites.len(), MAX_FAVORITES);
    assert_eq!(workspace.spaces()[0].pinned.len(), 1);
}

#[test]
fn the_archive_is_sorted_and_holds_no_tab_that_is_open() {
    let mut data = file(&json!([]), &json!([{"tab": 7}]), &[7]);
    data["archive"] = json!([
        archived(8, 5),
        archived(7, 6),
        archived(9, 9),
        archived(8, 7)
    ]);
    let workspace = load(&data);
    let ids: Vec<_> = workspace.archive().iter().map(|e| e.tab.id.0).collect();
    assert_eq!(ids, [9, 8]);
}

#[test]
fn a_folder_without_a_feed_remembers_no_entry() {
    let mut data = file(&json!([{"folder": 3}]), &json!([]), &[]);
    data["folders"] = json!([folder(3, &json!([]))]);
    data["delivered"] = json!([
        { "folder": 3, "urls": ["https://news.test/a"] },
        { "folder": 4, "urls": [] },
    ]);
    let saved = serde_json::to_value(load(&data)).unwrap();
    assert_eq!(saved["delivered"], json!([]));
}

#[test]
fn ids_used_by_a_loaded_workspace_are_never_handed_out() {
    let mut data = file(&json!([]), &json!([{"tab": 7}]), &[7, u64::MAX]);
    data["archive"] = json!([archived(80, 5)]);
    let mut ids = IdSequence::default();
    load(&data).reserve_ids(&mut ids);
    assert_eq!(ids.allocate::<TabId>(), TabId(81));
}

#[test]
fn a_live_folder_remembers_what_was_removed_from_it_once_saved() {
    let mut world = World::new();
    let folder = world.folder(world.pinned());
    let feed = FeedSource {
        url: "https://news.test/feed".into(),
        refresh_minutes: 30,
    };
    world.ws.set_feed(folder, Some(feed)).unwrap();
    let entries = [crate::feeds::FeedEntry {
        title: "a".into(),
        url: "https://news.test/a".into(),
    }];
    let sync = |world: &mut World| {
        world
            .ws
            .sync_live_folder(&mut world.ids, folder, &entries, world.now)
            .unwrap()
    };
    let added = sync(&mut world).added;
    world.ws.remove(added[0]).unwrap();
    world.ws = serde_json::from_str(&serde_json::to_string(&world.ws).unwrap()).unwrap();
    assert_eq!(sync(&mut world), FeedSync::default());
}

/// Ids are drawn from a small range, so that a file is full of collisions and dangling references.
fn damaged_file() -> impl Strategy<Value = Value> {
    let id = || 0..12_u64;
    let ids = move || prop::collection::vec(id(), 0..8);
    let item = move || {
        prop_oneof![
            id().prop_map(|id| json!({ "tab": id })),
            id().prop_map(|id| json!({ "folder": id })),
            id().prop_map(|id| json!({ "split": id })),
        ]
    };
    let list = move || prop::collection::vec(item(), 0..8).prop_map(Value::from);
    let ratios = prop::collection::vec(-1.0..2.0_f32, 0..6);
    let archive = (id(), 0..9_i64).prop_map(|(id, at)| archived(id, at));
    let few = 0..4_usize;
    (
        prop::collection::vec((id(), ids()), few.clone()),
        prop::collection::vec((id(), id(), list(), list()), few.clone()),
        ids(),
        prop::collection::vec((id(), list()), 0..8),
        prop::collection::vec((id(), ids(), ratios), few),
        prop::collection::vec(archive, 0..8),
    )
        .prop_map(|(profiles, spaces, tabs, folders, splits, archive)| {
            json!({
                "profiles": profiles.iter().map(|(id, favorites)| profile(*id, &json!(favorites)))
                    .collect::<Vec<_>>(),
                "spaces": spaces.iter().map(|(id, owner, pinned, today)| {
                    space(*id, *owner, pinned, today)
                }).collect::<Vec<_>>(),
                "tabs": tabs.into_iter().map(tab).collect::<Vec<_>>(),
                "folders": folders.iter().map(|(id, children)| folder(*id, children))
                    .collect::<Vec<_>>(),
                "splits": splits.iter().map(|(id, panes, ratios)| {
                    split(*id, &json!(panes), &json!(ratios))
                }).collect::<Vec<_>>(),
                "archive": archive,
            })
        })
}

proptest! {
    #[test]
    fn whatever_the_file_the_workspace_is_valid_and_no_tab_is_lost(file in damaged_file()) {
        let workspace: Workspace = serde_json::from_value(file.clone()).unwrap();
        prop_assert_eq!(workspace.violations(), []);
        let id_of = |tab: &Value| tab["id"].as_u64().unwrap();
        let saved: BTreeSet<u64> = file["tabs"].as_array().unwrap().iter().map(id_of).collect();
        let loaded: BTreeSet<u64> = workspace.tabs().map(|tab| tab.id.0).collect();
        prop_assert_eq!(saved, loaded);
    }
}
