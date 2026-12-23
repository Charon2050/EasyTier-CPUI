#![cfg(target_os = "android")]

use std::path::PathBuf;
use std::sync::Arc;

use easytier::instance::factory::{
    NativeInstanceManager, attach_mobile_tun_fd, get_mobile_tun_config,
};
use jni::JNIEnv;
use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::sys::jint;
use once_cell::sync::OnceCell;
use parking_lot::Mutex;

static JVM: OnceCell<jni::JavaVM> = OnceCell::new();
static ACTIVITY_REF: Mutex<Option<GlobalRef>> = Mutex::new(None);
static ANDROID_MANAGER: Mutex<Option<(Arc<NativeInstanceManager>, tokio::runtime::Handle)>> =
    Mutex::new(None);

pub fn register_backend(manager: Arc<NativeInstanceManager>, handle: tokio::runtime::Handle) {
    *ANDROID_MANAGER.lock() = Some((manager, handle));
}

pub async fn notify_vpn_sync(manager: &Arc<NativeInstanceManager>) {
    let ids = manager.instance_ids();
    let cfg = get_mobile_tun_config(manager.as_ref(), &ids).await;
    if cfg.addresses.is_empty() {
        call_java_stop_vpn();
    } else {
        call_java_start_vpn(&cfg.addresses, &cfg.routes, cfg.dns.as_deref(), Some(1380));
    }
}

fn call_java_start_vpn(
    ipv4_addrs: &[String],
    routes: &[String],
    dns: Option<&str>,
    mtu: Option<u32>,
) {
    let Some(jvm) = JVM.get() else { return };
    let Some(activity) = ACTIVITY_REF.lock().clone() else {
        return;
    };
    let Ok(mut env) = jvm.attach_current_thread() else {
        return;
    };
    let ipv4_csv = ipv4_addrs.join(",");
    let routes_csv = routes.join(",");
    let dns_str = dns.unwrap_or("");
    let mtu_i32 = mtu.unwrap_or(1380) as jint;

    if let (Ok(j_ipv4), Ok(j_routes), Ok(j_dns)) = (
        env.new_string(&ipv4_csv),
        env.new_string(&routes_csv),
        env.new_string(dns_str),
    ) {
        let _ = env.call_method(
            activity.as_obj(),
            "requestStartVpnFromNative",
            "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;I)V",
            &[
                JValue::Object(&JObject::from(j_ipv4)),
                JValue::Object(&JObject::from(j_routes)),
                JValue::Object(&JObject::from(j_dns)),
                JValue::Int(mtu_i32),
            ],
        );
    }
}

fn call_java_stop_vpn() {
    let Some(jvm) = JVM.get() else { return };
    let Some(activity) = ACTIVITY_REF.lock().clone() else {
        return;
    };
    let Ok(mut env) = jvm.attach_current_thread() else {
        return;
    };
    let _ = env.call_method(activity.as_obj(), "stopVpnFromNative", "()V", &[]);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_kkrainbow_easytier_EasyTierActivity_nativeRegisterActivity(
    mut env: JNIEnv,
    activity: JObject,
    files_dir: JString,
) {
    if let Ok(vm) = env.get_java_vm() {
        let _ = JVM.set(vm);
    }
    if let Ok(global) = env.new_global_ref(activity) {
        *ACTIVITY_REF.lock() = Some(global);
    }
    if let Ok(path_str) = env.get_string(&files_dir) {
        let dir = PathBuf::from(path_str.to_string_lossy().as_ref());
        crate::storage::set_android_data_dir(dir);
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_kkrainbow_easytier_EasyTierActivity_nativeOnVpnFdReady(
    _env: JNIEnv,
    _class: JClass,
    fd: jint,
) {
    let pair = ANDROID_MANAGER.lock().clone();
    if let Some((manager, handle)) = pair {
        handle.spawn(async move {
            let ids = manager.instance_ids();
            if let Err(err) = attach_mobile_tun_fd(manager.as_ref(), fd, Some(&ids)).await {
                tracing::error!("failed to attach Android TUN fd {fd}: {err:#}");
            }
        });
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_kkrainbow_easytier_EasyTierActivity_nativeOnVpnStopped(
    _env: JNIEnv,
    _class: JClass,
) {
    let pair = ANDROID_MANAGER.lock().clone();
    if let Some((manager, handle)) = pair {
        handle.spawn(async move {
            let _ = manager.retain_network_instances(&[]).await;
        });
    }
}

#[unsafe(no_mangle)]
fn android_main(android: cpui::AndroidApp) {
    easytier::utils::init_crypto_provider();
    let app = crate::ui::EasyTierApp::new_live();
    if let Some(backend) = app.backend_arc() {
        register_backend(backend.instance_manager(), backend.runtime_handle());
    }
    let options = crate::ui::window_options();
    if let Err(err) = cpui::run(android, options, app) {
        eprintln!("easytier-gui android error: {err}");
    }
}
