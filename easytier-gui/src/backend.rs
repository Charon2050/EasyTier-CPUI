use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use chrono::Utc;
use cpui::Waker;
use easytier::common::config::{ConfigLoader, FileLoggerConfig, LoggingConfig, TomlConfigLoader};
use easytier::common::log;
use easytier::instance::factory::{NativeInstanceManager, native_instance_manager_with_runtime};
use easytier_core::instance::manager::ConfigFileControl;
use parking_lot::Mutex;
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::model::{
    InstanceRunState, NetworkProfile, RemoteConfigSource, RuntimeNetworkSnapshot, sha256_hex,
};
use crate::storage;

#[derive(Debug, Clone)]
pub enum BackendCommand {
    StartProfile {
        profile_id: String,
        toml_config: String,
    },
    StopProfile {
        profile_id: String,
    },
    StopAll,
    FetchRemote {
        request_id: u64,
        profile_id: Option<String>,
        url: String,
        etag: Option<String>,
        previous_sha256: Option<String>,
    },
    SyncRemoteSchedule {
        profiles: Vec<ScheduledRemote>,
    },
    SetLogLevel(String),
    #[cfg(not(target_os = "android"))]
    InstallService {
        rpc_portal: String,
        config_server: Option<String>,
        log_level: String,
    },
    #[cfg(not(target_os = "android"))]
    UninstallService,
    #[cfg(not(target_os = "android"))]
    QueryServiceStatus,
    Shutdown,
}

#[derive(Debug, Clone)]
pub struct ScheduledRemote {
    pub profile_id: String,
    pub url: String,
    pub interval_minutes: u64,
    pub last_updated_unix: Option<i64>,
    pub etag: Option<String>,
    pub content_sha256: Option<String>,
    pub running: bool,
    pub restart_on_change: bool,
}

#[derive(Debug, Clone)]
pub enum BackendEvent {
    Snapshots(HashMap<String, RuntimeNetworkSnapshot>),
    ProfileStateChanged {
        profile_id: String,
        state: InstanceRunState,
    },
    RemoteFetchSucceeded {
        request_id: u64,
        profile_id: Option<String>,
        url: String,
        toml_config: String,
        etag: Option<String>,
        sha256: String,
        changed: bool,
        auto_restart: bool,
    },
    RemoteFetchFailed {
        request_id: u64,
        profile_id: Option<String>,
        url: String,
        error: String,
    },
    ServiceStatus(String),
    Notice {
        is_error: bool,
        message: String,
    },
}

pub struct BackendHandle {
    tx: mpsc::UnboundedSender<BackendCommand>,
    inbox: Arc<Mutex<Vec<BackendEvent>>>,
    waker: Arc<Mutex<Option<Waker>>>,
    next_req_id: std::sync::atomic::AtomicU64,
    #[cfg(target_os = "android")]
    instance_manager: Arc<NativeInstanceManager>,
    #[cfg(target_os = "android")]
    runtime_handle: tokio::runtime::Handle,
}

impl BackendHandle {
    pub fn spawn(initial_log_level: &str) -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .thread_name("easytier-gui-bg")
            .build()
            .expect("failed to build Tokio runtime for EasyTier GUI");

        let runtime_handle = runtime.handle().clone();

        // Initialize file logging once
        let log_dir = storage::app_log_dir();
        let _ = std::fs::create_dir_all(&log_dir);
        let log_cfg = LoggingConfig::builder()
            .file_logger(FileLoggerConfig {
                dir: Some(log_dir.to_string_lossy().to_string()),
                level: Some(initial_log_level.to_string()),
                file: None,
                size_mb: Some(10),
                count: Some(5),
            })
            .build();
        let _ = log::init(&log_cfg, true);

        let manager = Arc::new(native_instance_manager_with_runtime(runtime_handle.clone()));
        let (tx, rx) = mpsc::unbounded_channel();
        let inbox = Arc::new(Mutex::new(Vec::new()));
        let waker: Arc<Mutex<Option<Waker>>> = Arc::new(Mutex::new(None));

