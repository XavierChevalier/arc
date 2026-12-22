//! Page titles in a sidebar: short, and grouped by site when the day is tidied.

mod grouping;
mod site_name;
mod tidy;

pub use grouping::{SiteGroup, TidyPlan, TidyTab, group_by_site};
pub use tidy::tidy_title;
