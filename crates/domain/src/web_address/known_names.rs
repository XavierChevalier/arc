//! Compact lists of domain names, for guesses that must not need the network.
//!
//! They are no substitute for the full public suffix list: they cover what people meet, and a
//! miss only costs a less precise grouping or a search instead of a navigation.

/// Country-code top-level domains, all of them: two letters after a dot mean an address only here.
const COUNTRIES: &str = "ac ad ae af ag ai al am ao aq ar as at au aw ax az ba bb bd be bf bg bh \
bi bj bm bn bo br bs bt bw by bz ca cc cd cf cg ch ci ck cl cm cn co cr cu cv cw cx cy cz de dj dk \
dm do dz ec ee eg er es et eu fi fj fk fm fo fr ga gd ge gf gg gh gi gl gm gn gp gq gr gs gt gu gw \
gy hk hm hn hr ht hu id ie il im in io iq ir is it je jm jo jp ke kg kh ki km kn kp kr kw ky kz la \
lb lc li lk lr ls lt lu lv ly ma mc md me mg mh mk ml mm mn mo mp mq mr ms mt mu mv mw mx my mz na \
nc ne nf ng ni nl no np nr nu nz om pa pe pf pg ph pk pl pm pn pr ps pt pw py qa re ro rs ru rw sa \
sb sc sd se sg sh si sj sk sl sm sn so sr ss st su sv sx sy sz tc td tf tg th tj tk tl tm tn to tr \
tt tv tw tz ua ug uk us uy uz va vc ve vg vi vn vu wf ws ye yt za zm zw";

/// Endings that look like a top-level domain but name a file: "index.html" is a search.
const FILE_ENDINGS: &str = "asp aspx avi bak bmp cfg cjs class conf cpp css csv cxx deb dll dmg \
doc docx env epub exe flac gif hpp htm html ico img ini iso jar java jpeg jpg json jsonc jsp jsx \
lock log lua mjs mkv mpeg odp ods odt ogg otf pdf php png ppt pptx rar rpm rtf sass scss sql svg \
swift tar tmp toml tsv tsx ttf txt vue wasm wav webm webp woff xhtml xls xlsx xml yaml yml";

/// Names that never leave the local network or the machine.
pub(super) const LOCAL_ENDINGS: &[&str] = &[
    "localhost",
    "local",
    "lan",
    "home",
    "home.arpa",
    "internal",
    "intranet",
    "corp",
    "test",
];

