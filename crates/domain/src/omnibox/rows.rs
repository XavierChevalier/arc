//! Assembling rows of different kinds into one short list.

use super::dedupe::address_key;
use super::{Suggestion, SuggestionTarget};
use std::collections::BTreeSet;

/// A row, and what makes it different from the others.
#[derive(Clone, Debug)]
pub(super) struct Row {
    pub(super) suggestion: Suggestion,
    /// Address of the tab, for the rows that switch to one: the target only has its id.
    tab_address: Option<String>,
}

impl Row {
    pub(super) fn new(suggestion: Suggestion) -> Self {
        Self {
            suggestion,
            tab_address: None,
        }
    }

    pub(super) fn tab(suggestion: Suggestion, url: &str) -> Self {
        Self {
            suggestion,
            tab_address: Some(address_key(url).into_owned()),
        }
    }

    fn address(&self) -> Option<String> {
        match &self.suggestion.target {
            SuggestionTarget::Navigate { url }
            | SuggestionTarget::Search { url, .. }
            | SuggestionTarget::History { url }
            | SuggestionTarget::Archived { url, .. } => Some(address_key(url).into_owned()),
            _ => None,
        }
    }
}

/// Puts the rows in order, `primary` first, without two rows for the same address. The `quota`
/// leaves room for several kinds of rows when one could fill the list.
///
/// A row that switches to a tab replaces those that would load its address again, except a
/// primary one: Enter must do what the user typed.
pub(super) fn assemble(
    primary: Vec<Row>,
    others: Vec<Row>,
    limit: usize,
    mut quota: Quota,
) -> Vec<Suggestion> {
    let mut seen: BTreeSet<String> = primary.iter().filter_map(Row::address).collect();
    let open: BTreeSet<String> = others
        .iter()
        .filter_map(|row| row.tab_address.clone())
        .collect();
    let mut seen_tabs = BTreeSet::new();

    let mut list = primary;
    let mut spare = Vec::new();
    for row in sorted(others) {
        let is_new = match (&row.tab_address, row.address()) {
            (Some(tab), _) => seen_tabs.insert(tab.clone()),
            (None, Some(address)) => !open.contains(&address) && seen.insert(address),
            (None, None) => true,
        };
        if !is_new {
            continue;
        }
        if quota.accepts(&row.suggestion.target) {
            list.push(row);
        } else {
            spare.push(row);
        }
    }
    spare.truncate(limit.saturating_sub(list.len()));
    list.extend(spare);
    let mut list: Vec<Suggestion> = sorted(list).into_iter().map(|row| row.suggestion).collect();
    list.truncate(limit);
    list
}

fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by(|a, b| b.suggestion.score.total_cmp(&a.suggestion.score));
    rows
}

/// How many rows the kinds that are never short of candidates may take, while others have some.
pub(super) struct Quota {
    tabs: usize,
    history: usize,
}

impl Quota {
    /// Open tabs and history can each take half of the list.
    pub(super) fn halves(limit: usize) -> Self {
        Self {
            tabs: limit.div_ceil(2),
            history: limit.div_ceil(2),
        }
    }

    pub(super) fn unlimited() -> Self {
        Self {
            tabs: usize::MAX,
            history: usize::MAX,
        }
    }

    fn accepts(&mut self, target: &SuggestionTarget) -> bool {
        let left = match target {
            SuggestionTarget::Tab { .. } => &mut self.tabs,
            SuggestionTarget::History { .. } => &mut self.history,
            _ => return true,
        };
        let has_room = *left > 0;
        *left = left.saturating_sub(1);
        has_room
    }
}
