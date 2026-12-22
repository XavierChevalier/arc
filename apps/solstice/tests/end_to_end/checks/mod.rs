//! What must work, told as scenarios.

mod browsing;
mod files;
mod lifetime;
mod measures;
mod questions;
mod zoom;

use std::path::Path;

/// One launch of the browser. The directory belongs to the scenario.
pub(crate) type Act = fn(&Path);

pub(crate) struct Check {
    pub(crate) name: &'static str,
    pub(crate) acts: &'static [Act],
}

macro_rules! scenes {
    ($($module:ident :: { $($name:ident),+ $(,)? }),+ $(,)?) => {
        [$($(Check { name: stringify!($name), acts: &[$module::$name] }),+),+]
    };
}

/// Told in several launches.
const TALES: [Check; 2] = [
    Check {
        name: "tabs_and_cookies_come_back_at_the_next_launch",
        acts: &[lifetime::leave_two_tabs, lifetime::find_two_tabs],
    },
    Check {
        name: "a_zoom_made_with_the_wheel_is_that_of_the_site_until_it_is_ended",
        acts: &[
            zoom::make_a_site_larger_with_the_wheel,
            zoom::find_it_as_large_and_bring_it_back,
        ],
    },
];

const SCENES: [Check; 26] = scenes![
    browsing::{
        an_address_typed_in_the_command_bar_shows_the_page,
        back_and_forward_walk_through_the_pages_of_a_tab,
        a_link_pressed_with_the_wheel_waits_in_the_sidebar,
        a_link_to_a_new_window_opens_a_tab_in_front,
        the_icon_of_a_site_appears_in_its_row,
        words_are_found_in_a_page_one_after_the_other,
        a_page_grows_and_comes_back_to_its_size,
        what_is_typed_goes_to_the_field_of_the_page,
        the_choices_of_a_page_are_drawn_over_it,
        a_page_that_cannot_be_reached_says_so,
        a_page_already_seen_is_proposed_by_the_command_bar,
    },
    questions::{
        a_page_gets_the_answer_typed_in_its_dialog,
        a_page_knows_whether_the_user_agreed,
        strange_words_of_a_page_do_not_harm_the_browser,
        a_permission_is_asked_once_and_remembered,
        a_page_with_unsaved_work_is_not_closed_without_asking,
        the_browser_does_not_quit_on_unsaved_work_without_asking,
        a_protected_page_opens_with_the_right_password,
        another_account_of_a_site_can_be_chosen,
    },
    files::{a_file_offered_by_a_page_arrives_in_the_downloads},
    lifetime::{
        a_crashed_page_can_be_opened_again,
        a_private_window_leaves_no_trace,
        a_tab_closed_by_mistake_comes_back,
    },
    measures::{
        the_first_picture_comes_at_once,
        a_hundred_tabs_scroll_without_effort,
        nothing_is_drawn_while_nothing_happens,
    },
];

pub(crate) fn all() -> Vec<Check> {
    SCENES.into_iter().chain(TALES).collect()
}
