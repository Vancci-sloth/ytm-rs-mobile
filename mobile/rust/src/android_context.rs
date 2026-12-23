//! The app's Android `Context`, for the parts of the core that call Android's Java APIs
//! (cpal, to open the audio output; Wi-Fi's multicast lock, to find speakers). Kotlin hands it over once, before `api::start`.

use jni::JNIEnv;
use jni::objects::{JClass, JObject};

#[unsafe(no_mangle)]
pub extern "system" fn Java_expo_modules_ytmcore_CoreNative_initAndroidContext(env: JNIEnv, _class: JClass, context: JObject) {
    static DONE: std::sync::Once = std::sync::Once::new();
    DONE.call_once(|| {
        let vm = match env.get_java_vm() {
            Ok(vm) => vm,
            Err(e) => return log::error!("no Java VM: {e}"),
        };
        // Kept for the life of the process, as ndk-context expects.
        let context = match env.new_global_ref(context) {
            Ok(c) => c,
            Err(e) => return log::error!("no global reference to the context: {e}"),
        };
        let raw = context.as_obj().as_raw();
        std::mem::forget(context);
        // SAFETY: a live Java VM and a global reference that is never released.
        unsafe { ndk_context::initialize_android_context(vm.get_java_vm_pointer().cast(), raw.cast()) };
    });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_expo_modules_ytmcore_CoreNative_onNetworkChanged(
    _env: JNIEnv,
    _class: JClass,
    metered: jni::sys::jboolean,
    cellular: jni::sys::jboolean,
    down_kbps: jni::sys::jint,
) {
    crate::proxy::set_network_state(metered != 0, cellular != 0, down_kbps.max(0) as u32);
}

/// Gives back to the phone the memory already freed that the allocator keeps at hand.
#[unsafe(no_mangle)]
pub extern "system" fn Java_expo_modules_ytmcore_CoreNative_giveBack(_env: JNIEnv, _class: JClass) {
    unsafe extern "C" {
        fn mallopt(option: std::ffi::c_int, value: std::ffi::c_int) -> std::ffi::c_int;
    }
    /// All of it, which Android has from its version 14 on.
    const PURGE_ALL: std::ffi::c_int = -104;
    const PURGE: std::ffi::c_int = -101;
    // SAFETY: no pointers go in, and an Android without the option answers 0 and does nothing.
    unsafe {
        if mallopt(PURGE_ALL, 0) == 0 {
            mallopt(PURGE, 0);
        }
    }
}

/// Takes (`on`) or lets go of Wi-Fi's multicast lock: without it Android drops the
/// multicast answers speakers give to the search for them (`destination::discover`).
pub(crate) fn multicast_lock(on: bool) -> Result<(), String> {
    static LOCK: std::sync::Mutex<Option<jni::objects::GlobalRef>> = std::sync::Mutex::new(None);
    let ctx = ndk_context::android_context();
    if ctx.context().is_null() {
        return Err("no context yet".into());
    }
    // SAFETY: the Java VM `initAndroidContext` kept, alive for the life of the process.
    let vm = unsafe { jni::JavaVM::from_raw(ctx.vm().cast()) }.map_err(|e| e.to_string())?;
    let mut env = vm.attach_current_thread().map_err(|e| e.to_string())?;
    let mut held = LOCK.lock().unwrap();
    let result = (|| -> jni::errors::Result<()> {
        if held.is_none() {
            if !on {
                return Ok(());
            }
            // SAFETY: the global reference `initAndroidContext` never releases.
            let context = unsafe { JObject::from_raw(ctx.context().cast()) };
            let app = env.call_method(&context, "getApplicationContext", "()Landroid/content/Context;", &[])?.l()?;
            let wifi = env.new_string("wifi")?;
            let manager = env.call_method(&app, "getSystemService", "(Ljava/lang/String;)Ljava/lang/Object;", &[(&wifi).into()])?.l()?;
            let tag = env.new_string("ytm-rs speakers")?;
            let lock = env.call_method(&manager, "createMulticastLock", "(Ljava/lang/String;)Landroid/net/wifi/WifiManager$MulticastLock;", &[(&tag).into()])?.l()?;
            // One hold, however many times it's turned on.
            env.call_method(&lock, "setReferenceCounted", "(Z)V", &[false.into()])?;
            *held = Some(env.new_global_ref(lock)?);
        }
        if let Some(lock) = held.as_ref() {
            env.call_method(lock, if on { "acquire" } else { "release" }, "()V", &[])?;
        }
        Ok(())
    })();
    if result.is_err() && env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
    result.map_err(|e| e.to_string())
}
