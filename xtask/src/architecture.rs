//! Dependencies must point towards the domain. The compiler already rejects cycles; this rejects
//! shortcuts, such as a view reaching for the engine.

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// For each crate, the workspace crates and the notable libraries it may depend on.
struct Rule {
    name: &'static str,
    workspace: &'static [&'static str],
}

const RULES: &[Rule] = &[
    Rule {
        name: "solstice-domain",
        workspace: &[],
    },
    Rule {
        name: "solstice-application",
        workspace: &["solstice-domain"],
    },
    Rule {
        name: "solstice-ui",
        workspace: &[],
    },
    Rule {
        name: "solstice-views",
        workspace: &["solstice-domain", "solstice-application", "solstice-ui"],
    },
    Rule {
        name: "solstice-render",
        workspace: &["solstice-ui"],
    },
    Rule {
        name: "solstice-engine",
        workspace: &["solstice-domain", "solstice-application"],
    },
    Rule {
        name: "solstice-storage",
        workspace: &["solstice-domain", "solstice-application"],
    },
    Rule {
        name: "solstice-platform",
        workspace: &["solstice-domain", "solstice-application", "solstice-ui"],
    },
];

/// Libraries tied to one adapter: nobody else may touch them.
const OWNED: &[(&str, &[&str])] = &[
    ("cef", &["solstice-engine"]),
    ("wgpu", &["solstice-render", "solstice"]),
    ("winit", &["solstice-platform", "solstice"]),
    ("rusqlite", &["solstice-storage"]),
    ("keyring", &["solstice-storage"]),
    ("ureq", &["solstice-platform"]),
];

/// Direct, non-development dependencies of every workspace member.
type Graph = BTreeMap<String, BTreeSet<String>>;

pub(crate) fn graph(metadata: &Value) -> Graph {
    let packages = metadata["packages"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    packages
        .iter()
        .filter_map(|package| {
            let dependencies = package["dependencies"].as_array()?;
            let direct = dependencies
                .iter()
                .filter(|dependency| dependency["kind"].as_str() != Some("dev"))
                .filter_map(|dependency| dependency["name"].as_str().map(str::to_owned));
            Some((package["name"].as_str()?.to_owned(), direct.collect()))
        })
        .collect()
}

pub(crate) fn violations(graph: &Graph) -> Vec<String> {
    let mut found = Vec::new();
    for (name, dependencies) in graph {
        if let Some(rule) = RULES.iter().find(|rule| rule.name == name) {
            let forbidden = dependencies
                .iter()
                .filter(|dependency| dependency.starts_with("solstice"))
                .filter(|dependency| !rule.workspace.contains(&dependency.as_str()));
            found.extend(forbidden.map(|other| format!("{name} must not depend on {other}")));
        }
        for (library, owners) in OWNED {
            if dependencies.contains(*library) && !owners.contains(&name.as_str()) {
                found.push(format!(
                    "{name} must not use {library}, reserved to {owners:?}"
                ));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn package(name: &str, dependencies: &Value) -> Value {
        json!({ "packages": [{ "name": name, "dependencies": dependencies }] })
    }

    #[test]
    fn a_view_reaching_for_the_engine_is_reported() {
        let metadata = package("solstice-views", &json!([{ "name": "solstice-engine" }]));
        assert_eq!(
            violations(&graph(&metadata)),
            ["solstice-views must not depend on solstice-engine"]
        );
    }

    #[test]
    fn a_library_reserved_to_an_adapter_is_reported_elsewhere() {
        let metadata = package("solstice-application", &json!([{ "name": "rusqlite" }]));
        assert_eq!(violations(&graph(&metadata)).len(), 1);
    }

    #[test]
    fn allowed_and_development_dependencies_pass() {
        let metadata = package(
            "solstice-application",
            &json!([{ "name": "solstice-domain" }, { "name": "solstice-testkit", "kind": "dev" }]),
        );
        assert!(violations(&graph(&metadata)).is_empty());
    }
}
