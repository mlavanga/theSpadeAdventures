//! What the app asks Android for, because neither the engine nor `NativeActivity` offers it: a screen without the bars of the system and with an
//! even pace, where the camera looks through it, whether the telephone rings, a message with a button, and whether the system has thrown the app
//! away.
//!
//! All of that is Java. None of the crates that the game uses hands Java's native interface on, so its functions are taken out of its table by
//! their places, which the specification fixes for ever: <https://docs.oracle.com/en/java/javase/21/docs/specs/jni/functions.html>. Besides the
//! same for iPhone and iPad (`ios.rs`) and two names on a Mac (`bins/thespade/src/blur.rs`) nothing in the game is `unsafe`.

#![expect(unsafe_code, reason = "Java can be reached only through pointers")]

use std::ffi::{CStr, c_char, c_void};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

use bevy::android::ANDROID_APP;
use bevy::android::android_activity::AndroidApp;
use bevy::log::warn;
use bevy::math::Rect;

use crate::away::Telephone;

/// An object, a class or a method of Java.
type Object = *mut c_void;
/// Whatever Java hands out to talk to it begins with the address of its functions.
type Table = *const *const c_void;

/// Places of the functions of a thread.
const FIND_CLASS: usize = 6;
const DESCRIBE_EXCEPTION: usize = 16;
const CLEAR_EXCEPTION: usize = 17;
const PUSH_LOCAL_FRAME: usize = 19;
const POP_LOCAL_FRAME: usize = 20;
const NEW_GLOBAL_REFERENCE: usize = 21;
const NEW_OBJECT: usize = 30;
const CLASS_OF: usize = 31;
const METHOD: usize = 33;
const CALL_FOR_OBJECT: usize = 36;
const CALL_FOR_TRUTH: usize = 39;
const CALL_FOR_NUMBER: usize = 51;
const CALL: usize = 63;
const FIELD: usize = 94;
const NUMBER: usize = 100;
const PUT_FRACTION: usize = 111;
const STATIC_METHOD: usize = 113;
const CALL_STATIC_FOR_NUMBER: usize = 131;
const NEW_STRING: usize = 163;
const HAS_EXCEPTION: usize = 228;
/// Places of the functions of the whole machine.
const ATTACH: usize = 4;
const DETACH: usize = 5;
const THREAD: usize = 6;

/// Version 1.6 of the interface, which every Android has.
const VERSION: i32 = 0x0001_0006;
/// Room for that many objects at once. The longest talk, about four holes, needs thirty-five.
const OBJECTS: i32 = 48;
/// A screen has one at each side at most.
const MOST_HOLES: i32 = 4;

/// Android 11, the first one with a controller for the bars.
const HAS_CONTROLLER: i32 = 30;
/// `WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE`
const BARS_COME_BY_SWIPE: i32 = 2;
/// The same for older ones: `SYSTEM_UI_FLAG_IMMERSIVE_STICKY`, `FULLSCREEN` and `HIDE_NAVIGATION` with the three flags for the layout.
const NO_BARS: i32 = 0x1706;

/// Pictures a second. A phone whose screen shows 120 would show one of ours now for one of them and now for two, and get hot for nothing.
const PACE: f32 = 60.0;

/// The message on the screen, `None` if Android could not show it.
static MESSAGE: OnceLock<Option<usize>> = OnceLock::new();
/// The last answer to [`ask_for_holes`].
static HOLES: Mutex<Option<Vec<Rect>>> = Mutex::new(None);
/// The last answer to [`ask_for_calls`]: `AudioManager.MODE_NORMAL`, `MODE_RINGTONE`, `MODE_IN_CALL`, `MODE_IN_COMMUNICATION` or a later one.
static MODE: AtomicI32 = AtomicI32::new(0);

/// One argument of a method.
#[derive(Clone, Copy)]
#[repr(C)]
union Value {
    object: Object,
    number: i32,
    truth: bool,
}

