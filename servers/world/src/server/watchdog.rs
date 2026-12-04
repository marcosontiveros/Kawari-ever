//! TODO: Debugging aid for a server tick freeze, remove once found.
//!
//! The server tick marks which step it's on. If it stops making progress for a while,
//! a separate thread logs the last step it reached, which is where it got stuck.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// How long the tick can go without progress before we report it.
const STALL_THRESHOLD: Duration = Duration::from_secs(10);

static LAST_PROGRESS_MS: AtomicU64 = AtomicU64::new(0);
static LAST_STAGE: Mutex<&'static str> = Mutex::new("not started");
/// Which message was being handled, when the last stage is "handling a message".
static LAST_MESSAGE: Mutex<String> = Mutex::new(String::new());

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// Records that the server tick reached `stage`.
pub fn stage(stage: &'static str) {
    if let Ok(mut last_stage) = LAST_STAGE.lock() {
        *last_stage = stage;
    }
    LAST_PROGRESS_MS.store(now_ms(), Ordering::Relaxed);
}

/// Records that the server started handling `msg`.
pub fn stage_message(msg: &crate::ToServer) {
    let name = format!("{msg:?}");
    let end = name
        .find(|c: char| !c.is_alphanumeric() && c != '_')
        .unwrap_or(name.len());
    if let Ok(mut last_message) = LAST_MESSAGE.lock() {
        last_message.clear();
        last_message.push_str(&name[..end]);
    }
    stage("handling a message");
}

/// Starts the thread that reports a stalled server tick.
pub fn spawn() {
    stage("starting");

    std::thread::spawn(|| {
        let mut last_reported_ms = 0;
        loop {
            std::thread::sleep(Duration::from_secs(5));

            let last_progress_ms = LAST_PROGRESS_MS.load(Ordering::Relaxed);
            let stalled_for = Duration::from_millis(now_ms().saturating_sub(last_progress_ms));
            if stalled_for < STALL_THRESHOLD {
                continue;
            }

            // Report once per stall, then remind every 30 seconds.
            if last_reported_ms == last_progress_ms && stalled_for.as_secs() % 30 >= 5 {
                continue;
            }
            last_reported_ms = last_progress_ms;

            let stage = LAST_STAGE.lock().map(|x| *x).unwrap_or("unknown");
            let message = LAST_MESSAGE.lock().map(|x| x.clone()).unwrap_or_default();
            tracing::error!(
                "WATCHDOG: The server tick has been stuck for {} seconds! Last step reached: {stage} (last message: {message})",
                stalled_for.as_secs()
            );
        }
    });
}
