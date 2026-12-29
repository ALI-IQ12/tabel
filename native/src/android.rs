use crate::{
    native::Download,
    render::Fonts,
    viewport::{Insets, Touch, Viewport},
    Native,
};
use android_activity::{
    input::{InputEvent, KeyAction, Keycode, MotionAction},
    AndroidApp, InputStatus, MainEvent, PollEvent, WindowManagerFlags,
};
use jni::{
    errors::Result as Jr,
    objects::{JObject, JString, JValue},
    JNIEnv, JavaVM,
};
use ndk::{configuration::UiModeNight, hardware_buffer_format::HardwareBufferFormat};
use std::time::{Duration, Instant};
fn mime_type(d: &Download) -> &'static str {
    match d.name.split('.').last().unwrap_or("") {
        "pdf" => "application/pdf",
        "json" => "application/json",
        "csv" => "text/csv",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        _ => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    }
}
fn create_document(e: &mut JNIEnv, activity: &JObject, d: &Download) -> Jr<()> {
    let action = e.new_string("android.intent.action.CREATE_DOCUMENT")?;
    let intent = e.new_object(
        "android/content/Intent",
        "(Ljava/lang/String;)V",
        &[(&action).into()],
    )?;
    let category = e.new_string("android.intent.category.OPENABLE")?;
    e.call_method(
        &intent,
        "addCategory",
        "(Ljava/lang/String;)Landroid/content/Intent;",
        &[(&category).into()],
    )?;
    let mime = e.new_string(mime_type(d))?;
    e.call_method(
        &intent,
        "setType",
        "(Ljava/lang/String;)Landroid/content/Intent;",
        &[(&mime).into()],
    )?;
    let key = e.new_string("android.intent.extra.TITLE")?;
    let name = e.new_string(&d.name)?;
    e.call_method(
        &intent,
        "putExtra",
        "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
        &[(&key).into(), (&name).into()],
    )?;
    e.call_method(
        activity,
        "startActivityForResult",
        "(Landroid/content/Intent;I)V",
        &[(&intent).into(), JValue::Int(42)],
    )?;
    Ok(())
}
fn write_document(e: &mut JNIEnv, cr: &JObject, uri: &JObject, d: &Download) -> Jr<()> {
    let os = e
        .call_method(
            cr,
            "openOutputStream",
            "(Landroid/net/Uri;)Ljava/io/OutputStream;",
            &[uri.into()],
        )?
        .l()?;
    let result = (|| -> Jr<()> {
        for block in d.data.chunks(65536) {
            let bytes = e.auto_local(e.byte_array_from_slice(block)?);
            e.call_method(&os, "write", "([B)V", &[(&*bytes).into()])?;
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = e.exception_clear();
    }
    e.call_method(&os, "close", "()V", &[])?;
    result
}
fn store(e: &mut JNIEnv, a: &JObject, d: &Download) -> Jr<()> {
    let mime = mime_type(d);
    let cr = e
        .call_method(
            a,
            "getContentResolver",
            "()Landroid/content/ContentResolver;",
            &[],
        )?
        .l()?;
    let dir = e
        .get_static_field(
            "android/provider/MediaStore$Downloads",
            "EXTERNAL_CONTENT_URI",
            "Landroid/net/Uri;",
        )?
        .l()?;
    let values = e.new_object("android/content/ContentValues", "()V", &[])?;
    for (key, value) in [
        ("_display_name", d.name.as_str()),
        ("mime_type", mime),
        ("relative_path", "Download/Jadwali"),
        ("is_pending", "1"),
    ] {
        let k = e.new_string(key)?;
        let v = e.new_string(value)?;
        e.call_method(
            &values,
            "put",
            "(Ljava/lang/String;Ljava/lang/String;)V",
            &[(&k).into(), (&v).into()],
        )?;
    }
    let uri = e
        .call_method(
            &cr,
            "insert",
            "(Landroid/net/Uri;Landroid/content/ContentValues;)Landroid/net/Uri;",
            &[(&dir).into(), (&values).into()],
        )?
        .l()?;
    write_document(e, &cr, &uri, d)?;
    let k = e.new_string("is_pending")?;
    let value = e.new_string("0")?;
    e.call_method(&values, "clear", "()V", &[])?;
    e.call_method(
        &values,
        "put",
        "(Ljava/lang/String;Ljava/lang/String;)V",
        &[(&k).into(), (&value).into()],
    )?;
    e.call_method(
        &cr,
        "update",
        "(Landroid/net/Uri;Landroid/content/ContentValues;Ljava/lang/String;[Ljava/lang/String;)I",
        &[
            (&uri).into(),
            (&values).into(),
            (&JObject::null()).into(),
            (&JObject::null()).into(),
        ],
    )?;
    if d.view {
        let s = e.new_string("android.intent.action.VIEW")?;
        let intent = e.new_object(
            "android/content/Intent",
            "(Ljava/lang/String;)V",
            &[(&s).into()],
        )?;
        let t = e.new_string(mime)?;
        e.call_method(
            &intent,
            "setDataAndType",
            "(Landroid/net/Uri;Ljava/lang/String;)Landroid/content/Intent;",
            &[(&uri).into(), (&t).into()],
        )?;
        e.call_method(
            &intent,
            "addFlags",
            "(I)Landroid/content/Intent;",
            &[JValue::Int(1)],
        )?;
        e.call_method(
            a,
            "startActivity",
            "(Landroid/content/Intent;)V",
            &[(&intent).into()],
        )?;
    }
    Ok(())
}
fn pick_backup(e: &mut JNIEnv, activity: &JObject) -> Jr<()> {
    let action = e.new_string("android.intent.action.OPEN_DOCUMENT")?;
    let intent = e.new_object(
        "android/content/Intent",
        "(Ljava/lang/String;)V",
        &[(&action).into()],
    )?;
    let category = e.new_string("android.intent.category.OPENABLE")?;
    e.call_method(
        &intent,
        "addCategory",
        "(Ljava/lang/String;)Landroid/content/Intent;",
        &[(&category).into()],
    )?;
    // Some file providers identify JSON as plain text or binary. Validate the
    // format and schema in backup::load before enabling the restore button.
    let mime = e.new_string("*/*")?;
    e.call_method(
        &intent,
        "setType",
        "(Ljava/lang/String;)Landroid/content/Intent;",
        &[(&mime).into()],
    )?;
    e.call_method(
        activity,
        "startActivityForResult",
        "(Landroid/content/Intent;I)V",
        &[(&intent).into(), JValue::Int(41)],
    )?;
    Ok(())
}
enum BackupInput {
    Text(String),
    Problem(&'static str),
}
fn import(
    e: &mut JNIEnv,
    activity: &JObject,
    clipboard: bool,
    initial: bool,
) -> Jr<Option<BackupInput>> {
    if clipboard {
        let raw = e
            .call_method(activity, "clipboardBackup", "()Ljava/lang/String;", &[])?
            .l()?;
        if !raw.is_null() {
            let value: String = e.get_string(&JString::from(raw))?.into();
            return Ok(Some(BackupInput::Text(value)));
        }
    }
    // Android can recreate the activity while DocumentsUI is in front.
    // A returned document takes precedence over the original launch intent.
    let picked = e
        .call_method(activity, "takeDocument", "()Landroid/net/Uri;", &[])?
        .l()?;
    let uri = if initial && !clipboard && picked.is_null() {
        let intent = e
            .call_method(activity, "getIntent", "()Landroid/content/Intent;", &[])?
            .l()?;
        e.call_method(&intent, "getData", "()Landroid/net/Uri;", &[])?
            .l()?
    } else {
        picked
    };
    if uri.is_null() {
        return Ok(None);
    }
    let scheme = JString::from(
        e.call_method(&uri, "getScheme", "()Ljava/lang/String;", &[])?
            .l()?,
    );
    let s: String = e.get_string(&scheme)?.into();
    if s != "content" {
        return Ok(Some(BackupInput::Problem(
            "اختر ملف النسخة من «استعادة نسخة احتياطية».",
        )));
    }
    let cr = e
        .call_method(
            activity,
            "getContentResolver",
            "()Landroid/content/ContentResolver;",
            &[],
        )?
        .l()?;
    let stream = e
        .call_method(
            cr,
            "openInputStream",
            "(Landroid/net/Uri;)Ljava/io/InputStream;",
            &[(&uri).into()],
        )?
        .l()?;
    if stream.is_null() {
        return Ok(Some(BackupInput::Problem(
            "تعذّرت قراءة الملف المحدد. تأكد من توفره على الجهاز.",
        )));
    }
    let bytes = e.new_byte_array(16384)?;
    let read = (|| -> Jr<BackupInput> {
        let mut result = Vec::new();
        let mut chunk = [0i8; 16384];
        loop {
            let n = e
                .call_method(&stream, "read", "([B)I", &[(&bytes).into()])?
                .i()?;
            if n <= 0 {
                break;
            }
            if result.len() + n as usize > 15_000_000 {
                return Ok(BackupInput::Problem("حجم الملف يتجاوز ١٥ ميغابايت."));
            }
            e.get_byte_array_region(&bytes, 0, &mut chunk[..n as usize])?;
            result.extend(chunk[..n as usize].iter().map(|&x| x as u8));
        }
        Ok(match String::from_utf8(result) {
            Ok(data) => BackupInput::Text(data),
            Err(_) => {
                BackupInput::Problem("ترميز الملف غير مدعوم. اختر ملف JSON الأصلي بترميز UTF-8.")
            }
        })
    })();
    if read.is_err() {
        let _ = e.exception_clear();
    }
    e.call_method(&stream, "close", "()V", &[])?;
    Ok(Some(read?))
}
// Android's text editor owns composition and selection. There is no
// NativeActivity resume event when a dialog closes. Only poll while editing,
// and never redraw the schedule on an idle input poll.
fn close_search(app: &AndroidApp, ui: &mut Native) {
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.unwrap();
    let mut env = vm.attach_current_thread().unwrap();
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let result: Jr<()> = env.with_local_frame(4, |env| {
        let obj = env
            .call_method(&activity, "closeSearchInput", "()Ljava/lang/String;", &[])?
            .l()?;
        if !obj.is_null() {
            let text = JString::from(obj);
            let value: String = env.get_string(&text)?.into();
            ui.live_query(&value);
        }
        Ok(())
    });
    if result.is_err() {
        let _ = env.exception_clear();
    }
}
fn system_editor(app: &AndroidApp, ui: &mut Native, opened: &mut bool) -> bool {
    let Some(request) = ui.edit_request() else {
        return false;
    };
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.unwrap();
    let mut env = vm.attach_current_thread().unwrap();
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let result: Jr<Option<String>> = env.with_local_frame(12, |env| {
        if !*opened {
            let title = env.new_string(&request.label)?;
            let value = env.new_string(&request.value)?;
            env.call_method(
                &activity,
                "requestText",
                "(Ljava/lang/String;Ljava/lang/String;IZ)V",
                &[
                    JValue::Object(&title),
                    JValue::Object(&value),
                    JValue::Int(request.kind as i32),
                    JValue::Bool(ui.dark() as u8),
                ],
            )?;
            *opened = true;
            return Ok(None);
        }
        let result = env
            .call_method(&activity, "takeText", "()Ljava/lang/String;", &[])?
            .l()?;
        if result.is_null() {
            return Ok(None);
        }
        let text = JString::from(result);
        let value: String = env.get_string(&text)?.into();
        Ok(Some(value))
    });
    match result {
        Ok(None) => return false,
        Ok(Some(text)) => {
            if let Some(live) = text.strip_prefix('2') {
                return ui.live_query(live);
            }
            ui.finish_edit(text.strip_prefix('1'));
        }
        Err(_) => {
            let _ = env.exception_clear();
            ui.finish_edit(None);
            ui.message("تعذّر فتح محرّر النص في أندرويد.");
        }
    }
    *opened = false;
    true
}

fn system(
    app: &AndroidApp,
    ui: &mut Native,
    initial: bool,
    resumed: bool,
    focused: bool,
    saving: &mut Option<Download>,
) {
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.unwrap();
    let mut env = vm.attach_current_thread().unwrap();
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let result: Jr<()> = env.with_local_frame(48, |env| {
        if ui.exit {
            ui.exit = false;
            env.call_method(&activity, "finish", "()V", &[])?;
        }
        if std::mem::take(&mut ui.request_picker) {
            pick_backup(env, &activity)?;
        }
        if initial || resumed || focused || ui.request_import {
            let clipboard = ui.request_import;
            ui.request_import = false;
            let input = match import(env, &activity, clipboard, initial) {
                Ok(value) => value,
                Err(_) => {
                    let _ = env.exception_clear();
                    ui.message("تعذّر فتح النسخة. اختر ملف JSON مباشرة من «استعادة نسخة احتياطية» لمنح إذن القراءة.");
                    return Ok(());
                }
            };
            match input {
                Some(BackupInput::Text(s)) if s.len() > 15_000_000 =>
                    ui.message("حجم النسخة يتجاوز ١٥ ميغابايت."),
                Some(BackupInput::Text(s)) => ui.import(&s),
                Some(BackupInput::Problem(message)) => ui.message(message),
                None if clipboard => ui.message("لم أجد نسخة في الحافظة. انسخ نص JSON أو اختر الملف من الاستعادة."),
                None => {}
            }
        }
        if resumed {
            if let Some(d) = saving.take() {
                let uri = env
                    .call_method(&activity, "takeDestination", "()Landroid/net/Uri;", &[])?
                    .l()?;
                if !uri.is_null() {
                    let scheme = JString::from(
                        env.call_method(&uri, "getScheme", "()Ljava/lang/String;", &[])?
                            .l()?,
                    );
                    if env.get_string(&scheme)?.to_bytes() == b"content" {
                        let cr = env
                            .call_method(
                                &activity,
                                "getContentResolver",
                                "()Landroid/content/ContentResolver;",
                                &[],
                            )?
                            .l()?;
                        write_document(env, &cr, &uri, &d)?;
                        ui.message("حُفظ الملف في المكان الذي اخترته");
                    } else {
                        ui.message("تعذّر الحفظ في الموقع المحدد");
                    }
                }
            }
        }
        if let Some(d) = ui.outgoing.take() {
            if d.view {
                store(env, &activity, &d)?;
                ui.message("حُفظ الملف في التنزيلات داخل مجلد Jadwali")
            } else {
                create_document(env, &activity, &d)?;
                *saving = Some(d);
            }
        }
        Ok(())
    });
    if result.is_err() {
        let _ = env.exception_clear();
        ui.message("تعذر فتح الملف أو حفظه. تحقّق من التنزيلات.")
    }
}
// NativeActivity draws into a surface that may extend behind status, gesture
// and navigation bars. Re-read geometry after resume, cutout and rotation.
fn set_status_icons(app: &AndroidApp, dark: bool) {
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.unwrap();
    let mut env = vm.attach_current_thread().unwrap();
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    if env
        .call_method(
            &activity,
            "setDarkStatusIcons",
            "(Z)V",
            &[JValue::Bool(dark as u8)],
        )
        .is_err()
    {
        let _ = env.exception_clear();
    }
}

fn safe_insets(app: &AndroidApp, width: usize, height: usize) -> Insets {
    let rect = app.content_rect();
    let content = Insets::for_content(
        width,
        height,
        [rect.left, rect.top, rect.right, rect.bottom],
    );
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.unwrap();
    let mut env = vm.attach_current_thread().unwrap();
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let result: Jr<Insets> = env.with_local_frame(12, |e| {
        let window = e
            .call_method(&activity, "getWindow", "()Landroid/view/Window;", &[])?
            .l()?;
        let view = e
            .call_method(window, "getDecorView", "()Landroid/view/View;", &[])?
            .l()?;
        let insets = e
            .call_method(
                &view,
                "getRootWindowInsets",
                "()Landroid/view/WindowInsets;",
                &[],
            )?
            .l()?;
        if insets.is_null() {
            return Ok(content);
        }
        let cutout = e
            .call_method(
                &insets,
                "getDisplayCutout",
                "()Landroid/view/DisplayCutout;",
                &[],
            )?
            .l()?;
        // All three queries exist at minSdk 29. Stable values prevent the
        // controls from jumping when a transient system bar appears.
        let mut edge = |side: &str| -> Jr<usize> {
            let stable = e
                .call_method(&insets, format!("getStableInset{side}"), "()I", &[])?
                .i()?;
            let visible = e
                .call_method(&insets, format!("getSystemWindowInset{side}"), "()I", &[])?
                .i()?;
            let notch = if cutout.is_null() {
                0
            } else {
                e.call_method(&cutout, format!("getSafeInset{side}"), "()I", &[])?
                    .i()?
            };
            Ok(stable.max(visible).max(notch).max(0) as usize)
        };
        let measured = Insets {
            left: edge("Left")?,
            top: edge("Top")?,
            right: edge("Right")?,
            bottom: edge("Bottom")?,
        };
        Ok(measured.union(content))
    });
    if result.is_err() {
        let _ = env.exception_clear();
    }
    result.unwrap_or(content)
}
fn migrate(app: &AndroidApp, local: &crate::storage::LocalStore) -> Result<Option<String>, String> {
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.unwrap();
    let mut env = vm.attach_current_thread().unwrap();
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let result: Jr<Option<String>> = env.with_local_frame(8, |e| {
        let raw = e
            .call_method(&activity, "legacyBackup", "()Ljava/lang/String;", &[])?
            .l()?;
        if raw.is_null() {
            return Ok(None);
        }
        let value: String = e.get_string(&JString::from(raw))?.into();
        Ok(Some(value))
    });
    if result.is_err() {
        let _ = env.exception_clear();
    }
    let Some(raw) = result.map_err(|_| "تعذر فتح قاعدة البيانات القديمة")?
    else {
        return Ok(None);
    };
    let data = crate::backup::load(&raw)?;
    let json = serde_json::to_string(&data).map_err(|_| "تعذر تحويل البيانات")?;
    local
        .save(&json, Some(&raw))
        .map_err(|_| "لا توجد مساحة كافية لنقل البيانات")?;
    Ok(Some(json))
}
#[no_mangle]
fn android_main(app: AndroidApp) {
    let local = crate::storage::LocalStore::new(&app.internal_data_path().unwrap());
    let mut status = String::new();
    let saved = match local.read() {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => match migrate(&app, &local) {
            Ok(None) => String::new(),
            Ok(Some(data)) => {
                status = "تم نقل بيانات المدرسة من الإصدار السابق".into();
                data
            }
            Err(reason) => {
                status = format!("{reason}. احتفظنا بالأصل. استعد نسخة JSON من النسخ الاحتياطية.");
                let mut empty = crate::model::Store::default();
                empty.school = crate::model::School::empty();
                empty.sample = false;
                serde_json::to_string(&empty).unwrap()
            }
        },
        Err(_) => {
            status = "تعذرت قراءة بيانات الهاتف".into();
            String::new()
        }
    };
    let mut ui = Native::new(&saved);
    if !status.is_empty() {
        ui.message(&status);
    }
    if !saved.is_empty() && ui.load_failed {
        if let Ok(recovery) = local.previous() {
            ui.import(&recovery)
        }
    }
    let mut session = crate::background::reattach(&mut ui);
    let mut unavailable = false;
    let mut fonts = Fonts::default();
    let (mut shown, mut quit, mut draw, mut first) = (false, false, true, true);
    let (mut viewport, mut touch) = (Viewport::default(), None::<Touch>);
    let mut deadline = None::<Instant>;
    let mut previous_toast = String::new();
    let mut last_motion = 0_i64;
    let mut speed = (0_f32, 0_f32);
    let mut held = None::<(String, Instant)>;
    let mut repeated = false;
    let mut glide = None::<Instant>;
    let mut insets = None;
    let mut dark_status = None;
    let mut entered = None::<Instant>;
    let mut last_page = ui.app.page.clone();
    let mut last_progress = Instant::now();
    let mut keep_awake = false;
    let mut saving = None;
    let mut editing = false;
    let mut active = false;
    let mut has_window = false;
    let mut last_present = Instant::now();
    while !quit {
        let mut inputs = false;
        let mut resumed = false;
        let mut focused = false;
        let timeout = if (entered.is_some() || glide.is_some()) && shown {
            // Account for software rendering and buffer presentation in
            // the frame budget instead of adding 16 ms after every draw.
            Some(Duration::from_micros(16667).saturating_sub(last_present.elapsed()))
        } else if held.is_some() && shown {
            Some(Duration::from_millis(32))
        } else if editing && shown {
            Some(Duration::from_millis(if ui.inline_search() {
                32
            } else {
                80
            }))
        } else if (ui.busy() || ui.auto_trial()) && (shown || session.is_some()) {
            Some(Duration::from_millis(if ui.app.manager.throttled {
                18
            } else if shown {
                1
            } else {
                4
            }))
        } else if session.is_some() {
            Some(Duration::from_millis(180))
        } else {
            deadline
                .into_iter()
                .chain(ui.review_data.as_ref().and_then(|w| w.deadline))
                .min()
                .map(|d| d.saturating_duration_since(Instant::now()))
        };
        app.poll_events(timeout, |event| {
            if let PollEvent::Main(ev) = event {
                match ev {
                    MainEvent::Resume { .. } => {
                        active = true;
                        dark_status = None;
                        insets = None;
                        resumed = true;
                        draw = true;
                    }
                    MainEvent::InitWindow { .. } => {
                        has_window = true;
                        insets = None;
                        draw = true;
                        if let Some(win) = app.native_window() {
                            let _ = win.set_buffers_geometry(
                                0,
                                0,
                                Some(HardwareBufferFormat::R8G8B8A8_UNORM),
                            );
                        }
                    }
                    MainEvent::TerminateWindow { .. } => has_window = false,
                    MainEvent::Pause => active = false,
                    MainEvent::Destroy => quit = true,
                    MainEvent::InputAvailable => inputs = true,
                    MainEvent::GainedFocus => {
                        focused = true;
                        draw = true;
                        insets = None;
                    }
                    MainEvent::RedrawNeeded { .. }
                    | MainEvent::WindowResized { .. }
                    | MainEvent::ConfigChanged { .. }
                    | MainEvent::ContentRectChanged { .. }
                    | MainEvent::InsetsChanged { .. } => {
                        insets = None;
                        draw = true;
                    }
                    _ => {}
                }
            }
        });
        if quit {
            if let Some(mut active) = session.take() {
                if matches!(ui.app.modal.as_str(), "running" | "paused") {
                    crate::background::detach(std::mem::take(&mut ui.app), active);
                } else {
                    active.update(&mut ui.app, false);
                }
            }
            break;
        }
        shown = active && has_window;
        ui.search_visibility(shown);
        if !shown {
            glide = None;
            touch = None;
            held = None;
        }
        if inputs {
            if let Ok(mut events) = app.input_events_iter() {
                while events.next(|event| {
                    if ui.inline_search() {
                        // A tap on a live result must work on the first press.
                        // Let Rust own the upcoming gesture after detaching the IME.
                        if matches!(&event,InputEvent::MotionEvent(ev) if ev.action()==MotionAction::Down)
                            || matches!(&event,InputEvent::KeyEvent(ev) if ev.key_code()==Keycode::Back && ev.action()==KeyAction::Up) {
                            if editing {close_search(&app,&mut ui);}
                            ui.finish_edit(None);
                            editing=false;
                            draw=true;
                            if matches!(&event,InputEvent::KeyEvent(_)){return InputStatus::Handled;}
                        } else {return InputStatus::Unhandled;}
                    }
                    if editing || ui.edit_request().is_some() {
                        return InputStatus::Unhandled;
                    }
                    match event {
                        InputEvent::MotionEvent(ev) if ev.pointer_count() > 0 => {
                            if ev.pointer_count() != 1 {
                                touch = None;
                                held = None;
                                glide = None;
                                return InputStatus::Handled;
                            }
                            let pt = ev.pointer_at_index(0);
                            let Some((x, y)) = viewport.point(pt.x(), pt.y()) else {
                                touch = None;
                                held = None;
                                return InputStatus::Unhandled;
                            };
                            match ev.action() {
                                MotionAction::Down => {
                                    repeated = false;
                                    held = if glide.is_none() {
                                        ui.hold_at(x, y).map(|a| {
                                            let delay =
                                                if a.starts_with("hold:") { 500 } else { 420 };
                                            (a, Instant::now() + Duration::from_millis(delay))
                                        })
                                    } else {
                                        None
                                    };
                                    touch = Some(Touch::down(x, y, glide.take().is_some()));
                                    speed = (0., 0.);
                                    last_motion = ev.event_time();
                                }
                                MotionAction::Move => {
                                    if held
                                        .as_ref()
                                        .is_some_and(|(a, _)| ui.hold_at(x, y).as_ref() != Some(a))
                                    {
                                        held = None;
                                    }
                                    if let Some(gesture) = touch.as_mut() {
                                        if let Some((dx, dy)) =
                                            gesture.advance(x, y, ui.width > 0.5 && ui.height > 0.5)
                                        {
                                            held = None; // NDK motion timestamps use nanoseconds, independent of render delays.
                                            let dt = (ev.event_time() - last_motion) as f32 * 1e-9;
                                            if dt > 0. {
                                                let velocity = |d: f32, v: f32| {
                                                    if dt > 0.10 {
                                                        0.
                                                    } else {
                                                        0.35 * v
                                                            + 0.65 * (d / dt).clamp(-3800., 3800.)
                                                    }
                                                };
                                                speed =
                                                    (velocity(dx, speed.0), velocity(dy, speed.1));
                                            }
                                            last_motion = ev.event_time();
                                            let old = (ui.x, ui.y);
                                            ui.drag(dx, dy);
                                            draw |= old != (ui.x, ui.y);
                                        }
                                    }
                                }
                                MotionAction::Up => {
                                    // A slow frame may deliver Up just before the timer runs.
                                    if let Some((action, _)) = held.take() {
                                        if action.starts_with("hold:")
                                            && ev.event_time() - last_motion >= 500_000_000
                                            && touch
                                                .as_ref()
                                                .and_then(|g| g.tap_origin(x, y))
                                                .is_some()
                                            && ui.hold_at(x, y).as_ref() == Some(&action)
                                        {
                                            ui.dispatch(&action);
                                            repeated = true;
                                            draw = true;
                                        }
                                    }
                                    if repeated {
                                        touch = None;
                                        repeated = false;
                                    }
                                    if let Some(mut gesture) = touch.take() {
                                        if let Some(start) = gesture.tap_origin(x, y) {
                                            ui.release_tap(start, (x, y));
                                            draw = true;
                                        } else {
                                            // On a busy frame Android can coalesce Move events.
                                            // Consume the final displacement even on a short flick.
                                            if let Some((dx, dy)) = gesture.advance(
                                                x,
                                                y,
                                                ui.width > 0.5 && ui.height > 0.5,
                                            ) {
                                                let before = (ui.x, ui.y);
                                                ui.drag(dx, dy);
                                                draw |= before != (ui.x, ui.y);
                                            }
                                            if !ui.app.db.still
                                                && ev.event_time() - last_motion < 85_000_000
                                                && speed.0.abs().max(speed.1.abs()) > 170.
                                            {
                                                glide = Some(Instant::now());
                                            }
                                        }
                                    }
                                }
                                MotionAction::Cancel => {
                                    touch = None;
                                    held = None;
                                }
                                _ => {}
                            }
                        }
                        InputEvent::KeyEvent(e) if e.key_code() == Keycode::Back => {
                            if e.action() == KeyAction::Up {
                                held = None;
                                touch = None;
                                glide = None;
                                ui.dispatch("back");
                                draw = true
                            }
                        }
                        _ => return InputStatus::Unhandled,
                    }
                    InputStatus::Handled
                }) {}
            }
        }
        if shown && ui.edit_request().is_some() {
            glide = None;
            touch = None;
            held = None;
            draw |= system_editor(&app, &mut ui, &mut editing);
        }
        if let Some(start) = glide {
            let dt = start.elapsed().as_secs_f32().min(0.05);
            if dt >= 0.001 {
                let prev = (ui.x, ui.y);
                let decay = (-6.4 * dt).exp();
                let distance = (1. - decay) / 6.4;
                ui.drag(distance * speed.0, distance * speed.1);
                speed = (speed.0 * decay, speed.1 * decay);
                let changed = prev != (ui.x, ui.y);
                draw |= changed;
                glide = (changed && speed.0.abs().max(speed.1.abs()) > 28.).then(Instant::now);
            }
        }
        if let Some((action, next)) = &mut held {
            if shown && !editing && touch.is_some() && Instant::now() >= *next {
                ui.dispatch(action);
                repeated = true;
                draw = true;
                if action.starts_with("hold:") {
                    // Fire once, consume the release and never tap the new sheet.
                    held = None;
                    touch = None;
                } else {
                    *next = Instant::now() + Duration::from_millis(100);
                }
            }
        }
        if shown && ui.advance_walk(Instant::now()) {
            draw = true;
        }
        if shown && ui.auto_trial() {
            ui.tick();
            draw |= !ui.auto_trial();
        }
        if ui.app.modal == "running" && session.is_none() && !unavailable && shown {
            session = crate::background::Session::begin(&app);
            unavailable = session.is_none();
        }
        if let Some(service) = session.as_mut() {
            let before = ui.app.modal.clone();
            if !service.update(&mut ui.app, shown) {
                session = None;
                unavailable = matches!(ui.app.modal.as_str(), "running" | "paused");
            }
            if before != ui.app.modal {
                ui.prepare_review();
                ui.invalidate_page();
                ui.y = 0.;
                draw = true;
            }
        }
        if unavailable && !shown && ui.app.modal == "running" {
            ui.dispatch("pause");
            ui.message("تعذّر تشغيل الخدمة. احتفظنا بأفضل نتيجة، اضغط استئناف.");
        }
        if !matches!(ui.app.modal.as_str(), "running" | "paused") {
            unavailable = false;
        }
        if (shown || session.is_some()) && ui.busy() {
            // A bounded slice keeps input responsive. A solver attempt does
            // not need to repaint the entire phone screen.
            let until = Instant::now() + Duration::from_millis(8);
            for _ in 0..12 {
                ui.tick();
                if !ui.busy() || Instant::now() >= until {
                    break;
                }
            }
            if !ui.busy() || last_progress.elapsed() >= Duration::from_millis(150) {
                draw = true;
                last_progress = Instant::now();
            }
        }
        let searching = shown && ui.app.modal == "running";
        if searching != keep_awake {
            let flag = WindowManagerFlags::KEEP_SCREEN_ON;
            let clear = WindowManagerFlags::empty();
            if searching {
                app.set_window_flags(flag, clear)
            } else {
                app.set_window_flags(clear, flag)
            }
            keep_awake = searching;
        }
        if (shown || resumed || focused)
            && (first
                || focused
                || resumed
                || ui.exit
                || ui.outgoing.is_some()
                || ui.request_import
                || ui.request_picker)
        {
            system(&app, &mut ui, first, resumed, focused, &mut saving);
            first = false;
            draw = true
        }
        if ui.recover {
            ui.recover = false;
            match local.previous() {
                Ok(s) => ui.import(&s),
                Err(_) => ui.message("لا توجد نسخة طوارئ سابقة"),
            };
            draw = true
        }
        if ui.dirty() {
            if local.save(&ui.snapshot(), ui.emergency.as_deref()).is_ok() {
                ui.saved()
            } else {
                ui.message("تعذّر حفظ البيانات على الهاتف")
            }
        }
        if deadline.is_some_and(|t| Instant::now() >= t) {
            ui.dismiss();
            deadline = None;
            draw = true
        }
        if last_page != ui.app.page {
            last_page = ui.app.page.clone();
            entered = (!ui.app.db.still).then(Instant::now);
        }
        let reveal = if let Some(start) = entered {
            draw = true;
            let progress = start.elapsed().as_secs_f32() / 0.15;
            if progress >= 1. || ui.app.db.still {
                entered = None;
                0.
            } else {
                (1. - progress).powi(2)
            }
        } else {
            0.
        };
        if shown && draw {
            last_present = Instant::now();
            if let Some(win) = app.native_window() {
                let w = win.width() as f32;
                let h = win.height() as f32;
                if w < 1. || h < 1. {
                    continue;
                }
                let density = app.config().density().unwrap_or(160) as f32 / 160.;
                let (width, height) = (w as usize, h as usize);
                let edges = *insets.get_or_insert_with(|| safe_insets(&app, width, height));
                let Some(next) = Viewport::new(width, height, density, edges) else {
                    continue;
                };
                if viewport != next {
                    glide = None;
                    touch = None;
                    held = None;
                }
                viewport = next;
                ui.system_dark = app.config().ui_mode_night() == UiModeNight::Yes;
                let mut img = viewport.render(&mut ui, &mut fonts);
                let icons = viewport.dark_status_icons(&img);
                if dark_status != Some(icons) {
                    set_status_icons(&app, icons);
                    dark_status = Some(icons);
                }
                if reveal > 0. && ui.app.modal.is_empty() {
                    let top = 62. * viewport.scale;
                    if let Some(rect) = tiny_skia::Rect::from_xywh(
                        0.,
                        top,
                        img.width() as f32,
                        img.height() as f32 - top - 93. * viewport.scale,
                    ) {
                        let mut paint = tiny_skia::Paint::default();
                        let [r, g, b] = if ui.dark() {
                            [0, 0, 0]
                        } else {
                            [245, 246, 251]
                        };
                        paint.set_color_rgba8(r, g, b, (105. * reveal) as u8);
                        img.fill_rect(rect, &paint, tiny_skia::Transform::identity(), None);
                    }
                }
                if ui.toast != previous_toast {
                    previous_toast.clone_from(&ui.toast);
                    deadline = (!ui.toast.is_empty()).then(|| {
                        Instant::now()
                            + Duration::from_secs(if ui.toast.chars().count() > 46 { 6 } else { 3 })
                    })
                }
                if let Ok(mut buf) = win.lock(None) {
                    if let Some(lines) = buf.lines() {
                        // A cropped glyph at the viewport edge must never be stretched across the navigation bar.
                        let pad = viewport.navigation_row(&img);
                        for (y, dst) in lines.take(height).enumerate() {
                            let src = if y >= viewport.top + viewport.height {
                                pad.as_slice()
                            } else {
                                viewport.row(&img, y)
                            };
                            if dst.len() < width * 4 {
                                continue;
                            }
                            // RGBA8888. Write only visible pixels, never padding.
                            let left = viewport.left * 4;
                            let right = left + src.len();
                            // The destination may be uninitialized. Initialize the
                            // whole visible scanline before allowing any reads.
                            for (v, c) in dst[..left].iter_mut().zip(src[..4].iter().cycle()) {
                                v.write(*c);
                            }
                            unsafe {
                                std::ptr::copy_nonoverlapping(
                                    src.as_ptr(),
                                    dst[left..right].as_mut_ptr().cast::<u8>(),
                                    src.len(),
                                );
                            }
                            for (v, c) in dst[right..width * 4]
                                .iter_mut()
                                .zip(src[src.len() - 4..].iter().cycle())
                            {
                                v.write(*c);
                            }
                        }
                    }
                    draw = false;
                };
                ui.recycle_frame(img);
            }
        }
    }
}