/// Java as one thread sees it. The objects that it hands out live as long as this.
struct Java {
    machine: *mut Table,
    thread: *mut Table,
    activity: Object,
    is_guest: bool,
}

/// The function at a place of a table.
///
/// # Safety
/// `F` has to be the type that the specification gives to this function.
unsafe fn function<F: Copy>(of: *mut Table, place: usize) -> F {
    const { assert!(size_of::<F>() == size_of::<*const c_void>()) };
    // SAFETY: the table is longer than every place above, and whoever calls answers for the type.
    unsafe { std::mem::transmute_copy(&*(*of).add(place)) }
}

impl Java {
    fn open() -> Option<Self> {
        let app = ANDROID_APP.get()?;
        let machine: *mut Table = app.vm_as_ptr().cast();
        let mut thread: *mut Table = null_mut();
        // SAFETY: the machine runs as long as the process, and a thread that Java does not know yet introduces itself first.
        unsafe {
            type Find = unsafe extern "system" fn(*mut Table, *mut *mut Table, i32) -> i32;
            type Attach = unsafe extern "system" fn(*mut Table, *mut *mut Table, *mut c_void) -> i32;
            type Push = unsafe extern "system" fn(*mut Table, i32) -> i32;
            let is_guest = function::<Find>(machine, THREAD)(machine, &mut thread, VERSION) != 0;
            if is_guest && function::<Attach>(machine, ATTACH)(machine, &mut thread, null_mut()) != 0 {
                return None;
            }
            function::<Push>(thread, PUSH_LOCAL_FRAME)(thread, OBJECTS);
            Some(Self {
                machine,
                thread,
                // Java lets go of it when it destroys the activity, and waits for the game before it does.
                activity: app.activity_as_ptr(),
                is_guest,
            })
        }
    }

    /// `None` if the last call has failed. The reason goes into the log, where Java's own ones are.
    fn unless_failed<T>(&self, result: T) -> Option<T> {
        // SAFETY: these three may be called at any time.
        unsafe {
            type Ask = unsafe extern "system" fn(*mut Table) -> u8;
            type Tell = unsafe extern "system" fn(*mut Table);
            if function::<Ask>(self.thread, HAS_EXCEPTION)(self.thread) == 0 {
                return Some(result);
            }
            function::<Tell>(self.thread, DESCRIBE_EXCEPTION)(self.thread);
            function::<Tell>(self.thread, CLEAR_EXCEPTION)(self.thread);
            None
        }
    }

    fn class(&self, name: &CStr) -> Option<Object> {
        type Find = unsafe extern "system" fn(*mut Table, *const c_char) -> Object;
        // SAFETY: the name ends with a zero.
        let class = unsafe { function::<Find>(self.thread, FIND_CLASS)(self.thread, name.as_ptr()) };
        self.unless_failed(class)
    }

    /// A method or a field by its name and its signature, found by the function at `place`.
    fn method(&self, place: usize, class: Object, name: &CStr, signature: &CStr) -> Option<Object> {
        type Find = unsafe extern "system" fn(*mut Table, Object, *const c_char, *const c_char) -> Object;
        // SAFETY: both names end with a zero, and Java itself has handed out the class.
        let method =
            unsafe { function::<Find>(self.thread, place)(self.thread, class, name.as_ptr(), signature.as_ptr()) };
        self.unless_failed(method)
    }

    /// Calls a method with the function at `place`, which is the one for `R`.
    fn call<R>(&self, place: usize, of: Object, method: Object, values: &[Value]) -> Option<R> {
        type Call<R> = unsafe extern "system" fn(*mut Table, Object, Object, *const Value) -> R;
        // SAFETY: Java has found the method with a signature that fits `R` and the values, see the callers.
        let result = unsafe { function::<Call<R>>(self.thread, place)(self.thread, of, method, values.as_ptr()) };
        self.unless_failed(result)
    }