        let inbox_bg = inbox.clone();
        let waker_bg = waker.clone();
        let manager_bg = manager.clone();
        let tx_bg = tx.clone();

        std::thread::Builder::new()
            .name("easytier-gui-runtime".to_string())
            .spawn(move || {
                runtime.block_on(backend_loop(manager_bg, rx, tx_bg, inbox_bg, waker_bg));
            })
            .expect("failed to spawn EasyTier backend thread");

        Self {
            tx,
            inbox,
            waker,
            next_req_id: std::sync::atomic::AtomicU64::new(1),
            #[cfg(target_os = "android")]
            instance_manager: manager,
            #[cfg(target_os = "android")]
            runtime_handle,
        }
    }

    /// Creates a lightweight inert backend used for offscreen tests and screenshot rendering.
    pub fn dummy() -> Self {
        let (tx, _rx) = mpsc::unbounded_channel();
        #[cfg(target_os = "android")]
        let (instance_manager, runtime_handle) = {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            let h = rt.handle().clone();
            let mgr = Arc::new(native_instance_manager_with_runtime(h.clone()));
            std::mem::forget(rt);
            (mgr, h)
        };
        Self {
            tx,
            inbox: Arc::new(Mutex::new(Vec::new())),
            waker: Arc::new(Mutex::new(None)),
            next_req_id: std::sync::atomic::AtomicU64::new(1),
            #[cfg(target_os = "android")]
            instance_manager,
            #[cfg(target_os = "android")]
            runtime_handle,
        }
    }

    pub fn set_waker(&self, waker: Waker) {
        *self.waker.lock() = Some(waker);
    }

    pub fn drain_events(&self) -> Vec<BackendEvent> {
        let mut guard = self.inbox.lock();
        std::mem::take(&mut *guard)
    }

    pub fn send(&self, cmd: BackendCommand) {
        let _ = self.tx.send(cmd);
    }

    pub fn start_profile(&self, profile: &NetworkProfile) {
        self.send(BackendCommand::StartProfile {
            profile_id: profile.id.clone(),
            toml_config: profile.toml_config.clone(),
        });
    }

    pub fn stop_profile(&self, profile_id: &str) {
        self.send(BackendCommand::StopProfile {
            profile_id: profile_id.to_string(),
        });
    }

    pub fn stop_all(&self) {
        self.send(BackendCommand::StopAll);
    }

    pub fn fetch_remote(
        &self,
        profile_id: Option<String>,
        url: String,
        existing: Option<&RemoteConfigSource>,
    ) -> u64 {
        let req_id = self
            .next_req_id
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.send(BackendCommand::FetchRemote {
            request_id: req_id,
            profile_id,
            url,
            etag: existing.and_then(|r| r.etag.clone()),
            previous_sha256: existing.and_then(|r| r.content_sha256.clone()),
        });
        req_id
    }

    pub fn update_remote_schedule(
        &self,
        profiles: &[NetworkProfile],
        snapshots: &HashMap<String, RuntimeNetworkSnapshot>,
    ) {
        let items = profiles
            .iter()
            .filter_map(|p| {
                let remote = p.remote.as_ref()?;
                if !remote.auto_update || remote.url.trim().is_empty() {
                    return None;
                }
                let running = snapshots.get(&p.id).is_some_and(|s| s.state.is_active());
                Some(ScheduledRemote {
                    profile_id: p.id.clone(),
                    url: remote.url.clone(),
                    interval_minutes: remote.interval_minutes.max(1),
                    last_updated_unix: remote.last_updated_unix,
                    etag: remote.etag.clone(),
                    content_sha256: remote.content_sha256.clone(),
                    running,
                    restart_on_change: remote.restart_on_change,
                })
            })
            .collect();
        self.send(BackendCommand::SyncRemoteSchedule { profiles: items });
    }

    #[cfg(target_os = "android")]
    pub fn instance_manager(&self) -> Arc<NativeInstanceManager> {
        self.instance_manager.clone()
    }

    #[cfg(target_os = "android")]
    pub fn runtime_handle(&self) -> tokio::runtime::Handle {
        self.runtime_handle.clone()
    }
}

