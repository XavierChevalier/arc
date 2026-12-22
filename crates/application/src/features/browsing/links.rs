//! What pages lead to, besides other pages of the same tab.

use crate::command::Command;
use crate::core::Context;
use crate::effect::SystemRequest;
use crate::features::browsing::PageCommand;
use crate::features::prompts::{PageQuestion, Prompt};
use crate::features::toasts::{self, Message, Offer, Problem};
use crate::features::{tabs, windows};
use crate::ports::engine::EngineRequest;
use solstice_domain::ids::TabId;
use solstice_domain::page::Disposition;
use solstice_domain::web_address::{
    Frame, NavigationVerdict, display_host, host_of, navigation_verdict,
};

/// A link or a script wants something opened. What nobody clicked on is refused.
pub(super) fn open_requested(
    ctx: &mut Context<'_>,
    opener: TabId,
    url: &str,
    disposition: Disposition,
    user_gesture: bool,
) {
    if user_gesture {
        tabs::open_from(ctx, opener, url, disposition);
        return;
    }
    let Some(address) = ctx.state.address(opener) else {
        return;
    };
    let host = host_of(address).map_or_else(|| address.to_owned(), |host| display_host(&host));
    windows::stand_by(ctx, opener);
    let url = url.to_owned();
    let open = Command::Page(opener, PageCommand::OpenLink { url, disposition });
    let message = Message::PopupBlocked { host };
    toasts::show(ctx, message, Some((Offer::Open, open)));
}

/// An address for another application. The user is asked over the page that led there; without a
/// page, they gave the address themselves.
pub(crate) fn offer_application(ctx: &mut Context<'_>, over: Option<TabId>, url: &str) {
    let url = url.to_owned();
    let Some(tab) = over else {
        ctx.system(SystemRequest::OpenAddress(url));
        return;
    };
    let question = PageQuestion::OpenApplication { url };
    let is_asked = |prompt: &Prompt| prompt.tab == tab && prompt.question == question;
    // A script can insist; one question is enough.
    if !ctx.state.prompts.iter().any(is_asked) {
        let id = ctx.state.ids.allocate();
        ctx.state.prompts.push(Prompt { id, tab, question });
    }
}

/// The engine met such an address while following a link.
pub(super) fn left_for_application(ctx: &mut Context<'_>, tab: TabId, url: &str) {
    let from = ctx.state.page(tab).map(|live| live.page.url.as_str());
    if from.is_some() && navigation_verdict(url, from, Frame::Main) == NavigationVerdict::External {
        offer_application(ctx, Some(tab), url);
    }
}

pub(super) fn download(ctx: &mut Context<'_>, tab: TabId, url: String) {
    let Some(live) = ctx.state.page(tab) else {
        return;
    };
    // What a frame may show can be saved: an image is often written in its own address.
    match navigation_verdict(&url, Some(&live.page.url), Frame::Sub) {
        NavigationVerdict::Load => ctx.engine(EngineRequest::Download { tab, url }),
        NavigationVerdict::External | NavigationVerdict::Refuse => {
            ctx.say(Message::Problem(Problem::AddressRefused));
        }
    }
}
