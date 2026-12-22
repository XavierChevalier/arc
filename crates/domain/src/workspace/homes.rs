//! The address a kept tab returns to.

use super::{Tab, Workspace, WorkspaceError};
use crate::ids::TabId;
use crate::web_address::without_www;
use url::Url;

impl Workspace {
    /// Sends a kept tab back home. Returns the address its page should load.
    pub fn reset_home(&mut self, id: TabId) -> Result<String, WorkspaceError> {
        let tab = self.tab_mut(id)?;
        let home = tab.home_url.clone().ok_or(WorkspaceError::NoHome(id))?;
        tab.url.clone_from(&home);
        Ok(home)
    }

    /// Gives a kept tab another home, usually the page it shows now.
    pub fn set_home(&mut self, id: TabId, url: impl Into<String>) -> Result<(), WorkspaceError> {
        let tab = self.tab_mut(id)?;
        if tab.home_url.is_none() {
            return Err(WorkspaceError::NoHome(id));
        }
        tab.home_url = Some(url.into());
        Ok(())
    }
}

impl Tab {
    /// Does a kept tab show another page than its home? Only the host and the path count: sites
    /// rewrite the query and the fragment of an address all the time, and many add or drop `www.`
    /// or the trailing slash.
    pub fn is_away_from_home(&self) -> bool {
        self.home_url
            .as_ref()
            .is_some_and(|home| *home != self.url && page_of(home) != page_of(&self.url))
    }
}

/// What identifies a page in an address, or the whole address if it cannot be read.
fn page_of(address: &str) -> (String, Option<u16>, String) {
    match Url::parse(address) {
        Ok(url) => {
            let host = url.host_str().unwrap_or_default();
            (
                without_www(host).into(),
                url.port(),
                url.path().trim_end_matches('/').into(),
            )
        }
        Err(_) => (String::new(), None, address.into()),
    }
}
