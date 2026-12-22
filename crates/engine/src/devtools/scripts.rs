//! Scripts put in documents, completed with what varies.

use super::names::Names;
use serde_json::json;
use solstice_application::ports::engine::Injection;

const AGENT: &str = include_str!("scripts/agent.js");
/// Parts of the agent, which it puts together.
const BARS: &str = include_str!("scripts/bars.js");
const DEPARTURES: &str = include_str!("scripts/departures.js");
const SIDEWAYS: &str = include_str!("scripts/sideways.js");
const THEATRE: &str = include_str!("scripts/theatre.js");
const SCROLLS: &str = include_str!("scripts/scrolls.js");
const PAPER: &str = include_str!("scripts/paper.js");
const TWEAKS: &str = include_str!("scripts/tweaks.js");
const TOOLS: &str = include_str!("scripts/tools.js");

/// Sites may read this signal from a script as well as from the request header.
pub(crate) const PRIVACY_SIGNAL: &str = "Object.defineProperty(Navigator.prototype, \
     'globalPrivacyControl', { get: () => true, configurable: true, enumerable: true });";

pub(crate) fn agent(names: &Names) -> String {
    let names = [&names.binding, &names.print, &names.theatre].map(|name| json!(name));
    let [binding, print, theatre] = names;
    let agent = AGENT.trim_end();
    let parts = [BARS, DEPARTURES, SIDEWAYS, THEATRE, SCROLLS].join(",");
    format!("{agent}({binding},{print},{theatre},[{parts}]);")
}

/// Turns `print()` into a signal for the agent.
pub(crate) fn paper(names: &Names) -> String {
    call(PAPER, &[&json!(names.print)])
}

/// Connects the front end of the developer tools to us.
pub(crate) fn tools(binding: &str) -> String {
    call(TOOLS, &[&json!(binding)])
}

/// Styles and scripts of every site in one script, which keeps those of the site it runs in.
pub(crate) fn tweaks(injections: &[Injection]) -> Option<String> {
    let entries: Vec<_> = injections
        .iter()
        .map(|injection| {
            json!({
                "host": injection.host.trim_start_matches('.').to_ascii_lowercase(),
                "css": injection.css,
                "script": injection.script,
            })
        })
        .collect();
    (!entries.is_empty()).then(|| call(TWEAKS, &[&json!(entries)]))
}

/// Undoes the styles of tweaks that no longer exist.
pub(crate) fn no_tweaks() -> String {
    call(TWEAKS, &[&json!([])])
}

/// A call to a method of the agent. JSON is a subset of JavaScript, so arguments cannot be
/// mistaken for code.
pub(crate) fn ask(method: &str, arguments: &[&str]) -> String {
    let arguments: Vec<_> = arguments
        .iter()
        .map(|argument| json!(argument).to_string())
        .collect();
    format!("globalThis.agent?.{method}({})", arguments.join(","))
}

fn call(function: &str, arguments: &[&serde_json::Value]) -> String {
    let arguments: Vec<_> = arguments.iter().map(ToString::to_string).collect();
    format!(
        "{}({});",
        function.trim_end().trim_end_matches(';'),
        arguments.join(",")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_argument_cannot_become_code() {
        let password = "\"); steal(\"\u{2028}\n\\";
        let call = ask("fill", &["ada", password]);
        assert_eq!(
            call,
            "globalThis.agent?.fill(\"ada\",\"\\\"); steal(\\\"\u{2028}\\n\\\\\")"
        );
    }

    #[test]
    fn a_tweak_travels_as_data() {
        let injection = Injection {
            host: ".Example.com".into(),
            css: "a{}".into(),
            script: "}); alert(1); (() => {".into(),
        };
        let script = tweaks(&[injection]).unwrap();
        assert!(script.ends_with(
            r#"([{"css":"a{}","host":"example.com","script":"}); alert(1); (() => {"}]);"#
        ));
    }

    #[test]
    fn no_tweak_means_no_script() {
        assert_eq!(tweaks(&[]), None);
    }
}