    fn class_of(&self, object: Object) -> Option<Object> {
        type Find = unsafe extern "system" fn(*mut Table, Object) -> Object;
        // SAFETY: Java has handed out the object, and it is one.
        (!object.is_null()).then(|| unsafe { function::<Find>(self.thread, CLASS_OF)(self.thread, object) })
    }

    fn ask<R>(&self, place: usize, of: Object, name: &CStr, signature: &CStr, values: &[Value]) -> Option<R> {
        let method = self.method(METHOD, self.class_of(of)?, name, signature)?;
        self.call(place, of, method, values)
    }

    /// Changes a field that holds a fraction.
    fn put(&self, of: Object, name: &CStr, value: f32) -> Option<()> {
        type Put = unsafe extern "system" fn(*mut Table, Object, Object, f32);
        let field = self.method(FIELD, self.class_of(of)?, name, c"F")?;
        // SAFETY: Java has found this field, of this type, in the class of the object.
        unsafe { function::<Put>(self.thread, PUT_FRACTION)(self.thread, of, field, value) };
        self.unless_failed(())
    }

    /// What a field holds that is a whole number.
    fn number(&self, of: Object, name: &CStr) -> Option<i32> {
        type Get = unsafe extern "system" fn(*mut Table, Object, Object) -> i32;
        let field = self.method(FIELD, self.class_of(of)?, name, c"I")?;
        // SAFETY: Java has found this field, of this type, in the class of the object.
        let number = unsafe { function::<Get>(self.thread, NUMBER)(self.thread, of, field) };
        self.unless_failed(number)
    }

    fn object(&self, of: Object, name: &CStr, signature: &CStr, values: &[Value]) -> Option<Object> {
        self.ask(CALL_FOR_OBJECT, of, name, signature, values)
    }

    fn is(&self, of: Object, name: &CStr) -> Option<bool> {
        let truth: u8 = self.ask(CALL_FOR_TRUTH, of, name, c"()Z", &[])?;
        Some(truth != 0)
    }

    /// Calls a method that takes one number, or nothing, and gives nothing back.
    fn order(&self, of: Object, name: &CStr, number: Option<i32>) -> Option<()> {
        let signature = if number.is_some() { c"(I)V" } else { c"()V" };
        self.ask(
            CALL,
            of,
            name,
            signature,
            &[Value {
                number: number.unwrap_or(0),
            }],
        )
    }

    fn words(&self, text: &str) -> Option<Value> {
        type Make = unsafe extern "system" fn(*mut Table, *const u16, i32) -> Object;
        let text: Vec<u16> = text.encode_utf16().collect();
        let length = i32::try_from(text.len()).ok()?;
        // SAFETY: Java copies the text.
        let object = unsafe { function::<Make>(self.thread, NEW_STRING)(self.thread, text.as_ptr(), length) };
        self.unless_failed(Value { object })
    }
}

impl Drop for Java {
    fn drop(&mut self) {
        // SAFETY: it ends what `open` has begun, on the same thread, because a pointer never leaves its thread.
        unsafe {
            type Pop = unsafe extern "system" fn(*mut Table, Object) -> Object;
            type Detach = unsafe extern "system" fn(*mut Table) -> i32;
            function::<Pop>(self.thread, POP_LOCAL_FRAME)(self.thread, null_mut());
            if self.is_guest {
                function::<Detach>(self.machine, DETACH)(self.machine);
            }
        }
    }
}

/// Android lets only one thread touch what is on the screen. This returns at once.
fn on_the_screen(what: &'static str, work: impl FnOnce(&Java) -> Option<()> + Send + 'static) {
    let Some(app) = ANDROID_APP.get() else { return };
    app.run_on_java_main_thread(Box::new(move || {
        if Java::open().and_then(|java| work(&java)).is_none() {
            warn!("Android refuses: {what}");
        }
    }));
}

