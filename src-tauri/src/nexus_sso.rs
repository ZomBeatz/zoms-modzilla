//! Signing in with Nexus Mods (their "SSO"), the way Nexus Mods asks public apps to connect.
//!
//! Nexus Mods only allows personal API keys while an app is being tested. A public app is
//! registered with Nexus Mods, which gives it a short name (a "slug"); with it, the person
//! signs in on nexusmods.com and allows the app, and Nexus Mods hands the app an API key of its
//! own for that person (which they can take back any time on the website).
//!
//! How it goes (Nexus Mods' SSO, protocol 2):
//! 1. Open a websocket to `wss://sso.nexusmods.com` and send `{"id": <uuid>, "token": null, "protocol": 2}`.
//! 2. Nexus Mods answers with a `connection_token`; keep it to reconnect after a dropped line.
//! 3. Open `https://www.nexusmods.com/sso?id=<uuid>&application=<slug>` in the browser.
//! 4. Once the person allows it, the key arrives on the socket as `data.api_key`.
//!
//! The key then goes the same way as a pasted one (checked, then kept in `api-key` or the
//! keyring); it never reaches the page.

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::Notify;
use tokio_tungstenite::tungstenite::Message;

/// The short name Nexus Mods gives Zom's Modzilla when it registers the app. Put it here once
/// Nexus Mods sends it (or build with `MODZILLA_NEXUS_SLUG` set). Empty: sign-in isn't ready yet,
/// and only testers' personal keys work.
pub const APP_SLUG: &str = "";

/// Nexus Mods' SSO server.
pub const SOCKET: &str = "wss://sso.nexusmods.com";

/// How long to wait for the person to allow it on the website.
const WAIT: Duration = Duration::from_secs(10 * 60);
/// Tries to reconnect after a dropped line, before giving up.
const RECONNECTS: u32 = 5;

/// The app's slug, if Nexus Mods has given one.
pub fn slug() -> Option<&'static str> {
    option_env!("MODZILLA_NEXUS_SLUG").map(str::trim).filter(|s| !s.is_empty()).or(Some(APP_SLUG).filter(|s| !s.is_empty()))
}

