use super::*;

#[test]
fn a_search_finds_tabs_with_every_word_most_recent_first() {
    let mut world = World::new();
    let [bread, cake, news] = world.tabs(world.today());
    world.ws.set_title(bread, "Bread RECIPE").unwrap();
    world.ws.set_url(cake, "https://recipe.test/cake").unwrap();
    world.ws.set_title(news, "News").unwrap();
    assert_eq!(world.ws.search("recipe"), [cake, bread]);
    assert_eq!(world.ws.search(" Recipe  bre "), [bread]);
    assert_eq!(world.ws.search("nothing"), []);
    assert_eq!(world.ws.search(""), [news, cake, bread]);
}

#[test]
fn a_search_sees_the_name_given_by_the_user_and_the_archive() {
    let mut world = World::new();
    let tab = world.tab(world.today());
    world.ws.rename(tab, "Été").unwrap();
    assert_eq!(world.ws.search("été"), [tab]);
    world.ws.close(tab, world.now).unwrap();
    assert_eq!(world.ws.search("été"), []);
    let found: Vec<_> = world.ws.search_archive("été").map(|e| e.tab.id).collect();
    assert_eq!(found, [tab]);
}
