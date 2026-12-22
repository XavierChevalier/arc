//! Everything Chromium asked of the network, from its own log.

use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

/// Addresses outside of this machine that Chromium tried to reach.
pub(crate) fn strangers(log: &Path) -> Result<BTreeSet<String>, String> {
    let text = std::fs::read_to_string(log).map_err(|error| error.to_string())?;
    let log: Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    let events = log["events"].as_array().ok_or("the log has no events")?;
    let mut hosts = BTreeSet::new();
    for event in events {
        let params = &event["params"];
        for name in ["url", "host", "hostname"] {
            let Some(address) = params[name].as_str() else {
                continue;
            };
            if is_stranger(address) {
                hosts.insert(address.chars().take(160).collect());
            }
        }
    }
    Ok(hosts)
}

fn is_stranger(address: &str) -> bool {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let host = rest.split(['/', ':', '?']).next().unwrap_or_default();
    let domain = host.rsplit('.').next().unwrap_or_default();
    let local = ["127.0.0.1", "0.0.0.0"].contains(&host) || ["localhost", "test"].contains(&domain);
    let network = ["http://", "https://", "ws://", "wss://"];
    let remote = network.iter().any(|scheme| address.starts_with(scheme));
    (remote || !address.contains(':') && host.contains('.')) && !local
}
