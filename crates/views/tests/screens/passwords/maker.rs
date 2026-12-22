//! New passwords, made to measure.

#![allow(clippy::unwrap_used, reason = "a helper that fails fails its test")]

use super::*;
use solstice_application::ports::storage::RandomBytes;
use solstice_domain::credentials::PasswordRecipe;

/// The vault draws the bytes a new password is made of.
pub(super) fn vault_draws(browser: &mut Browser) {
    for request in vault_requests(browser) {
        if let VaultRequest::DrawRandomBytes { ask, count } = request {
            let bytes = (0..count)
                .map(|rank| (rank * 73 + 5) as u8)
                .collect::<Vec<_>>();
            let bytes = RandomBytes::new(bytes);
            browser.storage(StorageEvent::RandomBytesDrawn { ask, bytes });
        }
    }
}

fn made() -> Screen {
    let mut screen = screen(list());
    screen.click(button("New password"));
    screen.set(vault_draws);
    screen.settle();
    screen.take_messages();
    screen
}

fn password(screen: &Screen) -> String {
    let vault = &screen.state().state().vault;
    vault.generated.as_ref().unwrap().reveal().to_owned()
}

fn kind(name: &str) -> Query {
    role(Role::CheckBox).named(name)
}

#[test]
fn a_new_password_is_shown_until_it_is_closed() {
    let mut screen = made();
    let new = password(&screen);
    assert!(screen.exists(label(new.clone())));
    screen.click(button("Close").within(solstice_ui::testing::key("maker")));
    screen.settle();
    assert!(!screen.exists(label(new)));
}

#[test]
fn a_new_password_can_be_copied_again_or_replaced() {
    let mut screen = made();
    let maker = solstice_ui::testing::key("maker");
    screen.click(button("Copy").within(maker.clone()));
    screen.click(button("Another one").within(maker));
    let expected = [PasswordCommand::CopyGenerated, PasswordCommand::Generate];
    assert_eq!(sent(&screen), expected.map(Command::from));
}

#[test]
fn the_length_of_a_new_password_changes_from_the_keyboard() {
    let mut screen = made();
    let length = role(Role::Slider).named("Length");
    screen.click(length);
    screen.take_messages();
    screen.press_key(Key::End);
    let recipe = PasswordRecipe {
        length: 64,
        ..screen.state().state().vault.recipe
    };
    assert_eq!(
        sent(&screen),
        [PasswordCommand::ChangeRecipe(recipe).into()]
    );
    screen.set(vault_draws);
    assert_eq!(password(&screen).chars().count(), 64);
    assert!(screen.exists(label("64 characters")));
}

#[test]
fn the_last_kind_of_character_cannot_be_left_out() {
    let mut screen = made();
    for name in ["a–z", "A–Z", "0–9"] {
        screen.click(kind(name));
        screen.set(vault_draws);
    }
    assert!(screen.find(kind("Symbols")).disabled);
    let password = password(&screen);
    assert!(password.chars().all(|c| !c.is_alphanumeric()), "{password}");
}
