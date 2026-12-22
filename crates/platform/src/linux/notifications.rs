//! Notifications, as every desktop shows them.

use super::bus::Bus;
use crate::reporter::Reporter;
use solstice_application::ports::system::{AskId, Notification, Notifier, SystemEvent};
use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use zbus::blocking::Proxy;
use zbus::blocking::proxy::SignalIterator;
use zbus::names::MemberName;
use zbus::zvariant::Value;

const SERVICE: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";
/// The action of a click on the notification itself.
const CLICK: &str = "default";
/// The desktop decides how long a notification stays.
const DEFAULT_TIMEOUT: i32 = -1;
/// Titles and bodies come from pages, which know no restraint.
const LONGEST_TITLE: usize = 200;
const LONGEST_BODY: usize = 1000;

/// What the thread of the notifications hears, from the application and from the desktop. In a
/// single queue: a click always comes after the answer that gives the number clicked.
enum News {
    Show(AskId, Notification),
    Withdraw(AskId),
    /// What lets a window answer the click that follows.
    Invited(u32, String),
    Clicked(u32),
    Closed(u32),
}

#[derive(Debug)]
pub struct SystemNotifier {
    news: Sender<News>,
}

impl SystemNotifier {
    pub fn new(reporter: Reporter) -> Self {
        Self::on(Bus::default(), reporter)
    }

    fn on(bus: Bus, reporter: Reporter) -> Self {
        let (news, queue) = mpsc::channel();
        let clicks = news.clone();
        let started = thread::Builder::new()
            .name("notifications".into())
            .spawn(move || {
                if let Err(error) = work(&bus, &queue, clicks, &reporter) {
                    tracing::warn!(%error, "notifications are not available");
                }
            });
        if let Err(error) = started {
            tracing::error!(%error, "cannot start a thread");
        }
        Self { news }
    }

    fn tell(&self, news: News) {
        // Without a notification service there is nobody to tell, and nothing to do about it.
        let _ = self.news.send(news);
    }
}

impl Notifier for SystemNotifier {
    fn notify(&mut self, ask: AskId, notification: Notification) {
        self.tell(News::Show(ask, notification));
    }

    fn withdraw(&mut self, ask: AskId) {
        self.tell(News::Withdraw(ask));
    }
}

fn work(
    bus: &Bus,
    queue: &Receiver<News>,
    clicks: Sender<News>,
    reporter: &Reporter,
) -> zbus::Result<()> {
    // Most sessions never show a notification: connect for the first one.
    let Ok(first) = queue.recv() else {
        return Ok(());
    };
    let connection = bus.connect()?;
    let desktop = Proxy::new(&connection, SERVICE, PATH, SERVICE)?;
    let signals = desktop.receive_all_signals()?;
    thread::Builder::new()
        .name("notification-clicks".into())
        .spawn(move || listen(signals, &clicks))?;
    let capabilities: Vec<String> = desktop.call("GetCapabilities", &())?;
    let mut screen = Screen {
        desktop,
        markup: capabilities.iter().any(|name| name == "body-markup"),
        shown: HashMap::new(),
    };
    for news in std::iter::once(first).chain(queue) {
        let done = match news {
            News::Show(ask, notification) => screen.show(ask, &notification),
            News::Withdraw(ask) => screen.withdraw(ask),
            News::Invited(number, token) => {
                // Those of other applications come here too.
                if screen.shown.contains_key(&number) {
                    reporter.invite(token);
                }
                Ok(())
            }
            News::Clicked(number) => {
                if let Some(ask) = screen.shown.get(&number) {
                    reporter.report(SystemEvent::NotificationClicked(*ask));
                }
                Ok(())
            }
            News::Closed(number) => {
                screen.shown.remove(&number);
                Ok(())
            }
        };
        if let Err(error) = done {
            tracing::warn!(%error, "a notification was lost");
        }
    }
    Ok(())
}

/// Until the end of the session.
fn listen(signals: SignalIterator<'_>, clicks: &Sender<News>) {
    for signal in signals {
        let header = signal.header();
        let body = signal.body();
        let news = match header.member().map(MemberName::as_str) {
            Some("ActivationToken") => body
                .deserialize::<(u32, String)>()
                .map(|(number, token)| News::Invited(number, token)),
            Some("ActionInvoked") => body
                .deserialize::<(u32, String)>()
                .map(|(number, _action)| News::Clicked(number)),
            Some("NotificationClosed") => body
                .deserialize::<(u32, u32)>()
                .map(|(number, _reason)| News::Closed(number)),
            _ => continue,
        };
        if let Ok(news) = news
            && clicks.send(news).is_err()
        {
            return;
        }
    }
}

struct Screen<'a> {
    desktop: Proxy<'a>,
    markup: bool,
    /// The number given by the desktop, and ours.
    shown: HashMap<u32, AskId>,
}

