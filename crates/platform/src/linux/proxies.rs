//! The proxies chosen in the settings of the desktop, as told by its portal.

use super::bus::Bus;
use crate::fetch::Ways;
use solstice_application::ports::system::FetchError;
use std::sync::OnceLock;
use std::time::Duration;
use zbus::blocking::Proxy;
use zbus::blocking::proxy::Builder;
use zbus::proxy::CacheProperties;

/// A desktop may have a script to run before it answers.
const PATIENCE: Duration = Duration::from_secs(5);

#[derive(Debug, Default)]
pub(crate) struct DesktopProxies {
    bus: Bus,
    /// `None` on desktops without one.
    portal: OnceLock<Option<Proxy<'static>>>,
}

impl DesktopProxies {
    /// Whether the portal is there is only asked once: starting one that fails takes time.
    fn portal(&self) -> Option<&Proxy<'static>> {
        let find = || self.find().ok();
        self.portal.get_or_init(find).as_ref()
    }

    fn find(&self) -> zbus::Result<Proxy<'static>> {
        let portal: Proxy<'static> = Builder::new(&self.bus.connect_with(PATIENCE)?)
            .destination("org.freedesktop.portal.Desktop")?
            .path("/org/freedesktop/portal/desktop")?
            .interface("org.freedesktop.portal.ProxyResolver")?
            // The first property would otherwise wait for all of them, whatever our patience.
            .cache_properties(CacheProperties::No)
            .build()?;
        portal.get_property::<u32>("version")?;
        Ok(portal)
    }
}

impl Ways for DesktopProxies {
    fn to(&self, url: &str) -> Result<Vec<String>, FetchError> {
        let Some(portal) = self.portal() else {
            return Ok(Vec::new());
        };
        portal.call("Lookup", &(url,)).map_err(|error| {
            tracing::info!(%error, "the desktop does not tell its proxies");
            FetchError::Network("the proxy is unknown".into())
        })
    }
}

#[cfg(test)]
#[expect(
    clippy::unused_self,
    reason = "the bus calls methods of a portal that has nothing to remember"
)]
mod tests {
    use super::super::bus::testing::PrivateBus;
    use super::*;

    struct Portal;

    #[zbus::interface(name = "org.freedesktop.portal.ProxyResolver")]
    impl Portal {
        fn lookup(&self, uri: &str) -> zbus::fdo::Result<Vec<String>> {
            if uri.contains("broken") {
                return Err(zbus::fdo::Error::Failed("no answer".into()));
            }
            Ok(vec!["http://proxy.example:8080".into()])
        }

        #[zbus(property, name = "version")]
        fn version(&self) -> u32 {
            1
        }
    }

    fn proxies(bus: &PrivateBus) -> DesktopProxies {
        DesktopProxies {
            bus: bus.bus.clone(),
            portal: OnceLock::new(),
        }
    }

    #[test]
    fn the_desktop_chooses_the_proxy() {
        let Some(bus) = PrivateBus::start() else {
            return;
        };
        let desktop = bus.bus.connect().unwrap();
        let path = "/org/freedesktop/portal/desktop";
        desktop.object_server().at(path, Portal).unwrap();
        desktop
            .request_name("org.freedesktop.portal.Desktop")
            .unwrap();
        let proxies = proxies(&bus);
        let expected = Ok(vec!["http://proxy.example:8080".to_owned()]);
        assert_eq!(proxies.to("https://example.com/"), expected);
        assert!(proxies.to("https://broken.example/").is_err());
    }

    #[test]
    fn a_desktop_without_such_a_portal_has_no_say() {
        let Some(bus) = PrivateBus::start() else {
            return;
        };
        assert_eq!(proxies(&bus).to("https://example.com/"), Ok(Vec::new()));
    }
}