/// Asks for a steady pace, and takes the bars of the system off the screen. They come with a swipe from the edge and go by themselves. Android
/// forgets this now and then, for example when a message was on the screen.
pub fn take_the_screen() {
    on_the_screen("an even pace", |java| {
        const SETTINGS: &CStr = c"()Landroid/view/WindowManager$LayoutParams;";
        const TAKES_SETTINGS: &CStr = c"(Landroid/view/WindowManager$LayoutParams;)V";
        let window = java.object(java.activity, c"getWindow", c"()Landroid/view/Window;", &[])?;
        let settings = java.object(window, c"getAttributes", SETTINGS, &[])?;
        java.put(settings, c"preferredRefreshRate", PACE)?;
        java.ask(
            CALL,
            window,
            c"setAttributes",
            TAKES_SETTINGS,
            &[Value { object: settings }],
        )
    });
    on_the_screen("a screen without bars", |java| {
        let window = java.object(java.activity, c"getWindow", c"()Landroid/view/Window;", &[])?;
        if AndroidApp::sdk_version() < HAS_CONTROLLER {
            let view = java.object(window, c"getDecorView", c"()Landroid/view/View;", &[])?;
            return java.order(view, c"setSystemUiVisibility", Some(NO_BARS));
        }
        let kinds = java.class(c"android/view/WindowInsets$Type")?;
        let method = java.method(STATIC_METHOD, kinds, c"systemBars", c"()I")?;
        let bars: i32 = java.call(CALL_STATIC_FOR_NUMBER, kinds, method, &[])?;
        let controller = c"()Landroid/view/WindowInsetsController;";
        let controller = java.object(window, c"getInsetsController", controller, &[])?;
        java.order(controller, c"setSystemBarsBehavior", Some(BARS_COME_BY_SWIPE))?;
        java.order(controller, c"hide", Some(bars))
    });
}

/// Asks where the camera looks through the window. The answer comes a little later, see [`holes`].
///
/// Nobody tells the game when it changes: a phone that is turned round stays on its side, and the engine passes on nothing of what Android says
/// about the edges of the window.
pub fn ask_for_holes() {
    on_the_screen("where the camera is", |java| {
        const INSETS: &CStr = c"()Landroid/view/WindowInsets;";
        const CUTOUT: &CStr = c"()Landroid/view/DisplayCutout;";
        let window = java.object(java.activity, c"getWindow", c"()Landroid/view/Window;", &[])?;
        let view = java.object(window, c"getDecorView", c"()Landroid/view/View;", &[])?;
        // Nothing before the window is on the screen, and nothing if there is no hole in it.
        let insets = java.object(view, c"getRootWindowInsets", INSETS, &[])?;
        if insets.is_null() {
            return Some(());
        }
        let cutout = java.object(insets, c"getDisplayCutout", CUTOUT, &[])?;
        let mut holes = Vec::new();
        if !cutout.is_null() {
            let list = java.object(cutout, c"getBoundingRects", c"()Ljava/util/List;", &[])?;
            let count: i32 = java.ask(CALL_FOR_NUMBER, list, c"size", c"()I", &[])?;
            for number in 0..count.min(MOST_HOLES) {
                let hole = java.object(list, c"get", c"(I)Ljava/lang/Object;", &[Value { number }])?;
                let [left, top, right, bottom] =
                    [c"left", c"top", c"right", c"bottom"].map(|side| java.number(hole, side));
                holes.push(Rect::new(left? as f32, top? as f32, right? as f32, bottom? as f32));
            }
        }
        *HOLES.lock().unwrap_or_else(PoisonError::into_inner) = Some(holes);
        Some(())
    });
}

/// The answer to [`ask_for_holes`], once: every hole in pixels of the window.
pub fn holes() -> Option<Vec<Rect>> {
    HOLES.lock().unwrap_or_else(PoisonError::into_inner).take()
}