fn push_event(
    inbox: &Arc<Mutex<Vec<BackendEvent>>>,
    waker: &Arc<Mutex<Option<Waker>>>,
    event: BackendEvent,
) {
    inbox.lock().push(event);
    if let Some(w) = waker.lock().as_ref() {
        w.wake();
    }
}

async fn backend_loop(
    manager: Arc<NativeInstanceManager>,
    mut rx: mpsc::UnboundedReceiver<BackendCommand>,
    tx_self: mpsc::UnboundedSender<BackendCommand>,
    inbox: Arc<Mutex<Vec<BackendEvent>>>,
    waker: Arc<Mutex<Option<Waker>>>,
) {
    let http_client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent(format!("EasyTier-CPUI/{}", easytier::VERSION))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());

    let mut poll_interval = tokio::time::interval(Duration::from_secs(1));
    poll_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    let mut schedule_interval = tokio::time::interval(Duration::from_secs(30));
    schedule_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    let mut scheduled_remotes: Vec<ScheduledRemote> = Vec::new();
    let mut in_flight_fetches: std::collections::HashSet<String> = std::collections::HashSet::new();

    loop {
        tokio::select! {
            maybe_cmd = rx.recv() => {
                let Some(cmd) = maybe_cmd else {
                    break;
                };
                match cmd {
                    BackendCommand::StartProfile { profile_id, toml_config } => {
                        push_event(&inbox, &waker, BackendEvent::ProfileStateChanged {
                            profile_id: profile_id.clone(),
                            state: InstanceRunState::Starting,
                        });
                        match start_instance(&manager, &profile_id, &toml_config).await {
                            Ok(()) => {
                                push_event(&inbox, &waker, BackendEvent::ProfileStateChanged {
                                    profile_id: profile_id.clone(),
                                    state: InstanceRunState::Running,
                                });
                                #[cfg(target_os = "android")]
                                crate::android::notify_vpn_sync(&manager).await;
                            }
                            Err(err) => {
                                push_event(&inbox, &waker, BackendEvent::ProfileStateChanged {
                                    profile_id,
                                    state: InstanceRunState::Error(format!("{err:#}")),
                                });
                            }
                        }
                    }
                    BackendCommand::StopProfile { profile_id } => {
                        if let Ok(uuid) = Uuid::parse_str(&profile_id) {
                            let _ = manager.delete_network_instances(vec![uuid]).await;
                        }
                        push_event(&inbox, &waker, BackendEvent::ProfileStateChanged {
                            profile_id,
                            state: InstanceRunState::Stopped,
                        });
                        #[cfg(target_os = "android")]
                        crate::android::notify_vpn_sync(&manager).await;
                    }
                    BackendCommand::StopAll => {
                        let ids = manager.instance_ids();
                        if !ids.is_empty() {
                            let _ = manager.delete_network_instances(ids.clone()).await;
                        }
                        for id in ids {
                            push_event(&inbox, &waker, BackendEvent::ProfileStateChanged {
                                profile_id: id.to_string(),
                                state: InstanceRunState::Stopped,
                            });
                        }
                        #[cfg(target_os = "android")]
                        crate::android::notify_vpn_sync(&manager).await;
                    }
                    BackendCommand::FetchRemote { request_id, profile_id, url, etag, previous_sha256 } => {
                        let client = http_client.clone();
                        let inbox_c = inbox.clone();
                        let waker_c = waker.clone();
                        tokio::spawn(async move {
                            match fetch_remote_toml(&client, &url, etag.as_deref()).await {
                                Ok(RemoteFetchOutcome::NotModified) => {
                                    push_event(&inbox_c, &waker_c, BackendEvent::RemoteFetchSucceeded {
                                        request_id,
                                        profile_id,
                                        url,
                                        toml_config: String::new(),
                                        etag,
                                        sha256: previous_sha256.unwrap_or_default(),
                                        changed: false,
                                        auto_restart: false,
                                    });
                                }
                                Ok(RemoteFetchOutcome::Updated { toml_config, etag: new_etag, sha256 }) => {
                                    let changed = previous_sha256.as_deref() != Some(sha256.as_str());
                                    push_event(&inbox_c, &waker_c, BackendEvent::RemoteFetchSucceeded {
                                        request_id,
                                        profile_id,
                                        url,
                                        toml_config,
                                        etag: new_etag,
                                        sha256,
                                        changed,
                                        auto_restart: false,
                                    });
                                }
                                Err(err) => {
                                    push_event(&inbox_c, &waker_c, BackendEvent::RemoteFetchFailed {
                                        request_id,
                                        profile_id,
                                        url,
                                        error: format!("{err:#}"),
                                    });
                                }
                            }
                        });
                    }
                    BackendCommand::SyncRemoteSchedule { profiles } => {
                        scheduled_remotes = profiles;
                        in_flight_fetches.clear();
                    }
                    BackendCommand::SetLogLevel(level) => {
                        let _ = log::set_file_level(level.as_str());
                    }
                    #[cfg(not(target_os = "android"))]
                    BackendCommand::InstallService { rpc_portal, config_server, log_level } => {
                        match install_system_service(&rpc_portal, config_server.as_deref(), &log_level) {
                            Ok(status) => {
                                push_event(&inbox, &waker, BackendEvent::ServiceStatus(status));
                                push_event(&inbox, &waker, BackendEvent::Notice {
                                    is_error: false,
                                    message: "System service installed and started".to_string(),
                                });
                            }
                            Err(err) => {
                                push_event(&inbox, &waker, BackendEvent::Notice {
                                    is_error: true,
                                    message: format!("{err:#}"),
                                });
                            }
                        }
                    }
                    #[cfg(not(target_os = "android"))]
                    BackendCommand::UninstallService => {
                        match uninstall_system_service() {
                            Ok(status) => {
                                push_event(&inbox, &waker, BackendEvent::ServiceStatus(status));
                                push_event(&inbox, &waker, BackendEvent::Notice {
                                    is_error: false,
                                    message: "System service uninstalled".to_string(),
                                });
                            }
                            Err(err) => {
                                push_event(&inbox, &waker, BackendEvent::Notice {
                                    is_error: true,
                                    message: format!("{err:#}"),
                                });
                            }
                        }
                    }
                    #[cfg(not(target_os = "android"))]
                    BackendCommand::QueryServiceStatus => {
                        let status = query_system_service_status();
                        push_event(&inbox, &waker, BackendEvent::ServiceStatus(status));
                    }
                    BackendCommand::Shutdown => {
                        let _ = manager.retain_network_instances(&[]).await;
                        manager.wait().await;
                        break;
                    }
                }
            }

            _ = poll_interval.tick() => {
                let ids = manager.instance_ids();
                if ids.is_empty() {
                    continue;
                }
                if let Ok(infos) = manager.collect_network_infos().await {
                    let mut map = HashMap::with_capacity(infos.len());
                    for (uuid, info) in infos {
                        let key = uuid.to_string();
                        let snap = RuntimeNetworkSnapshot::from_running_info(key.clone(), &info);
                        map.insert(key, snap);
                    }
                    push_event(&inbox, &waker, BackendEvent::Snapshots(map));
                }
            }

            _ = schedule_interval.tick() => {
                let now = Utc::now().timestamp();
                for item in &mut scheduled_remotes {
                    let due_secs = (item.interval_minutes.max(1) as i64) * 60;
                    let last = item.last_updated_unix.unwrap_or(0);
                    if now - last < due_secs || in_flight_fetches.contains(&item.profile_id) {
                        continue;
                    }
                    in_flight_fetches.insert(item.profile_id.clone());
                    item.last_updated_unix = Some(now);

                    let client = http_client.clone();
                    let inbox_c = inbox.clone();
                    let waker_c = waker.clone();
                    let tx_c = tx_self.clone();
                    let profile_id = item.profile_id.clone();
                    let url = item.url.clone();
                    let etag = item.etag.clone();
                    let prev_sha = item.content_sha256.clone();
                    let should_restart = item.running && item.restart_on_change;

                    tokio::spawn(async move {
                        match fetch_remote_toml(&client, &url, etag.as_deref()).await {
                            Ok(RemoteFetchOutcome::NotModified) => {
                                push_event(&inbox_c, &waker_c, BackendEvent::RemoteFetchSucceeded {
                                    request_id: 0,
                                    profile_id: Some(profile_id),
                                    url,
                                    toml_config: String::new(),
                                    etag,
                                    sha256: prev_sha.unwrap_or_default(),
                                    changed: false,
                                    auto_restart: false,
                                });
                            }
                            Ok(RemoteFetchOutcome::Updated { toml_config, etag: new_etag, sha256 }) => {
                                let changed = prev_sha.as_deref() != Some(sha256.as_str());
                                if changed && should_restart {
                                    let _ = tx_c.send(BackendCommand::StartProfile {
                                        profile_id: profile_id.clone(),
                                        toml_config: toml_config.clone(),
                                    });
                                }
                                push_event(&inbox_c, &waker_c, BackendEvent::RemoteFetchSucceeded {
                                    request_id: 0,
                                    profile_id: Some(profile_id),
                                    url,
                                    toml_config,
                                    etag: new_etag,
                                    sha256,
                                    changed,
                                    auto_restart: changed && should_restart,
                                });
                            }
                            Err(err) => {
                                push_event(&inbox_c, &waker_c, BackendEvent::RemoteFetchFailed {
                                    request_id: 0,
                                    profile_id: Some(profile_id),
                                    url,
                                    error: format!("{err:#}"),
                                });
                            }
                        }
                    });
                }
            }
        }
    }
}

