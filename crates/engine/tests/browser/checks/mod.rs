mod downloads;
mod dragging;
mod hosting;
mod input;
mod lifetime;
mod logins;
mod media;
mod navigation;
mod painting;
mod paper;
mod privacy;
mod questions;
mod scripts;
mod windows;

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
        dragging::checks(),
        painting::checks(),
        questions::checks(),
        windows::checks(),
        downloads::checks(),
        scripts::checks(),
        logins::checks(),
        privacy::checks(),
        media::checks(),
        paper::checks(),
        hosting::checks(),
        lifetime::checks(),
    ]
    .concat()
}
