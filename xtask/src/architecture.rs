//! Dependencies must point towards the domain. The compiler already rejects cycles; this rejects
//! shortcuts, such as a view reaching for the engine.

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// What a crate may depend on, development aside.
struct Rule {
    name: &'static str,
    workspace: &'static [&'static str],
    /// Every library allowed, for the crates that hold the rules and the screens: a clock or a
    /// source of randomness would come from there. The others choose freely.
    libraries: Option<&'static [&'static str]>,
}

const RULES: &[Rule] = &[
    Rule {
        name: "solstice-domain",
        workspace: &[],
        libraries: Some(&[
            "quick-xml",
            "regex",
            "serde",
            "serde_json",
            "thiserror",
            "url",
        ]),
    },
    Rule {
        name: "solstice-application",
        workspace: &["solstice-domain"],
        libraries: Some(&["serde", "thiserror", "url", "zeroize"]),
    },
    Rule {
        name: "solstice-ui",
        workspace: &[],
        libraries: Some(&[
            "accesskit",
            "cosmic-text",
            "taffy",
            "unicode-script",
            "unicode-segmentation",
        ]),
    },
    Rule {
        name: "solstice-views",
        workspace: &["solstice-domain", "solstice-application", "solstice-ui"],
        libraries: Some(&[]),
    },
    Rule {
        name: "solstice-render",
        workspace: &["solstice-ui"],
        libraries: None,
    },
    Rule {
        name: "solstice-engine",
        workspace: &["solstice-domain", "solstice-application"],
        libraries: None,
    },
    Rule {
        name: "solstice-storage",
        workspace: &["solstice-domain", "solstice-application"],
        libraries: None,
    },
    Rule {
        name: "solstice-platform",
        workspace: &["solstice-domain", "solstice-application", "solstice-ui"],
        libraries: None,
    },
    // Nobody lists it: it only serves tests.
    Rule {
        name: "solstice-testkit",
        workspace: &["solstice-domain", "solstice-application"],
        libraries: None,
    },
    Rule {
        name: "solstice",
        workspace: &[
            "solstice-domain",
            "solstice-application",
            "solstice-ui",
            "solstice-views",
            "solstice-render",
            "solstice-engine",
            "solstice-storage",
            "solstice-platform",
        ],
        libraries: None,
    },
    Rule {
        name: "xtask",
        // The benchmark serves its pages the way tests do.
        workspace: &["solstice-testkit"],
        libraries: None,
    },
];

/// Libraries tied to one adapter: nobody else may touch them.
const OWNED: &[(&str, &[&str])] = &[
    ("cef", &["solstice-engine"]),
    ("wgpu", &["solstice-render", "solstice"]),
    ("winit", &["solstice-platform", "solstice"]),
    ("rusqlite", &["solstice-storage"]),
    ("keyring-core", &["solstice-storage"]),
    ("apple-native-keyring-store", &["solstice-storage"]),
    ("zbus-secret-service-keyring-store", &["solstice-storage"]),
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
        match RULES.iter().find(|rule| rule.name == name) {
            Some(rule) => found.extend(unwanted(rule, dependencies)),
            None => found.push(format!(
                "{name} has no rule: add it to xtask/src/architecture.rs"
            )),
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

fn unwanted(rule: &Rule, dependencies: &BTreeSet<String>) -> Vec<String> {
    let is_allowed = |dependency: &&String| {
        let dependency = dependency.as_str();
        if dependency.starts_with("solstice") {
            rule.workspace.contains(&dependency)
        } else {
            rule.libraries
                .is_none_or(|libraries| libraries.contains(&dependency))
        }
    };
    let unwanted = dependencies.iter().filter(|other| !is_allowed(other));
    unwanted
        .map(|other| format!("{} must not depend on {other}", rule.name))
        .collect()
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
        assert_eq!(
            violations(&graph(&metadata)),
            [
                "solstice-application must not depend on rusqlite",
                "solstice-application must not use rusqlite, reserved to [\"solstice-storage\"]",
            ]
        );
    }

    #[test]
    fn a_library_that_could_read_a_clock_is_reported_in_the_rules_of_the_browser() {
        let metadata = package("solstice-domain", &json!([{ "name": "jiff" }]));
        assert_eq!(
            violations(&graph(&metadata)),
            ["solstice-domain must not depend on jiff"]
        );
    }

    #[test]
    fn the_support_of_tests_stays_out_of_the_program() {
        let metadata = package("solstice", &json!([{ "name": "solstice-testkit" }]));
        assert_eq!(
            violations(&graph(&metadata)),
            ["solstice must not depend on solstice-testkit"]
        );
    }

    #[test]
    fn a_crate_nobody_ruled_on_is_reported() {
        let metadata = package("solstice-sync", &json!([]));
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
