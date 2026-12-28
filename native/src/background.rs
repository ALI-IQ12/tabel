//! Android keeps the process foreground while a user-requested run is active.
//! Repainting is never required for time, native polling or notification actions.
use super::*;
use android_activity::AndroidApp;
use jni::{
    objects::{GlobalRef, JObject, JValue},
    JavaVM,
};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

pub(crate) struct Session {
    java: JavaVM,
    peer: GlobalRef,
    last: Option<Instant>,
    phase: i32,
}
impl Session {
    pub fn begin(activity: &AndroidApp) -> Option<Self> {
        let java = unsafe { JavaVM::from_raw(activity.vm_as_ptr().cast()) }.ok()?;
        let peer = {
            let mut e = java.attach_current_thread().ok()?;
            let owner = unsafe { JObject::from_raw(activity.activity_as_ptr().cast()) };
            let r: jni::errors::Result<GlobalRef> = e.with_local_frame(8, |env| {
                let session = env
                    .call_method(
                        &owner,
                        "startSearch",
                        "()Liq/school/timetable/SearchService$Session;",
                        &[],
                    )?
                    .l()?;
                env.new_global_ref(session)
            });
            if r.is_err() {
                let _ = e.exception_clear();
            }
            r.ok()?
        };
        Some(Self {
            java,
            peer,
            last: None,
            phase: -1,
        })
    }
    pub fn update(&mut self, a: &mut App, visible: bool) -> bool {
        let phase = match a.modal.as_str() {
            "running" => 1,
            "paused" => 2,
            "result" if !visible => 0,
            _ => -1,
        };
        if phase == self.phase
            && self
                .last
                .is_some_and(|t| t.elapsed() < Duration::from_millis(260))
        {
            return true;
        }
        self.phase = phase;
        self.last = Some(Instant::now());
        let total = a
            .pending
            .as_ref()
            .map(|s| s.school.want())
            .unwrap_or_else(|| a.a().want());
        let missing = if a.comparing {
            a.alternatives
                .iter()
                .flatten()
                .map(|(s, _)| shortage(s))
                .min()
        } else {
            a.candidate.as_ref().map(shortage)
        }
        .unwrap_or(total);
        let msg = match phase {
            0 => a.ended_by.to_owned(),
            1 => a.live_status(),
            2 => "يمكنك استئناف البحث من الإشعار".to_owned(),
            _ => String::new(),
        };
        let Ok(mut env) = self.java.attach_current_thread() else {
            return false;
        };
        let result: jni::errors::Result<i32> = env.with_local_frame(8, |e| {
            let title = e.new_string(reports::ar(msg))?;
            e.call_method(
                self.peer.as_obj(),
                "update",
                "(IIILjava/lang/String;)I",
                &[
                    JValue::Int(phase),
                    JValue::Int(total.saturating_sub(missing) as i32),
                    JValue::Int(total as i32),
                    JValue::Object(&title),
                ],
            )?
            .i()
        });
        let Ok(bits) = result else {
            let _ = env.exception_clear();
            return false;
        };
        if phase <= 0 || bits & 8 != 0 {
            return false;
        }
        a.manager.throttled = bits & 4 != 0;
        match bits & 3 {
            1 => a.pause_search(),
            2 => a.resume_search(),
            3 => {
                a.ended_by = "أوقفت البحث للمراجعة";
                a.finish_search();
            }
            _ => {}
        }
        true
    }
}

// A NativeActivity can be torn down even with its foreground service alive.
// Keep only the App and Java session, never a window, JNI local or Activity.
type Running = thread::JoinHandle<(App, Option<Session>)>;
static DETACHED: Mutex<Option<(Arc<AtomicBool>, Running)>> = Mutex::new(None);
pub(crate) fn detach(mut a: App, mut session: Session) {
    let wake = Arc::new(AtomicBool::new(false));
    let reattach = wake.clone();
    let mut slot = DETACHED.lock().unwrap();
    let job = thread::Builder::new()
        .name("jadwali-background".into())
        .stack_size(4 * 1024 * 1024)
        .spawn(move || {
            while !reattach.load(Ordering::Acquire) {
                if !session.update(&mut a, false) {
                    return (a, None);
                }
                if a.modal == "running" {
                    let end = Instant::now() + Duration::from_millis(9);
                    while a.modal == "running" && Instant::now() < end {
                        a.step();
                    }
                }
                let sleep = if a.modal == "paused" {
                    200
                } else if a.manager.throttled {
                    16
                } else {
                    3
                };
                thread::park_timeout(Duration::from_millis(sleep));
            }
            (a, Some(session))
        })
        .expect("start timetable worker");
    *slot = Some((wake, job));
}
pub(crate) fn reattach(ui: &mut Native) -> Option<Session> {
    let (flag, thread) = DETACHED.lock().unwrap().take()?;
    flag.store(true, Ordering::Release);
    thread.thread().unpark();
    let (a, session) = thread.join().ok()?;
    ui.app = a;
    ui.prepare();
    session
}
