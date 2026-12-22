use crate::ports::engine::{CertificateSummary, StorageKind};
use crate::state::LivePage;
use solstice_domain::ids::TabId;
use solstice_domain::web_address::origin_of;
use std::collections::{BTreeMap, BTreeSet};

/// What the user answered once and for all, until the browser closes.
#[derive(Clone, Debug, Default)]
pub(crate) struct PromptMemory {
    /// Pages that may no longer show dialogs.
    silenced: BTreeSet<TabId>,
    trusted: Vec<TrustedCertificate>,
}

/// A certificate that does not prove who the site is, accepted all the same.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct TrustedCertificate {
    storage: StorageKind,
    origin: String,
    /// Another certificate on the same site is another question.
    fingerprint: String,
}

impl TrustedCertificate {
    /// `None` when there is nothing to recognise it by: the user will be asked again.
    pub(super) fn new(
        storage: StorageKind,
        url: &str,
        certificate: Option<&CertificateSummary>,
    ) -> Option<Self> {
        Some(Self {
            storage,
            origin: origin_of(url)?,
            fingerprint: certificate?.fingerprint.clone(),
        })
    }
}

impl PromptMemory {
    pub(super) fn silence(&mut self, tab: TabId) {
        self.silenced.insert(tab);
    }

    pub(super) fn is_silenced(&self, tab: TabId) -> bool {
        self.silenced.contains(&tab)
    }

    /// The tab shows another document, which did nothing wrong yet.
    pub(super) fn begin_document(&mut self, tab: TabId) {
        self.silenced.remove(&tab);
    }

    pub(super) fn forget_closed(&mut self, pages: &BTreeMap<TabId, LivePage>) {
        self.silenced.retain(|tab| pages.contains_key(tab));
    }

    pub(super) fn trust(&mut self, certificate: TrustedCertificate) {
        if !self.trusts(&certificate) {
            self.trusted.push(certificate);
        }
    }

    pub(super) fn trusts(&self, certificate: &TrustedCertificate) -> bool {
        self.trusted.contains(certificate)
    }
}
