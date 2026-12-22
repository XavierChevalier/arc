//! Lists of files, as applications give them to each other.

use std::path::PathBuf;
use url::Url;

/// The files of this computer in a list of addresses, one per line.
pub(super) fn files(list: &[u8]) -> Vec<PathBuf> {
    let list = String::from_utf8_lossy(list);
    // The others are remarks.
    let addresses = list.lines().filter(|line| !line.starts_with('#'));
    addresses
        .filter_map(|address| Url::parse(address.trim_end_matches('\0')).ok())
        .filter(|address| address.scheme() == "file")
        .filter_map(|address| address.to_file_path().ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_read_whatever_their_letters() {
        let list = b"file:///tmp/a%20b.png\r\nfile://localhost/tmp/%C3%A9t%C3%A9.txt\r\n";
        let expected = ["/tmp/a b.png", "/tmp/été.txt"].map(PathBuf::from);
        assert_eq!(files(list), expected);
    }

    #[test]
    fn what_is_not_a_file_of_this_computer_is_left_out() {
        let list = b"# from a manager of files\nhttps://a.test/x\nfile://elsewhere/x\n\nnonsense";
        assert!(files(list).is_empty());
    }
}
