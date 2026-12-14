//! The television's picture settings: one round trip to `com.webos.settingsservice`, the port's half
//! of `plx_os::tv::picture`.
//!
//! **Two identities.** A read goes out anonymously, the shape the locale and sound-output reads already
//! use on the set (`super::settings_reply`). A write goes out under the application id
//! (`LSCallFromApplicationOneReply`, as `super::toast` sends), because `setSystemSettings` sits in the
//! `settings` group and the hub grants a group to the app it is declared for (`requiredPermissions`
//! in `appinfo.json`), not to an anonymous handle.
//!
//! **Blocking.** One LS2 round trip; `plx_os::tv::picture` asserts it runs off the frame thread.
//!
//! **Off-device** there is no bus and nothing here touches one: a log line and a bus failure.

use plx_os::tv::picture::{Answer, Method};

/// How long one round trip may take. Off the UI thread; a settings write that takes longer than
/// this is reported as a bus failure and the nudge is not counted as applied.
#[cfg(not(test))]
const BUDGET: std::time::Duration = std::time::Duration::from_millis(1500);

/// One call. The port's `picture` hook: `plx_os::tv::picture::{read, write}` are the doors callers use.
#[cfg(test)]
pub fn call(method: Method, _payload: &str) -> Answer {
    plx_base::eventlog::log(&format!("picture: no LS2 bus off-device: {} not sent", method.uri()));
    Answer::Bus { stage: "nobus", code: None, detail: String::new() }
}

/// The on-device arm of [`call`] above.
#[cfg(not(test))]
pub fn call(method: Method, payload: &str) -> Answer {
    use super::ls2::{self, Fail};
    let bus = |fail: Fail| match fail {
        Fail::Timeout => Answer::Bus { stage: "timeout", code: None, detail: String::new() },
        Fail::Setup { stage, code, detail } => Answer::Bus { stage, code, detail },
    };
    let registration = match ls2::register() {
        Ok(r) => r,
        Err(e) => return bus(e.into()),
    };
    let called = match method {
        Method::Get => registration.call(method.uri(), payload, BUDGET),
        Method::Set => registration.call_as_app(method.uri(), payload, plx_base::paths::app_id(), BUDGET),
    };
    match called {
        Ok(reply) => Answer::Reply(reply),
        Err(fail) => bus(fail),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_device_nothing_is_sent() {
        assert!(matches!(call(Method::Set, "{}"), Answer::Bus { stage: "nobus", .. }));
    }
}