/// A slug is a short plain name; anything else would be a mistake when filling it in.
pub fn good_slug(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// A random version 4 UUID, for this sign-in only.
pub fn new_id() -> String {
    let mut b = [0u8; 16];
    // Linux only (like the rest of the app): the kernel's random numbers.
    if std::fs::File::open("/dev/urandom").and_then(|mut f| std::io::Read::read_exact(&mut f, &mut b)).is_err() {
        // Never expected; fall back to the clock and the process, which still never repeats here.
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
        b[..16].copy_from_slice(&(t ^ ((std::process::id() as u128) << 64)).to_le_bytes());
    }
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

/// The page on nexusmods.com where the person allows Zom's Modzilla.
pub fn page_url(id: &str, slug: &str) -> String {
    let mut u = url::Url::parse("https://www.nexusmods.com/sso").unwrap();
    u.query_pairs_mut().append_pair("id", id).append_pair("application", slug);
    u.to_string()
}

/// The first message on the socket (and, with the token, after a reconnect).
pub fn hello(id: &str, token: Option<&str>) -> String {
    json!({ "id": id, "token": token, "protocol": 2 }).to_string()
}

/// What a message from Nexus Mods says.
#[derive(Debug, PartialEq, Eq)]
pub enum Said {
    /// Connected; keep this to reconnect.
    Token(String),
    /// The person allowed it: their key for Zom's Modzilla.
    Key(String),
    /// Nexus Mods said no.
    Error(String),
    /// Anything else (ignored).
    Other,
}

pub fn read(text: &str) -> Said {
    let Ok(v) = serde_json::from_str::<Value>(text) else { return Said::Other };
    if v.get("success").and_then(Value::as_bool) == Some(false) {
        let why = v.get("error").and_then(Value::as_str).filter(|s| !s.trim().is_empty()).unwrap_or("Nexus Mods didn't allow the sign-in.");
        return Said::Error(why.chars().take(300).collect());
    }
    let data = v.get("data");
    if let Some(k) = data.and_then(|d| d.get("api_key")).and_then(Value::as_str).map(str::trim).filter(|k| !k.is_empty()) {
        return Said::Key(k.to_string());
    }
    if let Some(t) = data.and_then(|d| d.get("connection_token")).and_then(Value::as_str).filter(|t| !t.is_empty()) {
        return Said::Token(t.to_string());
    }
    Said::Other
}

// ---------- one sign-in at a time ----------

static CURRENT: Mutex<Option<Arc<Notify>>> = Mutex::new(None);

/// Start a new sign-in, stopping any one still waiting. The handle stops this one.
pub fn begin() -> Arc<Notify> {
    let n = Arc::new(Notify::new());
    if let Some(old) = CURRENT.lock().unwrap().replace(n.clone()) {
        old.notify_one();
    }
    n
}

/// Stop the sign-in that's waiting, if any.
pub fn cancel() {
    if let Some(n) = CURRENT.lock().unwrap().take() {
        n.notify_one();
    }
}

/// Done with this sign-in (it's no longer the one to cancel).
pub fn finish(n: &Arc<Notify>) {
    let mut cur = CURRENT.lock().unwrap();
    if cur.as_ref().is_some_and(|c| Arc::ptr_eq(c, n)) {
        *cur = None;
    }
}

/// Connect to `socket`, say hello and wait for the person to allow it. `ready` is called once,
/// when Nexus Mods has answered (that's when the browser page can open). Gives the key.
pub async fn wait_for_key(socket: &str, id: &str, stop: Arc<Notify>, ready: impl FnOnce()) -> Result<String, String> {
    let work = async {
        let mut ready = Some(ready);
        let mut token: Option<String> = None;
        let mut drops = 0u32;
        loop {
            match talk(socket, id, &mut token, &mut ready).await {
                Ok(key) => return Ok(key),
                Err(Stop::Refused(why)) => return Err(why),
                Err(Stop::Dropped(why)) => {
                    drops += 1;
                    // Before Nexus Mods ever answered there's nothing to pick up again.
                    if token.is_none() || drops > RECONNECTS {
                        return Err(format!("Couldn't reach Nexus Mods to sign in ({why}). Check the connection and try again."));
                    }
                    tokio::time::sleep(Duration::from_secs(2)).await;
                }
            }
        }
    };
    tokio::select! {
        r = work => r,
        _ = stop.notified() => Err("Sign-in stopped.".into()),
        _ = tokio::time::sleep(WAIT) => Err("Signing in took too long. Try again, and allow Zom's Modzilla on the Nexus Mods page that opens.".into()),
    }
}

enum Stop {
    Refused(String),
    Dropped(String),
}

/// The secure connection's settings, with the system's certificates. The crypto backend is
/// named outright: two are built into the app (one comes with the updater), and rustls won't
/// guess between them.
pub fn tls() -> Result<Arc<rustls::ClientConfig>, String> {
    let mut roots = rustls::RootCertStore::empty();
    let found = rustls_native_certs::load_native_certs();
    let (added, _) = roots.add_parsable_certificates(found.certs);
    if added == 0 {
        return Err("This computer has no certificates to check Nexus Mods' secure connection with.".into());
    }
    let c = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(Arc::new(c))
}

async fn talk(socket: &str, id: &str, token: &mut Option<String>, ready: &mut Option<impl FnOnce()>) -> Result<String, Stop> {
    let connector = if socket.starts_with("wss:") { Some(tokio_tungstenite::Connector::Rustls(tls().map_err(Stop::Refused)?)) } else { None };
    let (mut ws, _) = tokio_tungstenite::connect_async_tls_with_config(socket, None, false, connector).await.map_err(|e| Stop::Dropped(e.to_string()))?;
    ws.send(Message::Text(hello(id, token.as_deref()).into())).await.map_err(|e| Stop::Dropped(e.to_string()))?;
    // Nexus Mods closes quiet connections; a ping now and then keeps it open.
    let mut ping = tokio::time::interval(Duration::from_secs(30));
    ping.tick().await;
    loop {
        tokio::select! {
            _ = ping.tick() => {
                ws.send(Message::Ping(Vec::new().into())).await.map_err(|e| Stop::Dropped(e.to_string()))?;
            }
            m = ws.next() => {
                let text = match m {
                    None => return Err(Stop::Dropped("the connection closed".into())),
                    Some(Err(e)) => return Err(Stop::Dropped(e.to_string())),
                    Some(Ok(Message::Text(t))) => t.to_string(),
                    Some(Ok(Message::Close(_))) => return Err(Stop::Dropped("the connection closed".into())),
                    Some(Ok(_)) => continue,
                };
                match read(&text) {
                    Said::Token(t) => {
                        *token = Some(t);
                        if let Some(f) = ready.take() {
                            f();
                        }
                    }
                    Said::Key(k) => {
                        let _ = ws.close(None).await;
                        return Ok(k);
                    }
                    Said::Error(why) => return Err(Stop::Refused(why)),
                    Said::Other => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    #[test]
    fn makes_a_version_4_uuid() {
        let a = new_id();
        assert_eq!(a.len(), 36);
        assert_eq!(&a[14..15], "4");
        assert!(matches!(&a[19..20], "8" | "9" | "a" | "b"));
        assert_ne!(a, new_id());
    }

    #[test]
    fn builds_the_page_and_the_hello() {
        assert_eq!(page_url("abc", "zoms-modzilla"), "https://www.nexusmods.com/sso?id=abc&application=zoms-modzilla");
        let h: Value = serde_json::from_str(&hello("abc", None)).unwrap();
        assert_eq!(h, json!({ "id": "abc", "token": null, "protocol": 2 }));
        let h: Value = serde_json::from_str(&hello("abc", Some("t1"))).unwrap();
        assert_eq!(h["token"], "t1");
        assert!(good_slug("zoms-modzilla") && good_slug("abc_1"));
        assert!(!good_slug("") && !good_slug("a b") && !good_slug("x&y=z"));
    }

    #[test]
    fn reads_what_nexus_mods_sends() {
        assert_eq!(read(r#"{"success":true,"data":{"connection_token":"X5Sj"},"error":null}"#), Said::Token("X5Sj".into()));
        assert_eq!(read(r#"{"success":true,"data":{"api_key":" key123 "},"error":null}"#), Said::Key("key123".into()));
        assert_eq!(read(r#"{"success":false,"data":null,"error":"Invalid application"}"#), Said::Error("Invalid application".into()));
        assert_eq!(read("not json"), Said::Other);
        assert_eq!(read(r#"{"success":true,"data":{}}"#), Said::Other);
    }

    /// A stand-in for Nexus Mods' SSO server on 127.0.0.1. Each connection gets `script` run:
    /// it sees the hello and gives what to send back, and whether to close after.
    async fn stand_in(script: fn(usize, Value) -> (Vec<String>, bool)) -> (String, tokio::task::JoinHandle<Vec<Value>>) {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = format!("ws://{}", l.local_addr().unwrap());
        let h = tokio::spawn(async move {
            let mut hellos = Vec::new();
            for n in 0..3 {
                let Ok(Ok((s, _))) = tokio::time::timeout(Duration::from_secs(5), l.accept()).await else { break };
                let mut ws = tokio_tungstenite::accept_async(s).await.unwrap();
                let Some(Ok(Message::Text(t))) = ws.next().await else { break };
                let hi: Value = serde_json::from_str(&t).unwrap();
                hellos.push(hi.clone());
                let (send, close) = script(n, hi);
                for m in send {
                    ws.send(Message::Text(m.into())).await.unwrap();
                }
                if close {
                    let _ = ws.close(None).await;
                } else {
                    // Keep it open until the app closes it.
                    while let Some(Ok(_)) = ws.next().await {}
                    break;
                }
            }
            hellos
        });
        (addr, h)
    }

    #[tokio::test]
    async fn gets_the_key_once_the_person_allows_it() {
        let (addr, server) = stand_in(|_, _| (vec![r#"{"success":true,"data":{"connection_token":"tok"},"error":null}"#.into(), r#"{"success":true,"data":{"api_key":"the-key"},"error":null}"#.into()], false)).await;
        let opened = Arc::new(Mutex::new(0));
        let o = opened.clone();
        let key = wait_for_key(&addr, "id-1", Arc::new(Notify::new()), move || *o.lock().unwrap() += 1).await.unwrap();
        assert_eq!(key, "the-key");
        assert_eq!(*opened.lock().unwrap(), 1);
        let hellos = server.await.unwrap();
        assert_eq!(hellos[0], json!({ "id": "id-1", "token": null, "protocol": 2 }));
    }

    #[tokio::test]
    async fn picks_up_again_with_the_token_after_a_dropped_line() {
        let (addr, server) = stand_in(|n, _| match n {
            0 => (vec![r#"{"success":true,"data":{"connection_token":"tok"},"error":null}"#.into()], true),
            _ => (vec![r#"{"success":true,"data":{"api_key":"k2"},"error":null}"#.into()], false),
        })
        .await;
        let opened = Arc::new(Mutex::new(0));
        let o = opened.clone();
        let key = wait_for_key(&addr, "id-2", Arc::new(Notify::new()), move || *o.lock().unwrap() += 1).await.unwrap();
        assert_eq!(key, "k2");
        // The browser page opens once, not again on the reconnect.
        assert_eq!(*opened.lock().unwrap(), 1);
        let hellos = server.await.unwrap();
        assert_eq!(hellos[1]["token"], "tok");
        assert_eq!(hellos[1]["id"], "id-2");
    }

    #[tokio::test]
    async fn says_why_when_nexus_mods_says_no() {
        let (addr, _server) = stand_in(|_, _| (vec![r#"{"success":false,"data":null,"error":"Unknown application"}"#.into()], false)).await;
        let e = wait_for_key(&addr, "id-3", Arc::new(Notify::new()), || {}).await.unwrap_err();
        assert_eq!(e, "Unknown application");
    }

    #[tokio::test]
    async fn stops_when_asked() {
        let (addr, _server) = stand_in(|_, _| (vec![r#"{"success":true,"data":{"connection_token":"tok"},"error":null}"#.into()], false)).await;
        let stop = begin();
        let s2 = stop.clone();
        let h = tokio::spawn(async move { wait_for_key(&addr, "id-4", s2, || {}).await });
        tokio::time::sleep(Duration::from_millis(200)).await;
        cancel();
        assert_eq!(h.await.unwrap().unwrap_err(), "Sign-in stopped.");
        finish(&stop);
    }

    /// Against the real server (run by hand: `cargo test -- --ignored live_sso`): the secure
    /// connection works and Nexus Mods answers the hello with a token. No key is asked for.
    #[test]
    fn sets_up_the_secure_connection() {
        // Building it never panics over which crypto backend to use.
        let c = tls().unwrap();
        assert!(!c.crypto_provider().cipher_suites.is_empty());
    }

    #[tokio::test]
    #[ignore]
    async fn live_sso_answers_with_a_token() {
        let (mut ws, _) = tokio_tungstenite::connect_async_tls_with_config(SOCKET, None, false, Some(tokio_tungstenite::Connector::Rustls(tls().unwrap()))).await.expect("connects over TLS");
        ws.send(Message::Text(hello(&new_id(), None).into())).await.unwrap();
        let m = tokio::time::timeout(Duration::from_secs(15), ws.next()).await.expect("an answer").unwrap().unwrap();
        let Message::Text(t) = m else { panic!("{m:?}") };
        assert!(matches!(read(&t), Said::Token(_)), "{t}");
        let _ = ws.close(None).await;
    }

    #[tokio::test]
    async fn gives_up_when_nexus_mods_cant_be_reached() {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = format!("ws://{}", l.local_addr().unwrap());
        drop(l);
        let e = wait_for_key(&addr, "id-5", Arc::new(Notify::new()), || {}).await.unwrap_err();
        assert!(e.starts_with("Couldn't reach Nexus Mods"), "{e}");
    }
}
