mod access;
mod appearance;
mod documents;
mod downloads;
mod dragging;
mod files;
mod forgetting;
mod hosting;
mod input;
mod inspecting;
mod keyboards;
mod lifetime;
mod links;
mod listening;
mod logins;
mod media;
mod navigation;
mod painting;
mod paper;
mod privacy;
mod questions;
mod scripts;
mod speakers;
mod swipes;
mod theatre;
mod windows;
mod zoom;

pub(crate) use media::hearing;

use crate::session::{Outcome, Session};

pub(crate) type Check = (&'static str, fn(&mut Session) -> Outcome);

/// Names a function after itself.
macro_rules! checks {
    ($($check:ident),+ $(,)?) => {
        pub(crate) fn checks() -> Vec<super::Check> {
            vec![$((stringify!($check), $check)),+]
        }
    };
}
pub(crate) use checks;

pub(crate) fn all() -> Vec<Check> {
    [
        navigation::checks(),
        input::checks(),
        keyboards::checks(),
        swipes::checks(),
        dragging::checks(),
        painting::checks(),
        zoom::checks(),
        access::checks(),
        listening::checks(),
        appearance::checks(),
        questions::checks(),
        files::checks(),
        windows::checks(),
        inspecting::checks(),
        links::checks(),
        documents::checks(),
        downloads::checks(),
        scripts::checks(),
        logins::checks(),
        privacy::checks(),
        forgetting::checks(),
        media::checks(),
        theatre::checks(),
        paper::checks(),
        speakers::checks(),
        hosting::checks(),
        lifetime::checks(),
    ]
    .concat()
}