/// Second-level names under which anyone can register, by top-level domain. The second part of
/// the table lists hosting services whose customers must not be taken for one site.
const SHARED_SECOND_LEVELS: &[(&str, &str)] = &[
    ("ar", "com edu gob gov int mil net org"),
    ("at", "ac co gv or"),
    ("au", "asn com edu gov id net org"),
    ("bd", "com edu gov net org"),
    ("br", "art blog com edu eco gov jus leg mil net org"),
    ("cn", "ac com edu gov net org"),
    ("co", "com edu gov net nom org"),
    ("cr", "ac co ed fi go or"),
    ("cy", "ac com gov net org"),
    ("do", "com edu gob net org"),
    ("ec", "com edu fin gob net org"),
    ("eg", "com edu gov net org"),
    ("es", "com edu gob nom org"),
    ("fr", "asso com gouv nom prd tm"),
    ("gh", "com edu gov org"),
    ("gr", "com edu gov net org"),
    ("gt", "com edu gob net org"),
    ("hk", "com edu gov idv net org"),
    ("hu", "co org"),
    ("id", "ac co desa go mil my net or sch web"),
    ("il", "ac co gov k12 muni net org"),
    ("in", "ac co edu firm gen gov ind net nic org res"),
    ("it", "edu gov"),
    ("jp", "ac ad co ed go gr lg ne or"),
    ("ke", "ac co go ne or sc"),
    ("kr", "ac co go ne or pe re"),
    ("lk", "ac com edu gov net org"),
    ("ma", "ac co gov net org press"),
    ("mx", "com edu gob net org"),
    ("my", "com edu gov net org"),
    ("ng", "com edu gov net org"),
    (
        "nz",
        "ac co cri geek gen govt iwi kiwi maori mil net org school",
    ),
    ("pe", "com edu gob net nom org"),
    ("ph", "com edu gov net org"),
    ("pk", "com edu gov net org"),
    ("pl", "com edu gov info net org waw"),
    ("pt", "com edu gov org"),
    ("py", "com edu gov net org"),
    ("ro", "com org"),
    ("rs", "ac co edu gov in org"),
    ("ru", "com msk net org spb"),
    ("sa", "com edu gov med net org"),
    ("sg", "com edu gov net org per"),
    ("th", "ac co go in mi net or"),
    ("tr", "bel com edu gen gov info k12 net org web"),
    ("tw", "com edu gov idv net org"),
    ("tz", "ac co go or"),
    ("ua", "com edu gov in kiev kyiv lviv net odesa org"),
    ("ug", "ac co com go or org"),
    ("uk", "ac co gov ltd me net nhs org plc police sch"),
    ("uy", "com edu gub net org"),
    ("ve", "co com edu gob net org"),
    ("vn", "ac com edu gov net org"),
    ("za", "ac co gov law net nom org school web"),
    ("zm", "ac co com gov org"),
    ("zw", "ac co gov org"),
    // Hosting services.
    (
        "app",
        "firebase fly netlify onrender railway replit run streamlit vercel web",
    ),
    (
        "com",
        "appspot blogspot cloudfunctions firebaseapp ghost github herokuapp myshopify \
             readthedocs squarespace tumblr weebly wixsite wordpress",
    ),
    ("dev", "deno fly pages r2 val workers"),
    ("io", "gitbook github gitlab itch netlify readthedocs"),
    ("me", "glitch"),
    ("net", "azurewebsites cloudfront dyndns"),
    ("org", "duckdns"),
    ("page", "codeberg"),
    ("sh", "surge vercel"),
];

const DEEP_SHARED_NAMES: &[&str] = &["home.arpa", "s3.amazonaws.com", "cloudapp.azure.com"];

fn listed(list: &str, word: &str) -> bool {
    list.split_ascii_whitespace().any(|entry| entry == word)
}

pub(super) fn is_country(label: &str) -> bool {
    listed(COUNTRIES, label)
}

pub(super) fn is_file_ending(label: &str) -> bool {
    listed(FILE_ENDINGS, label)
}

/// How many labels at the end of `labels` are shared by unrelated owners; at least one.
pub(super) fn shared_suffix_len(labels: &[&str]) -> usize {
    let deep = DEEP_SHARED_NAMES.iter().find_map(|name| {
        let count = name.split('.').count();
        let tail = labels
            .len()
            .checked_sub(count)
            .map(|start| &labels[start..])?;
        name.split('.').eq(tail.iter().copied()).then_some(count)
    });
    if let Some(count) = deep {
        return count;
    }
    let [.., second, top] = labels else {
        return 1;
    };
    let shared = SHARED_SECOND_LEVELS
        .iter()
        .any(|(tld, names)| tld == top && listed(names, second));
    if shared { 2 } else { 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_level_registry_counts_as_shared() {
        assert_eq!(shared_suffix_len(&["shop", "co", "uk"]), 2);
        assert_eq!(shared_suffix_len(&["co", "com"]), 1);
        assert_eq!(shared_suffix_len(&["bucket", "s3", "amazonaws", "com"]), 3);
        assert_eq!(shared_suffix_len(&["localhost"]), 1);
    }

    #[test]
    fn file_endings_are_never_countries() {
        for ending in FILE_ENDINGS.split_ascii_whitespace() {
            assert!(!is_country(ending), "{ending}");
        }
    }
}
