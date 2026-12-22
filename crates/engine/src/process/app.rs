use super::switches::{Switch, is_list, join};
use crate::engine::options::Wake;
use crate::strings::{owned, string};
use cef::{
    App, BrowserProcessHandler, CefString, CommandLine, ImplApp, ImplBrowserProcessHandler,
    ImplCommandLine, WrapApp, WrapBrowserProcessHandler, rc::Rc, wrap_app,
    wrap_browser_process_handler,
};
use std::sync::Arc;
use std::time::Duration;

wrap_app! {
    pub(crate) struct Application {
        switches: Arc<Vec<Switch>>,
        wake: Wake,
    }

    impl App {
        fn on_before_command_line_processing(
            &self,
            process_type: Option<&CefString>,
            command_line: Option<&mut CommandLine>,
        ) {
            // Other processes receive the switches they need from the browser process.
            if let (Some(line), "") = (command_line, string(process_type).as_str()) {
                apply(&self.switches, line);
            }
        }

        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> {
            Some(MessagePump::new(self.wake.clone()))
        }
    }
}

wrap_browser_process_handler! {
    struct MessagePump {
        wake: Wake,
    }

    impl BrowserProcessHandler {
        fn on_schedule_message_pump_work(&self, delay_ms: i64) {
            self.wake.after(Duration::from_millis(delay_ms.max(0).unsigned_abs()));
        }

        // A second launch is dealt with before Chromium starts; if one gets here anyway, it must
        // not open a window of its own.
        fn on_already_running_app_relaunch(
            &self,
            _command_line: Option<&mut CommandLine>,
            _current_directory: Option<&CefString>,
        ) -> std::os::raw::c_int {
            1
        }
    }
}

fn apply(switches: &[Switch], line: &CommandLine) {
    for (name, value) in switches {
        let key = CefString::from(name.as_str());
        let Some(value) = value else {
            line.append_switch(Some(&key));
            continue;
        };
        let value = if is_list(name) {
            join(&owned(&line.switch_value(Some(&key))), value)
        } else {
            value.clone()
        };
        // Chromium keeps the first value of a switch.
        line.remove_switch(Some(&key));
        line.append_switch_with_value(Some(&key), Some(&value.as_str().into()));
    }
}