/// Asks whether the telephone rings or somebody talks. Whoever hears a call has no need to know who it is, so Android wants no permission for this.
/// The answer comes a little later, see [`telephone`].
pub fn ask_for_calls() {
    on_the_screen("whether the telephone rings", |java| {
        const FIND: &CStr = c"(Ljava/lang/String;)Ljava/lang/Object;";
        let sound = java.object(java.activity, c"getSystemService", FIND, &[java.words("audio")?])?;
        // A device without any sound has none.
        if !sound.is_null() {
            MODE.store(
                java.ask(CALL_FOR_NUMBER, sound, c"getMode", c"()I", &[])?,
                Ordering::Relaxed,
            );
        }
        Some(())
    });
}

/// The last answer to [`ask_for_calls`]. A telephone that rings without a sound says so only when somebody takes the call.
pub fn telephone() -> Telephone {
    match MODE.load(Ordering::Relaxed) {
        1 => Telephone::Rings,
        2 | 3 => Telephone::Talks,
        _ => Telephone::Rests,
    }
}

/// Shows a message with a button that closes it.
pub fn tell(title: &'static str, text: String, button: String) {
    on_the_screen("a message", move |java| {
        let show = || -> Option<usize> {
            type New = unsafe extern "system" fn(*mut Table, Object, Object, *const Value) -> Object;
            type Keep = unsafe extern "system" fn(*mut Table, Object) -> Object;
            const TAKES_WORDS: &CStr = c"(Ljava/lang/CharSequence;)Landroid/app/AlertDialog$Builder;";
            const TAKES_TRUTH: &CStr = c"(Z)Landroid/app/AlertDialog$Builder;";
            const TAKES_BUTTON: &CStr = c"(Ljava/lang/CharSequence;Landroid/content/DialogInterface$OnClickListener;)Landroid/app/AlertDialog$Builder;";
            let class = java.class(c"android/app/AlertDialog$Builder")?;
            let make = java.method(METHOD, class, c"<init>", c"(Landroid/content/Context;)V")?;
            let around = [Value { object: java.activity }];
            // SAFETY: the method is the constructor of this class that takes a context, and an activity is one.
            let builder =
                unsafe { function::<New>(java.thread, NEW_OBJECT)(java.thread, class, make, around.as_ptr()) };
            let builder = java.unless_failed(builder)?;
            java.object(builder, c"setTitle", TAKES_WORDS, &[java.words(title)?])?;
            java.object(builder, c"setMessage", TAKES_WORDS, &[java.words(&text)?])?;
            java.object(builder, c"setCancelable", TAKES_TRUTH, &[Value { truth: false }])?;
            // Nobody listens to the button. It closes the message all the same.
            let button = [java.words(&button)?, Value { object: null_mut() }];
            java.object(builder, c"setPositiveButton", TAKES_BUTTON, &button)?;
            let dialog = java.object(builder, c"show", c"()Landroid/app/AlertDialog;", &[])?;
            // SAFETY: Java has just handed it out. It is kept for the other threads, and never given back, because the app ends with it.
            Some(unsafe { function::<Keep>(java.thread, NEW_GLOBAL_REFERENCE)(java.thread, dialog) } as usize)
        };
        let _ = MESSAGE.set(show());
        MESSAGE.get().copied().flatten().map(|_| ())
    });
}

/// Whether the message of [`tell`] is on the screen, or `None` as long as Android has not come to it.
pub fn is_told() -> Option<bool> {
    let dialog = *MESSAGE.get()?;
    let is_shown = |dialog| Java::open()?.is(dialog as Object, c"isShowing");
    Some(dialog.and_then(is_shown).unwrap_or(false))
}

/// Whether Android has thrown the activity away.
pub fn is_gone() -> bool {
    let questions = [c"isDestroyed", c"isFinishing"];
    Java::open().is_some_and(|java| {
        questions
            .iter()
            .any(|question| java.is(java.activity, question) == Some(true))
    })
}

/// Closes the app and takes it out of the list of those that were used last.
pub fn close() {
    on_the_screen("to close the app", |java| {
        java.order(java.activity, c"finishAndRemoveTask", None)
    });
}
