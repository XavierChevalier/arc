//! Questions of a page, over it.
//!
//! Three rules hold for all of them: the site that asks is named in our words, what the page wrote
//! is set apart and cannot take more than a few lines, and the answer given by Enter is never the
//! one that could hurt.

mod certificate;
mod certificate_details;
mod choices;
mod date;
mod page_dialog;
pub(crate) mod page_text;
mod permission;
mod sheet;
mod sign_in;

pub(crate) use permission::pictogram;

use crate::Element;
use crate::stage::names;
use crate::view::View;
use certificate::Doubt;
use page_dialog::Speech;
use sign_in::Server;
use solstice_application::features::prompts::{PageQuestion, Prompt};

pub(crate) fn view(view: &View<'_>, prompt: &Prompt) -> Element {
    let unknown = || view.words.ask_unknown_site().into_owned();
    let of_origin = |origin: &str| names::host_in(origin).unwrap_or_else(unknown);
    let of_tab = || names::site_of(view, prompt.tab).unwrap_or_else(unknown);
    match &prompt.question {
        PageQuestion::Permission {
            origin,
            permissions,
            ..
        } => permission::view(view, prompt, &of_origin(origin), permissions),
        PageQuestion::Authentication {
            url,
            embedded,
            host,
            realm,
            proxy,
            ..
        } => {
            let server = Server {
                url,
                host: &names::shortened(host),
                realm,
                is_proxy: *proxy,
                is_embedded: *embedded,
            };
            sign_in::view(view, prompt, &server)
        }
        PageQuestion::Certificate {
            url,
            name,
            certificate,
            ..
        } => {
            let doubt = Doubt {
                url,
                reason: name,
                certificate: certificate.as_ref(),
            };
            certificate::view(view, prompt, &doubt)
        }
        PageQuestion::LeavePage { closing, .. } => {
            choices::leave(view, prompt, &of_tab(), *closing)
        }
        PageQuestion::Dialog {
            kind,
            origin,
            message,
            default_text,
            ..
        } => {
            let speech = Speech {
                site: &of_origin(origin),
                kind: *kind,
                message,
                default_text,
            };
            page_dialog::view(view, prompt, &speech)
        }
        PageQuestion::SavePassword {
            origin,
            username,
            update,
            ..
        } => choices::save_password(view, prompt, &of_origin(origin), username, *update),
        PageQuestion::OpenApplication { url, origin } => {
            choices::open_application(view, prompt, origin.as_deref(), url)
        }
        PageQuestion::DangerousDownload {
            download,
            file_name,
        } => {
            // The page may have sent the file, then led the tab to a site people trust.
            let source = view.state.transfers.get(*download);
            let site = source.map_or_else(of_tab, |transfer| of_origin(&transfer.source));
            choices::dangerous_file(view, prompt, &site, file_name)
        }
    }
}