impl Screen<'_> {
    fn number_of(&self, ask: AskId) -> Option<u32> {
        let mut shown = self.shown.iter();
        shown
            .find(|(_, other)| **other == ask)
            .map(|(number, _)| *number)
    }

    fn show(&mut self, ask: AskId, notification: &Notification) -> zbus::Result<()> {
        let title: String = notification.title.chars().take(LONGEST_TITLE).collect();
        let body: String = notification.body.chars().take(LONGEST_BODY).collect();
        let body = if self.markup { escaped(&body) } else { body };
        let hints = HashMap::from([("desktop-entry", Value::from(crate::APPLICATION_NAME))]);
        let replaced = self.number_of(ask).unwrap_or(0);
        let number: u32 = self.desktop.call(
            "Notify",
            &(
                "Solstice",
                replaced,
                crate::APPLICATION_NAME,
                title,
                body,
                // The label is not shown for a click on the notification itself.
                &[CLICK, ""][..],
                hints,
                DEFAULT_TIMEOUT,
            ),
        )?;
        self.shown.remove(&replaced);
        self.shown.insert(number, ask);
        Ok(())
    }

    fn withdraw(&mut self, ask: AskId) -> zbus::Result<()> {
        let Some(number) = self.number_of(ask) else {
            return Ok(());
        };
        self.shown.remove(&number);
        self.desktop.call("CloseNotification", &(number,))
    }
}

/// A page must not be able to format the notification, nor to put links in it.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::super::bus::testing::PrivateBus;
    use super::*;
    use crate::reporter::testing::next;
    use zbus::object_server::SignalEmitter;

    /// Numbers notifications from 1, and has the user click on each at once.
    struct Desktop {
        log: Sender<String>,
        last: u32,
        capabilities: Vec<String>,
    }

    #[expect(clippy::too_many_arguments, reason = "imposed by the protocol")]
    #[zbus::interface(name = "org.freedesktop.Notifications")]
    impl Desktop {
        fn get_capabilities(&self) -> Vec<String> {
            self.capabilities.clone()
        }

        async fn notify(
            &mut self,
            #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
            application: &str,
            replaces: u32,
            icon: &str,
            title: &str,
            body: &str,
            actions: Vec<String>,
            hints: HashMap<String, Value<'_>>,
            timeout: i32,
        ) -> u32 {
            assert_eq!((application, icon, timeout), ("Solstice", "solstice", -1));
            assert_eq!(actions, [CLICK, ""]);
            assert_eq!(hints["desktop-entry"], Value::from("solstice"));
            let line = format!("show {title}/{body} in the place of {replaces}");
            self.log.send(line).unwrap();
            let number = if replaces == 0 {
                self.last += 1;
                self.last
            } else {
                replaces
            };
            let token = format!("click on {number}");
            Self::activation_token(&emitter, 99, "of others")
                .await
                .unwrap();
            Self::activation_token(&emitter, number, &token)
                .await
                .unwrap();
            Self::activation_token(&emitter, 98, "of others")
                .await
                .unwrap();
            Self::action_invoked(&emitter, number, CLICK).await.unwrap();
            number
        }

        fn close_notification(&self, number: u32) {
            self.log.send(format!("close {number}")).unwrap();
        }

        #[zbus(signal)]
        async fn activation_token(
            emitter: &SignalEmitter<'_>,
            number: u32,
            token: &str,
        ) -> zbus::Result<()>;

        #[zbus(signal)]
        async fn action_invoked(
            emitter: &SignalEmitter<'_>,
            number: u32,
            action: &str,
        ) -> zbus::Result<()>;
    }

    fn notification(title: &str, body: &str) -> Notification {
        Notification {
            title: title.into(),
            body: body.into(),
        }
    }

    #[test]
    fn notifications_are_shown_replaced_clicked_and_withdrawn() {
        let Some(private) = PrivateBus::start() else {
            return;
        };
        let (sender, log) = mpsc::channel();
        let service = private.bus.connect().unwrap();
        let desktop = Desktop {
            log: sender,
            last: 0,
            capabilities: vec!["body-markup".into()],
        };
        service.object_server().at(PATH, desktop).unwrap();
        service.request_name(SERVICE).unwrap();
        let (reporter, events) = Reporter::new(|| {});
        let invitation = reporter.invitation();
        let mut notifier = SystemNotifier::on(private.bus.clone(), reporter);

        notifier.notify(AskId(7), notification("Mail", "<b>one</b> & two"));
        assert_eq!(
            next(&log),
            "show Mail/&lt;b&gt;one&lt;/b&gt; &amp; two in the place of 0"
        );
        assert_eq!(next(&events), SystemEvent::NotificationClicked(AskId(7)));
        assert_eq!(invitation.take(), Some("click on 1".into()));

        notifier.notify(AskId(8), notification("Chat", ""));
        notifier.notify(AskId(7), notification("Mail", "three"));
        notifier.withdraw(AskId(7));
        notifier.withdraw(AskId(99));
        notifier.withdraw(AskId(8));
        let lines: Vec<_> = (0..4).map(|_| next(&log)).collect();
        assert_eq!(
            lines,
            [
                "show Chat/ in the place of 0",
                "show Mail/three in the place of 1",
                "close 1",
                "close 2"
            ]
        );
    }

    #[test]
    fn a_system_without_notifications_is_not_a_problem() {
        let Some(private) = PrivateBus::start() else {
            return;
        };
        let (reporter, _events) = Reporter::new(|| {});
        let mut notifier = SystemNotifier::on(private.bus.clone(), reporter);
        notifier.notify(AskId(1), notification("Lost", ""));
        notifier.withdraw(AskId(1));
    }
}
