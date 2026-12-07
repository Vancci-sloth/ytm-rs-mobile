//! The app's Android `Context`, for the parts of the core that call Android's Java APIs
//! (cpal, to open the audio output). Kotlin hands it over once, before `api::start`.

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