async fn start_instance(
    manager: &Arc<NativeInstanceManager>,
    profile_id: &str,
    toml_config: &str,
) -> Result<()> {
    #[cfg(target_os = "windows")]
    crate::wintun_embed::ensure_wintun_dll()
        .context("failed to prepare signed wintun.dll driver")?;

    let uuid = Uuid::parse_str(profile_id).context("invalid profile UUID")?;
    let loader = TomlConfigLoader::new_from_str(toml_config)
        .context("failed to parse EasyTier TOML configuration")?;
    loader.set_id(uuid);

    // Stop any previous instance with the same UUID before starting the new one.
    if manager.instance(uuid).is_some() {
        manager
            .delete_network_instances(vec![uuid])
            .await
            .context("failed to stop existing instance")?;
    }

    manager
        .run_network_instance(loader, ConfigFileControl::STATIC_CONFIG)
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    Ok(())
}

enum RemoteFetchOutcome {
    NotModified,
    Updated {
        toml_config: String,
        etag: Option<String>,
        sha256: String,
    },
}

async fn fetch_remote_toml(
    client: &reqwest::Client,
    url: &str,
    etag: Option<&str>,
) -> Result<RemoteFetchOutcome> {
    let parsed = url::Url::parse(url.trim()).context("无效的链接格式 / Invalid URL")?;
    anyhow::ensure!(
        matches!(parsed.scheme(), "http" | "https"),
        "仅支持 HTTP / HTTPS 链接 (Only http/https URLs are supported)"
    );

    let mut req = client.get(parsed);
    if let Some(tag) = etag
        && !tag.is_empty()
    {
        req = req.header(reqwest::header::IF_NONE_MATCH, tag);
    }

    let resp = req
        .send()
        .await
        .context("远程配置请求失败 / Network error")?;
    if resp.status() == reqwest::StatusCode::NOT_MODIFIED {
        return Ok(RemoteFetchOutcome::NotModified);
    }
    let status = resp.status();
    anyhow::ensure!(
        status.is_success(),
        "HTTP {} — 无法下载远程配置",
        status.as_u16()
    );

    let new_etag = resp
        .headers()
        .get(reqwest::header::ETAG)
        .and_then(|v| v.to_str().ok())
        .map(ToOwned::to_owned);

    let body = resp
        .text()
        .await
        .context("读取远程配置内容失败 / Failed to read body")?;
    anyhow::ensure!(
        body.len() <= 2 * 1024 * 1024,
        "配置文件超过 2 MB 上限 / Config exceeds 2 MB limit"
    );

    // Validate the downloaded TOML before accepting it.
    TomlConfigLoader::new_from_str(&body)
        .context("远程文件不是有效的 EasyTier TOML 配置 / Invalid EasyTier TOML")?;

    let sha256 = sha256_hex(&body);
    Ok(RemoteFetchOutcome::Updated {
        toml_config: body.trim().to_string(),
        etag: new_etag,
        sha256,
    })
}

