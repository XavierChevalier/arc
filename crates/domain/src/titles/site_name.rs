//! Recognising the name of a site in a piece of title, from nothing but its address.

use crate::web_address::{display_host, host_of, site_of_host};
use url::Url;

/// A name shorter than this is too easily made of initials by accident.
const MIN_ABBREVIATED_LEN: usize = 4;
/// Longer pieces that start like the site are more likely about it than its name.
const MAX_PRODUCT_WORDS: usize = 3;

/// More small words than this in a name and it is a sentence.
const MAX_SKIPPED_WORDS: usize = 3;

/// Words left out when a name is shortened: `nytimes` for "The New York Times".
const SMALL_WORDS: &str = "the a an of and for le la les l de du des d et der die das el los";

/// Words that go with the name of a site without saying anything about the page.
const GENERIC_WORDS: &str = "app blog calendar community com docs drive en forum forums fr help \
    home mail maps music news official online search shop sheets slides store support translate \
    tv uk us web website wiki";

/// The names under which a site may sign its titles.
#[derive(Debug, Default)]
pub(super) struct SiteName {
    /// What to show when there is nothing better, `example.com`.
    pub(super) host: String,
    /// `example` in `docs.example.co.uk`.
    label: String,
    /// Whole addresses, folded: some sites sign with them.
    addresses: Vec<String>,
    /// Sub-domains and first part of the path, which often name a product.
    products: Vec<String>,
}

impl SiteName {
    /// From an address or a bare host. Recognises nothing when there is no host.
    pub(super) fn of(address: &str) -> Self {
        let address = address.trim();
        let url = Url::parse(address)
            .ok()
            .filter(Url::has_host)
            .or_else(|| Url::parse(&format!("https://{address}")).ok());
        let Some(url) = url else {
            return Self::default();
        };
        let Some(host) = host_of(url.as_str()) else {
            return Self::default();
        };
        let site = site_of_host(&host);
        let domain = display_host(site);
        let label = domain.split('.').next().unwrap_or_default();
        let sub_domains = host.strip_suffix(site).unwrap_or_default().split('.');
        let first_folder = url.path_segments().and_then(|mut path| path.next());
        Self {
            label: fold(label).concat(),
            addresses: vec![fold(&domain).concat(), fold(&display_host(&host)).concat()],
            products: sub_domains.chain(first_folder).flat_map(fold).collect(),
            host: display_host(&host),
        }
    }

    /// Whether `text` is the name of the site and nothing more.
    pub(super) fn is_named_by(&self, text: &str) -> bool {
        let words = fold(text);
        let name = words.concat();
        if name.is_empty() || self.label.is_empty() {
            return false;
        }
        name == self.label || self.addresses.contains(&name) || self.is_abbreviated_by(&words)
    }

    /// Like [`Self::is_named_by`], accepting the names of its products: "Example Docs".
    pub(super) fn is_signature(&self, text: &str) -> bool {
        self.is_named_by(text) || self.is_product(&fold(text))
    }

    fn is_product(&self, words: &[String]) -> bool {
        let product = words.strip_prefix([self.label.clone()].as_slice());
        words.len() <= MAX_PRODUCT_WORDS
            && product.is_some_and(|product| {
                product
                    .iter()
                    .all(|word| listed(GENERIC_WORDS, word) || self.products.contains(word))
            })
    }

    /// Whether the label is made of the beginnings of these words, in order.
    fn is_abbreviated_by(&self, words: &[String]) -> bool {
        words.len() > 1 && self.label.len() >= MIN_ABBREVIATED_LEN && spells(&self.label, words)
    }
}

/// Whether `label` can be spelled with a non-empty beginning of each word; small words may be
/// skipped.
fn spells(label: &str, words: &[String]) -> bool {
    let label: Vec<char> = label.chars().collect();
    if words.len() > label.len() + MAX_SKIPPED_WORDS {
        return false;
    }
    // How many letters of the label the words read so far can account for: all the ways at once,
    // since trying them one after the other takes forever on repetitive names.
    let mut spelled = vec![false; label.len() + 1];
    spelled[0] = true;
    for word in words {
        let mut next = vec![false; spelled.len()];
        for start in (0..label.len()).filter(|start| spelled[*start]) {
            let common = word
                .chars()
                .zip(&label[start..])
                .take_while(|(a, b)| a == *b)
                .count();
            next[start + 1..=start + common].fill(true);
        }
        if listed(SMALL_WORDS, word) {
            for (next, spelled) in next.iter_mut().zip(&spelled) {
                *next |= spelled;
            }
        }
        spelled = next;
    }
    spelled[label.len()]
}

