//! What pages say to assistive technologies, heard as a screen reader does.

use super::checks;
use crate::session::{Outcome, Session, ensure};
use accesskit::{Action, ActionData, ActionRequest, Rect, Role, Toggled, TreeId, TreeUpdate};
use accesskit_consumer::{FilterResult, NodeRef, Tree, TreeChangeHandler};
use solstice_application::ports::engine::EngineRequest;
use solstice_domain::geometry::Size;
use solstice_domain::ids::TabId;
use solstice_engine::Telling;

checks![
    a_page_says_what_it_shows,
    only_what_changed_is_told_again,
    a_page_nobody_listens_to_says_nothing,
    the_page_of_another_site_is_heard_in_its_frame,
    things_are_where_they_are_painted,
    a_page_that_scrolls_is_followed,
    a_list_that_scrolls_is_followed,
    what_is_asked_of_a_thing_is_done,
    a_choice_is_taken_and_a_cursor_goes_up,
    the_next_page_takes_the_place_of_the_one_before,
];

/// Knows of a page what it was told. The consumer stops the program when what it hears makes no
/// sense.
pub(super) struct Reader {
    tab: TabId,
    tree: Option<Tree>,
    /// How many things were told the last time.
    told: usize,
}

struct Indifferent;

impl TreeChangeHandler for Indifferent {
    fn node_added(&mut self, _: &NodeRef<'_>) {}
    fn node_updated(&mut self, _: &NodeRef<'_>, _: &NodeRef<'_>) {}
    fn focus_moved(&mut self, _: Option<&NodeRef<'_>>, _: Option<&NodeRef<'_>>) {}
    fn node_removed(&mut self, _: &NodeRef<'_>) {}
}

/// Something of the page, as it is heard.
#[derive(Clone, Debug)]
pub(super) struct Heard {
    role: Role,
    words: String,
    value: Option<String>,
    node: accesskit::Node,
    place: Option<Rect>,
    id: accesskit::NodeId,
}

impl Reader {
    /// Knows nothing of the page yet.
    pub(super) const fn of(tab: TabId) -> Self {
        Self {
            tab,
            tree: None,
            told: 0,
        }
    }

    pub(super) fn listen(session: &mut Session, path: &str, html: &str) -> Result<Self, String> {
        session.engine.describe_pages(true);
        Ok(Self::of(session.show(path, html)?))
    }

    pub(super) const fn tab(&self) -> TabId {
        self.tab
    }

    fn hear(&mut self, session: &mut Session) {
        let telling = match self.tree {
            Some(_) => Telling::Changes,
            None => Telling::Everything,
        };
        if !session.engine.has_news(self.tab) {
            return;
        }
        let Some(said) = session.engine.page_description(self.tab, telling) else {
            return;
        };
        self.told = said.nodes.len();
        let update = TreeUpdate {
            nodes: said.nodes,
            tree: Some(accesskit::TreeInfo::new(said.root)),
            tree_id: TreeId::ROOT,
            focus: said.focus,
        };
        match &mut self.tree {
            Some(tree) => tree.update_and_process_changes(update, &mut Indifferent),
            None => self.tree = Some(Tree::new(update, true)),
        }
    }

    /// Everything, in the order it is read.
    fn all(&self) -> Vec<Heard> {
        fn read(node: NodeRef<'_>, all: &mut Vec<Heard>) {
            let words = node.label().or_else(|| node.value()).unwrap_or_default();
            all.push(Heard {
                role: node.role(),
                words,
                value: node.value(),
                node: node.data().clone(),
                place: node.bounding_box(),
                id: node.locate().0,
            });
            for child in node.filtered_children(|_| FilterResult::Include) {
                read(child, all);
            }
        }
        let mut all = Vec::new();
        if let Some(tree) = &self.tree {
            read(tree.state().root(), &mut all);
        }
        all
    }

    fn wait(
        &mut self,
        session: &mut Session,
        role: Role,
        words: &str,
        when: impl Fn(&Heard) -> bool,
    ) -> Result<Heard, String> {
        let found = session.wait(&format!("{role:?} {words}"), |session| {
            self.hear(session);
            let is_it = |heard: &Heard| heard.role == role && heard.words == words && when(heard);
            self.all().into_iter().find(is_it)
        });
        found.map_err(|why| {
            let all = self.all().into_iter();
            let all: Vec<_> = all
                .map(|heard| format!("{:?} {:?} {:?}", heard.role, heard.words, heard.place))
                .collect();
            format!("{why}\n      heard: {}", all.join("\n        "))
        })
    }

    pub(super) fn find(
        &mut self,
        session: &mut Session,
        role: Role,
        words: &str,
    ) -> Result<Heard, String> {
        self.wait(session, role, words, |_| true)
    }

    fn ask(&self, session: &mut Session, on: &Heard, action: Action, data: Option<ActionData>) {
        let request = ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node: on.id,
            data,
        };
        session.engine.act_on_page(self.tab, &request);
    }

    fn focused(&self) -> Option<String> {
        let tree = self.tree.as_ref()?;
        tree.state().focus()?.label()
    }
}

/// The same place, but for what is lost when lengths are rounded to pixels.
fn is_near(place: Option<Rect>, expected: [f64; 4]) -> bool {
    place.is_some_and(|place| {
        let place = [place.x0, place.y0, place.width(), place.height()];
        let mut sides = place.iter().zip(expected);
        sides.all(|(side, expected)| (side - expected).abs() <= 1.0)
    })
}

fn a_page_says_what_it_shows(session: &mut Session) -> Outcome {
    let html = "<title>Garden</title><h2>Hello <b>big</b> world</h2>
        <a href='/next'>Next</a><button disabled>Go</button>
        <input aria-label=Name value=Ada required placeholder='Your name'>
        <label><input type=checkbox checked>Kept</label>
        <input type=range min=0 max=10 value=3 aria-label=Size>
        <input type=password aria-label=Secret value=hidden>
        <img alt='A cat' src='data:image/gif;base64,R0lGODlhAQABAAAAACw='>
        <button aria-expanded=false>More</button>
        <p aria-hidden=true>ornament</p><p style='display:none'>absent</p>";
    let mut reader = Reader::listen(session, "/ax-words", html)?;
    let heading = reader.find(session, Role::Heading, "Hello big world")?;
    ensure!(heading.node.level() == Some(2), "{heading:?}");
    let link = reader.find(session, Role::Link, "Next")?;
    ensure!(link.node.supports_action(Action::Click), "{link:?}");
    let go = reader.find(session, Role::Button, "Go")?;
    ensure!(go.node.is_disabled(), "{go:?}");
    ensure!(!go.node.supports_action(Action::Click), "{go:?}");
    let name = reader.find(session, Role::TextInput, "Name")?;
    ensure!(name.value.as_deref() == Some("Ada"), "{name:?}");
    ensure!(name.node.is_required(), "{name:?}");
    ensure!(name.node.placeholder() == Some("Your name"), "{name:?}");
    let kept = reader.find(session, Role::CheckBox, "Kept")?;
    ensure!(kept.node.toggled() == Some(Toggled::True), "{kept:?}");
    let size = reader.find(session, Role::Slider, "Size")?;
    ensure!(size.node.numeric_value() == Some(3.0), "{size:?}");
    ensure!(size.node.max_numeric_value() == Some(10.0), "{size:?}");
    let secret = reader.find(session, Role::PasswordInput, "Secret")?;
    let whispered = secret.value.unwrap_or_default();
    ensure!(!whispered.contains("hidden"), "{whispered}");
    reader.find(session, Role::Image, "A cat")?;
    let more = reader.find(session, Role::Button, "More")?;
    ensure!(more.node.is_expanded() == Some(false), "{more:?}");
    reader.find(session, Role::RootWebArea, "Garden")?;
    let all = reader.all();
    let silent = |words: &str| all.iter().all(|heard| heard.words != words);
    ensure!(silent("ornament") && silent("absent"), "{all:?}");
    Ok(())
}

fn only_what_changed_is_told_again(session: &mut Session) -> Outcome {
    let html = "<button style='position:fixed;left:0;top:0;width:50px;height:50px'
            onclick='news.append(`Fresh`)'>Add</button>
        <div id=news role=status style='height:20px'></div><ul id=many></ul>
        <script>for (let i = 0; i < 100; i++) many.append(document.createElement(`li`), i)</script>";
    let mut reader = Reader::listen(session, "/ax-changes", html)?;
    reader.find(session, Role::Button, "Add")?;
    let everything = reader.all().len();
    session.click(reader.tab, 20.0, 20.0);
    reader.find(session, Role::Label, "Fresh")?;
    let told = reader.told;
    ensure!(told * 5 < everything, "{told} of {everything} were told");
    Ok(())
}

fn a_page_nobody_listens_to_says_nothing(session: &mut Session) -> Outcome {
    let tab = session.show("/ax-silent", "<button>Alone</button>")?;
    session.obeyed(tab)?;
    let said = session.engine.page_description(tab, Telling::Everything);
    ensure!(said.is_none(), "{said:?}");
    session.engine.describe_pages(true);
    // The page was there before.
    Reader::of(tab).find(session, Role::Button, "Alone")?;
    session.engine.describe_pages(false);
    session.obeyed(tab)?;
    let said = session.engine.page_description(tab, Telling::Everything);
    ensure!(said.is_none(), "{said:?}");
    Ok(())
}

fn the_page_of_another_site_is_heard_in_its_frame(session: &mut Session) -> Outcome {
    let inner = "<body style='margin:0'><button style='width:60px;height:30px'
        onclick='parent.postMessage(`pressed inside`, `*`)'>Inside</button>";
    session.server.page("/ax-inner", inner);
    let inner = session.server.address("localhost", "/ax-inner");
    let html = format!(
        "<body style='margin:0'><script>onmessage = event => document.title = event.data</script>
        <button>Outside</button>
        <iframe src='{inner}' style='position:fixed;left:100px;top:50px;border:0'></iframe>"
    );
    let mut reader = Reader::listen(session, "/ax-frame", &html)?;
    let inside = reader.wait(session, Role::Button, "Inside", |heard| {
        is_near(heard.place, [100.0, 50.0, 60.0, 30.0])
    })?;
    reader.find(session, Role::Button, "Outside")?;
    reader.ask(session, &inside, Action::Click, None);
    session.title(reader.tab, "pressed inside")
}

fn things_are_where_they_are_painted(session: &mut Session) -> Outcome {
    let html = "<body style='margin:0'>
        <button style='position:absolute;left:100px;top:50px;width:80px;height:40px'>Plain</button>
        <div style='position:absolute;left:200px;top:100px;width:100px;height:100px;
            transform-origin:0 0;transform:scale(2)'>
            <button style='position:absolute;left:10px;top:20px;width:30px;height:15px'>
            Doubled</button></div>";
    let mut reader = Reader::listen(session, "/ax-places", html)?;
    for scale in [1.0, 2.0] {
        // Places are in pixels of the page, however many the screen has.
        let (tab, size) = (reader.tab, Size::new(600.0, 400.0));
        session.request(EngineRequest::Resize { tab, size, scale });
        session.obeyed(tab)?;
        reader.wait(session, Role::Button, "Plain", |heard| {
            is_near(heard.place, [100.0, 50.0, 80.0, 40.0])
        })?;
        reader.wait(session, Role::Button, "Doubled", |heard| {
            is_near(heard.place, [220.0, 140.0, 60.0, 30.0])
        })?;
    }
    Ok(())
}

fn a_page_that_scrolls_is_followed(session: &mut Session) -> Outcome {
    let html = "<body style='margin:0;height:3000px'>
        <button style='position:fixed;left:300px;top:0;width:80px;height:40px'
            onclick='window.scrollBy(0, 120)'>Down</button>
        <button style='position:absolute;left:0;top:350px;width:80px;height:40px'>Deep</button>";
    let mut reader = Reader::listen(session, "/ax-scroll", html)?;
    let down = reader.find(session, Role::Button, "Down")?;
    let (tab, size) = (reader.tab, Size::new(600.0, 400.0));
    for (scale, expected) in [(1.0, 230.0), (2.0, 110.0)] {
        session.request(EngineRequest::Resize { tab, size, scale });
        reader.wait(session, Role::RootWebArea, "", |heard| {
            is_near(heard.place, [0.0, 0.0, 600.0, 400.0])
        })?;
        reader.ask(session, &down, Action::Click, None);
        reader.wait(session, Role::Button, "Deep", |heard| {
            is_near(heard.place, [0.0, expected, 80.0, 40.0])
        })?;
        reader.wait(session, Role::Button, "Down", |heard| {
            is_near(heard.place, [300.0, 0.0, 80.0, 40.0])
        })?;
    }
    Ok(())
}

/// A list that scrolls says nothing to Chromium's own readers before something else changes.
fn a_list_that_scrolls_is_followed(session: &mut Session) -> Outcome {
    let html = "<body style='margin:0'>
        <div style='width:200px;height:100px;overflow:auto'>
            <div style='height:1000px'><button style='margin:150px 0 0;width:80px;height:40px'
                onclick='parentNode.parentNode.scrollTo(0, 100)'>Deep</button></div></div>";
    let mut reader = Reader::listen(session, "/ax-list", html)?;
    let deep = reader.wait(session, Role::Button, "Deep", |heard| {
        is_near(heard.place, [0.0, 150.0, 80.0, 40.0])
    })?;
    reader.ask(session, &deep, Action::Click, None);
    reader.wait(session, Role::Button, "Deep", |heard| {
        is_near(heard.place, [0.0, 50.0, 80.0, 40.0])
    })?;
    Ok(())
}

fn what_is_asked_of_a_thing_is_done(session: &mut Session) -> Outcome {
    let html = "<button onclick='document.title = `pressed ${event.type}`'>Press</button>
        <input aria-label=Name value=Ada oninput='document.title = `typed ${this.value}`'>
        <input type=checkbox aria-label=Kept onchange='document.title = `kept ${this.checked}`'>
        <div style='height:4000px'></div><a href='/x'>Bottom</a>
        <script>onscroll = () => { if (scrollY > 1000) document.title = `scrolled` }</script>";
    let mut reader = Reader::listen(session, "/ax-acts", html)?;
    let tab = reader.tab;
    let press = reader.find(session, Role::Button, "Press")?;
    reader.ask(session, &press, Action::Click, None);
    session.title(tab, "pressed click")?;
    let name = reader.find(session, Role::TextInput, "Name")?;
    let text = ActionData::Value("Grace é".into());
    reader.ask(session, &name, Action::SetValue, Some(text));
    session.title(tab, "typed Grace é")?;
    let kept = reader.find(session, Role::CheckBox, "Kept")?;
    reader.ask(session, &kept, Action::Focus, None);
    let what = "the focus to be heard";
    session.wait(what, |session| {
        reader.hear(session);
        (reader.focused()? == "Kept").then_some(())
    })?;
    reader.ask(session, &kept, Action::Click, None);
    session.title(tab, "kept true")?;
    let bottom = reader.find(session, Role::Link, "Bottom")?;
    reader.ask(session, &bottom, Action::ScrollIntoView, None);
    session.title(tab, "scrolled")
}

fn a_choice_is_taken_and_a_cursor_goes_up(session: &mut Session) -> Outcome {
    let html = "<select aria-label=Fruit size=3 onchange='document.title = this.value'>
            <option>Apple<option>Pear<option>Quince</select>
        <input type=range min=0 max=10 value=3 aria-label=Size
            oninput='document.title = `size ${this.value}`'>";
    let mut reader = Reader::listen(session, "/ax-choices", html)?;
    let pear = reader.find(session, Role::ListBoxOption, "Pear")?;
    reader.ask(session, &pear, Action::Click, None);
    session.title(reader.tab, "Pear")?;
    let size = reader.find(session, Role::Slider, "Size")?;
    reader.ask(session, &size, Action::Increment, None);
    session.title(reader.tab, "size 4")?;
    let seven = Some(ActionData::NumericValue(7.0));
    reader.ask(session, &size, Action::SetValue, seven);
    session.title(reader.tab, "size 7")
}

fn the_next_page_takes_the_place_of_the_one_before(session: &mut Session) -> Outcome {
    session.server.page("/ax-second", "<h1>Second</h1>");
    let html = "<a href='/ax-second'>First</a>";
    let mut reader = Reader::listen(session, "/ax-first", html)?;
    let first = reader.find(session, Role::Link, "First")?;
    reader.ask(session, &first, Action::Click, None);
    reader.find(session, Role::Heading, "Second")?;
    let old = reader.all().into_iter().any(|heard| heard.words == "First");
    ensure!(!old, "the first page is still there");
    // What it held is no longer in the page.
    let tab = reader.tab;
    ensure!(!session.engine.is_in_page(tab, first.id), "{first:?}");
    Ok(())
}