#[cfg(not(target_os = "android"))]
fn query_system_service_status() -> String {
    use easytier::service_manager::{Service, ServiceStatus};
    match Service::new(env!("CARGO_PKG_NAME").to_string()).and_then(|s| s.status()) {
        Ok(ServiceStatus::Running) => "Running".to_string(),
        Ok(ServiceStatus::Stopped(_)) => "Stopped".to_string(),
        Ok(ServiceStatus::NotInstalled) => "NotInstalled".to_string(),
        Err(_) => "Unknown".to_string(),
    }
}

#[cfg(not(target_os = "android"))]
fn install_system_service(
    rpc_portal: &str,
    config_server: Option<&str>,
    log_level: &str,
) -> Result<String> {
    use easytier::service_manager::{Service, ServiceInstallOptions};

    let config_dir = storage::app_data_dir().join("service-configs");
    let log_dir = storage::app_log_dir();
    std::fs::create_dir_all(&config_dir)?;
    std::fs::create_dir_all(&log_dir)?;

    let mut args: Vec<std::ffi::OsString> = vec![
        "--config-dir".into(),
        config_dir.into_os_string(),
        "--rpc-portal".into(),
        if rpc_portal.trim().is_empty() {
            "127.0.0.1:15888".into()
        } else {
            rpc_portal.trim().into()
        },
        "--file-log-level".into(),
        log_level.into(),
        "--file-log-dir".into(),
        log_dir.into_os_string(),
        "--daemon".into(),
    ];
    if let Some(cs) = config_server.filter(|s| !s.trim().is_empty()) {
        args.push("--config-server".into());
        args.push(cs.trim().into());
    }

    let exe = crate::current_exe_path();
    let service = Service::new(env!("CARGO_PKG_NAME").to_string())?;
    let _ = service.stop();
    let _ = service.uninstall();
    service.install(&ServiceInstallOptions {
        program: exe.into(),
        args,
        work_directory: storage::app_data_dir(),
        #[cfg(target_os = "macos")]
        environment: Some(vec![("HOME".to_string(), "/var/root".to_string())]),
        #[cfg(not(target_os = "macos"))]
        environment: None,
        disable_autostart: false,
        description: Some("EasyTier Mesh VPN Service".to_string()),
        display_name: Some("EasyTier Service".to_string()),
        disable_restart_on_failure: false,
    })?;
    service.start()?;
    Ok(query_system_service_status())
}

#[cfg(not(target_os = "android"))]
fn uninstall_system_service() -> Result<String> {
    use easytier::service_manager::Service;
    let service = Service::new(env!("CARGO_PKG_NAME").to_string())?;
    let _ = service.stop();
    service.uninstall()?;
    Ok(query_system_service_status())
}
