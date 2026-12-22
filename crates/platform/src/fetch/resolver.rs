//! Names of web servers, turned into addresses.

use super::network::is_public;
use ureq::Error;
use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::NextTimeout;

#[derive(Debug, thiserror::Error)]
#[error("the name leads to a private network")]
pub(super) struct PrivateHost;

/// Refuses names that lead to the private network. Connecting only to the addresses returned here
/// leaves no room for a name that changes its mind between the check and the connection.
#[derive(Debug, Default)]
pub(super) struct PublicResolver(DefaultResolver);

impl Resolver for PublicResolver {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, Error> {
        let resolved = self.0.resolve(uri, config, timeout)?;
        // The proxy of the user is allowed to be in the private network. It then resolves names
        // by itself, from where it stands.
        if config.proxy().is_some_and(|proxy| proxy.uri() == uri) {
            return Ok(resolved);
        }
        keep_public(&resolved, self.empty())
    }
}

fn keep_public(
    resolved: &ResolvedSocketAddrs,
    mut kept: ResolvedSocketAddrs,
) -> Result<ResolvedSocketAddrs, Error> {
    for address in resolved.iter().filter(|address| is_public(address.ip())) {
        kept.push(*address);
    }
    if kept.is_empty() {
        return Err(Error::Other(Box::new(PrivateHost)));
    }
    Ok(kept)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_that_lead_to_the_private_network_are_refused_to_pages() {
        let resolver = PublicResolver::default();
        let addresses = |texts: &[&str]| {
            let mut addresses = resolver.empty();
            for text in texts {
                addresses.push(text.parse().unwrap());
            }
            addresses
        };
        let mixed = addresses(&["10.0.0.1:443", "1.1.1.1:443"]);
        let kept = keep_public(&mixed, resolver.empty()).unwrap();
        assert_eq!(kept.iter().count(), 1);

        let private = addresses(&["127.0.0.1:443", "[::1]:443"]);
        let refused = keep_public(&private, resolver.empty()).unwrap_err();
        assert!(matches!(refused, Error::Other(cause) if cause.is::<PrivateHost>()));
    }
}
