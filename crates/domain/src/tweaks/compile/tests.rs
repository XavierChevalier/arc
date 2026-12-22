use super::*;
use crate::ids::TweakId;
use crate::theme::Rgb;
use proptest::prelude::*;

fn neutral() -> Tweak {
    Tweak::new(TweakId(1), "example.com")
}

fn css(change: impl FnOnce(&mut Tweak)) -> String {
    let mut tweak = neutral();
    change(&mut tweak);
    compile(&tweak).css
}

/// Rules outside of quotes: `(selector, declarations)`, for style sheets without nesting.
fn rules(css: &str) -> Vec<(String, String)> {
    css.split_terminator("}\n")
        .filter_map(|rule| rule.split_once('{'))
        .map(|(selector, body)| (selector.to_owned(), body.to_owned()))
        .collect()
}

#[test]
fn a_neutral_tweak_injects_nothing() {
    let compiled = compile(&neutral());
    assert_eq!((compiled.css.as_str(), compiled.script.as_str()), ("", ""));
    assert!(compile_all(&[neutral()]).is_empty());
}

#[test]
fn sliders_become_one_filter() {
    let css = css(|tweak| {
        tweak.saturation = -1.0;
        tweak.brightness = 0.5;
        tweak.contrast = 1.0;
    });
    assert_eq!(
        css,
        "html{filter:saturate(0) brightness(1.25) contrast(1.5)!important;}\n"
    );
}

#[test]
fn values_out_of_range_are_clamped() {
    let wild = css(|tweak| {
        tweak.saturation = 1e9;
        tweak.brightness = f32::NEG_INFINITY;
        tweak.contrast = f32::NAN;
        tweak.font_scale = f32::NAN;
    });
    assert_eq!(wild, css(|tweak| tweak.saturation = 1.0));
    let huge = css(|tweak| tweak.font_scale = 1e9);
    assert_eq!(huge, css(|tweak| tweak.font_scale = MAX_FONT_SCALE));
}

#[test]
fn inverting_a_site_leaves_its_pictures_as_they_were() {
    let css = css(|tweak| tweak.invert = true);
    let filter_of = |element: &str| {
        rules(&css)
            .into_iter()
            .find(|(selector, _)| selector.split(',').any(|part| part == element))
            .map(|(_, body)| body)
    };
    assert_eq!(filter_of("img"), filter_of("html"));
    assert!(filter_of("video").unwrap().contains("invert(1)"));
}

#[test]
fn a_site_without_a_background_is_inverted_and_tinted_too() {
    let background = ":where(html){background-color:Canvas}";
    assert!(css(|tweak| tweak.invert = true).contains(background));
    assert!(css(|tweak| tweak.tint = Some(Rgb::hex(0x2f_9e_8f))).contains(background));
}

#[test]
fn a_tint_is_blended_and_lets_clicks_through() {
    let css = css(|tweak| tweak.tint = Some(Rgb::hex(0x2f_9e_8f)));
    for part in [
        "mix-blend-mode:multiply",
        "mix-blend-mode:color",
        "background:#2f9e8f",
        "pointer-events:none",
    ] {
        assert!(css.contains(part), "{part}");
    }
}

#[test]
fn fonts_spare_icons_and_code() {
    let sans = css(|tweak| tweak.font = FontChoice::Sans);
    assert!(sans.contains("system-ui") && sans.contains(":not(i,") && sans.contains(",pre,code"));
    let mono = css(|tweak| tweak.font = FontChoice::Mono);
    assert!(mono.contains("monospace") && !mono.contains(",pre,code"));
}

#[test]
fn text_grows_without_enlarging_pictures() {
    let css = css(|tweak| tweak.font_scale = 1.25);
    let rules = rules(&css);
    assert_eq!(rules[0], ("body".into(), "zoom:1.25!important;".into()));
    assert!(rules[1].0.contains("img") && rules[1].1 == "zoom:0.8!important;");
}

#[test]
fn letter_case_does_not_touch_what_the_user_types() {
    let css = css(|tweak| tweak.text_case = TextCase::Uppercase);
    assert!(css.contains("text-transform:uppercase"));
    assert!(css.contains(":not(input,textarea"));
}

#[test]
fn hidden_elements_get_a_rule_each_and_unsafe_selectors_none() {
    let css = css(|tweak| {
        tweak.hidden = vec![" .ad ".into(), "a{} b".into(), "#promo".into()];
    });
    assert_eq!(
        css,
        ".ad{display:none!important;}\n#promo{display:none!important;}\n"
    );
}

#[test]
fn the_css_of_the_user_comes_last_and_unchanged() {
    let written = "h1 { color: tomato }\n/* mine */";
    let css = css(|tweak| {
        tweak.css = written.into();
        tweak.invert = true;
    });
    assert!(css.ends_with(&format!("}}\n{written}\n")));
}

#[test]
fn a_script_keeps_to_itself_and_cannot_close_its_element() {
    let mut tweak = neutral();
    tweak.script = "document.title = '</script>' // done".into();
    let script = compile(&tweak).script;
    assert!(script.contains("document.title = '<\\/script>' // done\n})()"));
    assert!(script.contains(".catch("));
}

#[test]
fn enabled_tweaks_are_compiled_from_general_to_specific() {
    let tweak = |id, host: &str, enabled| {
        let mut tweak = Tweak::new(TweakId(id), host);
        tweak.invert = true;
        tweak.enabled = enabled;
        tweak
    };
    let compiled = compile_all(&[
        tweak(1, "docs.example.com", true),
        tweak(2, "example.com", true),
        tweak(3, "example.org", false),
    ]);
    let hosts: Vec<_> = compiled.iter().map(|part| part.host.as_str()).collect();
    assert_eq!(hosts, ["example.com", "docs.example.com"]);
}

proptest! {
    #[test]
    fn hidden_selectors_never_add_anything_but_their_own_rules(
        hidden in proptest::collection::vec(any::<String>(), 0..6),
    ) {
        let expected = hidden.iter().filter(|raw| safe_selector(raw).is_some()).count();
        let css = css(|tweak| tweak.hidden = hidden);
        prop_assert_eq!(css.matches("{display:none!important;}\n").count(), expected);
        prop_assert!(!css.contains('<'));
    }

    #[test]
    fn no_setting_can_close_the_elements_that_hold_the_result(
        css in "(</|style|script|>|a| ){0,8}",
        script in "(</|style|script|>|a| ){0,8}",
    ) {
        let mut tweak = neutral();
        tweak.css = css;
        tweak.script = script;
        let compiled = compile(&tweak);
        prop_assert!(!compiled.css.contains("</style"));
        prop_assert!(!compiled.script.contains("</script"));
    }

    #[test]
    fn numbers_always_make_valid_css(
        (saturation, brightness, contrast, scale) in any::<(f32, f32, f32, f32)>(),
    ) {
        let css = css(|tweak| {
            tweak.saturation = saturation;
            tweak.brightness = brightness;
            tweak.contrast = contrast;
            tweak.font_scale = scale;
        });
        prop_assert!(!css.contains("NaN") && !css.contains("inf") && !css.contains('-'));
    }
}
