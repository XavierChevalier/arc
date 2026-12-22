use sha2::{Digest, Sha256};
use std::fmt::Write;

/// Microseconds between 1601, where Chromium counts from, and 1970.
const EPOCH_GAP: i64 = 11_644_473_600_000_000;

/// SHA-256 of an encoded certificate, written the way certificate viewers do.
pub(crate) fn fingerprint(der: &[u8]) -> String {
    let mut text = String::with_capacity(95);
    for (index, byte) in Sha256::digest(der).iter().enumerate() {
        let separator = if index == 0 { "" } else { ":" };
        let _ = write!(text, "{separator}{byte:02X}");
    }
    text
}

/// Chromium's time in seconds since the Unix epoch.
pub(crate) fn unix_seconds(chromium_micros: i64) -> i64 {
    chromium_micros
        .saturating_sub(EPOCH_GAP)
        .div_euclid(1_000_000)
}

/// Symbolic name of a certificate error. Codes come from Chromium's public list.
pub(crate) fn error_name(code: i32) -> String {
    let name = match code {
        -200 => "ERR_CERT_COMMON_NAME_INVALID",
        -201 => "ERR_CERT_DATE_INVALID",
        -202 => "ERR_CERT_AUTHORITY_INVALID",
        -203 => "ERR_CERT_CONTAINS_ERRORS",
        -204 => "ERR_CERT_NO_REVOCATION_MECHANISM",
        -205 => "ERR_CERT_UNABLE_TO_CHECK_REVOCATION",
        -206 => "ERR_CERT_REVOKED",
        -207 => "ERR_CERT_INVALID",
        -208 => "ERR_CERT_WEAK_SIGNATURE_ALGORITHM",
        -210 => "ERR_CERT_NON_UNIQUE_NAME",
        -211 => "ERR_CERT_WEAK_KEY",
        -212 => "ERR_CERT_NAME_CONSTRAINT_VIOLATION",
        -213 => "ERR_CERT_VALIDITY_TOO_LONG",
        -214 => "ERR_CERTIFICATE_TRANSPARENCY_REQUIRED",
        -217 => "ERR_CERT_KNOWN_INTERCEPTION_BLOCKED",
        _ => return format!("ERR_CERT_{}", code.unsigned_abs()),
    };
    name.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fingerprint_is_the_sha_256_in_pairs() {
        // Test vector of FIPS 180-2 for "abc".
        assert_eq!(
            fingerprint(b"abc"),
            "BA:78:16:BF:8F:01:CF:EA:41:41:40:DE:5D:AE:22:23:\
             B0:03:61:A3:96:17:7A:9C:B4:10:FF:61:F2:00:15:AD"
        );
    }

    #[test]
    fn chromium_time_is_shifted_to_the_unix_epoch() {
        assert_eq!(unix_seconds(EPOCH_GAP), 0);
        assert_eq!(unix_seconds(EPOCH_GAP + 1_500_000), 1);
        assert_eq!(unix_seconds(EPOCH_GAP - 1), -1);
    }

    #[test]
    fn an_unlisted_error_still_gets_a_name() {
        assert_eq!(error_name(-201), "ERR_CERT_DATE_INVALID");
        assert_eq!(error_name(-299), "ERR_CERT_299");
    }
}