/// The words of a text without case, accents and punctuation.
pub(super) fn fold(text: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    for c in text.chars().flat_map(char::to_lowercase) {
        if !c.is_alphanumeric() {
            words.push(String::new());
        } else if let Some(word) = words.last_mut() {
            match without_accent(c) {
                Some(letters) => word.push_str(letters),
                None => word.push(c),
            }
        }
    }
    words.retain(|word| !word.is_empty());
    words
}

fn without_accent(c: char) -> Option<&'static str> {
    Some(match c {
        'à'..='å' | 'ā' | 'ą' => "a",
        'æ' => "ae",
        'ç' | 'ć' | 'č' => "c",
        'è'..='ë' | 'ē' | 'ę' | 'ě' => "e",
        'ì'..='ï' | 'ī' => "i",
        'ł' => "l",
        'ñ' | 'ń' | 'ň' => "n",
        'ò'..='ö' | 'ø' | 'ō' | 'ő' => "o",
        'œ' => "oe",
        'ř' => "r",
        'ß' => "ss",
        'ś' | 'š' => "s",
        'ù'..='ü' | 'ū' | 'ů' | 'ű' => "u",
        'ý' | 'ÿ' => "y",
        'ź' | 'ż' | 'ž' => "z",
        _ => return None,
    })
}

fn listed(list: &str, word: &str) -> bool {
    list.split_ascii_whitespace().any(|entry| entry == word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[track_caller]
    fn check(address: &str, names: &[&str], others: &[&str]) {
        let site = SiteName::of(address);
        for name in names {
            assert!(site.is_signature(name), "{name} is {address}");
        }
        for other in others {
            assert!(!site.is_signature(other), "{other} is not {address}");
        }
    }

    #[test]
    fn a_site_signs_with_its_name_however_it_is_written() {
        check(
            "https://stackoverflow.com/q/1",
            &["Stack Overflow", "stackoverflow", "StackOverflow.com"],
            &["Stack", "Overflow", "Stack Exchange"],
        );
        check("https://fr.wikipedia.org/", &["Wikipédia"], &["Wikimedia"]);
        check("https://docs.rs/serde", &["Docs.rs"], &["serde"]);
    }

    #[test]
    fn a_shortened_name_stands_for_the_full_one() {
        check(
            "https://www.nytimes.com/2026",
            &["The New York Times", "New York Times", "NYTimes.com"],
            &[
                "New York",
                "Times",
                "The New Yorker",
                "The city of the New York of the Times",
                "The of the of the of the of the New York Times",
            ],
        );
        check(
            "https://lemonde.fr",
            &["Le Monde", "Le Monde.fr"],
            &["Monde diplomatique"],
        );
        // Two letters are initials of far too many things.
        check("https://hn.example", &["HN"], &["Home News"]);
    }

    #[test]
    fn the_name_of_a_product_is_a_signature_when_the_address_confirms_it() {
        check(
            "https://music.example.com/list",
            &["Example Music", "Example Docs"],
            &["Example Records", "Music", "Example of music"],
        );
        check("https://bbc.co.uk/news/1", &["BBC News", "BBC"], &["News"]);
    }

    #[test]
    fn an_address_without_a_host_names_nothing() {
        for address in ["", "about:blank", "data:text/html,hi"] {
            assert!(!SiteName::of(address).is_signature("blank"), "{address}");
        }
    }

    #[test]
    fn spelling_out_a_repetitive_name_does_not_take_forever() {
        let site = SiteName::of(&format!("https://{}.com", "a".repeat(60)));
        let words = format!("{}b", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa ".repeat(50));
        assert!(!site.is_signature(&words));
    }
}
