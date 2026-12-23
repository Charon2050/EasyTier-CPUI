pub mod connection;
pub mod dialogs;
pub mod editor;
pub mod empty_state;
pub mod sidebar;
pub mod widgets;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;

use chrono::Utc;
use cpui::{App, AppControl, Bitmap, FileDialog, IconName, Options, Side, Style, Ui, Window};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use cpui_desktop::SingleInstance;

use crate::backend::{BackendCommand, BackendEvent, BackendHandle};
use crate::i18n::{Language, tr};
use crate::model::{
    AppSettings, InstanceRunState, NetworkProfile, ProfileEditorState, RemoteConfigSource,
    RuntimeNetworkSnapshot, TrafficHistory, UPDATE_INTERVAL_MINS,
};
use crate::storage;
use crate::theme::{ThemeMode, dark_theme, light_theme};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use crate::tray::{TrayAction, TrayController};
use crate::ui::connection::{ConnectionAction, ConnectionViewState, render_connection_panel};
use crate::ui::dialogs::{
    DialogOutcome, PasteDialogState, RemoteImportDialogState, render_paste_dialog,
    render_remote_import_dialog, render_settings_dialog,
};
use crate::ui::editor::{EditorAction, EditorTab, render_editor_panel};
use crate::ui::empty_state::{EmptyAction, render_empty_state};
use crate::ui::sidebar::{SidebarAction, render_sidebar};
use crate::ui::widgets::{state_badge_info, window_caption_controls};

const MOBILE_BREAKPOINT: f32 = 760.0;
const LOGO_PNG: &[u8] = include_bytes!("../../icons/icon.png");
const WINDOW_ICON_PNG: &[u8] = include_bytes!("../../icons/window.png");

pub fn window_options() -> Options {
    let mut opts = Options::new("EasyTier")
        .app_id("cn.easytier.gui")
        .size(1120, 740)
        .min_size(360, 560)
        .themes(light_theme(), dark_theme());
    #[cfg(target_os = "windows")]
    {
        opts = opts.decorations(false);
    }
    if let Ok(icon) = Bitmap::from_png(WINDOW_ICON_PNG) {
        opts = opts.icon(icon);
    }
    opts
}

pub struct EasyTierApp {
    pub settings: AppSettings,
    pub profiles: Vec<NetworkProfile>,
    pub selected_id: Option<String>,
    pub editor: Option<ProfileEditorState>,
    pub editor_tab: EditorTab,
    pub snapshots: HashMap<String, RuntimeNetworkSnapshot>,
    pub traffic: HashMap<String, TrafficHistory>,
    pub connection_view: ConnectionViewState,
    pub search_query: String,
    pub syncing_profiles: HashSet<String>,
    pub service_status: String,

    logo: Bitmap,
    backend: Option<Arc<BackendHandle>>,
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    single_instance: Option<SingleInstance>,
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    tray: TrayController,

    // Dialog & drawer states
    paste_dialog: PasteDialogState,
    remote_dialog: RemoteImportDialogState,
    pending_open_dialog: Option<&'static str>,
    pending_delete_id: Option<String>,
    mobile_drawer_open: bool,
    pending_toasts: Vec<(bool, String)>,
    appearance_applied: Option<ThemeMode>,
    locale_applied: Option<Language>,
    quitting: bool,
    is_demo: bool,
    custom_titlebar: bool,
}

impl EasyTierApp {
    pub fn new_live() -> Self {
        let settings = storage::load_settings();
        let profiles = storage::load_profiles();
        let backend = Arc::new(BackendHandle::spawn(&settings.log_level));

        let selected_id = settings
            .selected_profile_id
            .clone()
            .filter(|id| profiles.iter().any(|p| p.id == *id))
            .or_else(|| profiles.first().map(|p| p.id.clone()));

        let editor = selected_id
            .as_deref()
            .and_then(|id| profiles.iter().find(|p| p.id == id))
            .map(ProfileEditorState::from_profile);

        // Auto-start profiles that were previously enabled
        let mut snapshots = HashMap::new();
        for p in &profiles {
            if p.enabled {
                let mut snap = RuntimeNetworkSnapshot::stopped(&p.id);
                snap.state = InstanceRunState::Starting;
                snapshots.insert(p.id.clone(), snap);
                backend.start_profile(p);
            }
        }
        backend.update_remote_schedule(&profiles, &snapshots);
        #[cfg(not(target_os = "android"))]
        backend.send(BackendCommand::QueryServiceStatus);

        Self {
            settings,
            profiles,
            selected_id,
            editor,
            editor_tab: EditorTab::Basic,
            snapshots,
            traffic: HashMap::new(),
            connection_view: ConnectionViewState::default(),
            search_query: String::new(),
            syncing_profiles: HashSet::new(),
            service_status: "NotInstalled".to_string(),
            logo: Bitmap::from_png(LOGO_PNG)
                .unwrap_or_else(|_| Bitmap::from_rgba(2, 2, [15, 45, 89, 255].repeat(4)).unwrap()),
            backend: Some(backend),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            single_instance: None,
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            tray: TrayController::new(),
            paste_dialog: PasteDialogState::default(),
            remote_dialog: RemoteImportDialogState::default(),
            pending_open_dialog: None,
            pending_delete_id: None,
            mobile_drawer_open: false,
            pending_toasts: Vec::new(),
            appearance_applied: None,
            locale_applied: None,
            quitting: false,
            is_demo: false,
            custom_titlebar: cfg!(target_os = "windows"),
        }
    }

    /// Creates a self-contained app instance for offscreen screenshot generation or tests.
    pub fn new_demo(
        settings: AppSettings,
        profiles: Vec<NetworkProfile>,
        snapshots: HashMap<String, RuntimeNetworkSnapshot>,
        traffic: HashMap<String, TrafficHistory>,
        selected_id: Option<String>,
        custom_titlebar: bool,
    ) -> Self {
        let editor = selected_id
            .as_deref()
            .and_then(|id| profiles.iter().find(|p| p.id == id))
            .map(ProfileEditorState::from_profile);
        Self {
            settings,
            profiles,
            selected_id,
            editor,
            editor_tab: EditorTab::Basic,
            snapshots,
            traffic,
            connection_view: ConnectionViewState::default(),
            search_query: String::new(),
            syncing_profiles: HashSet::new(),
            service_status: "NotInstalled".to_string(),
            logo: Bitmap::from_png(LOGO_PNG)
                .unwrap_or_else(|_| Bitmap::from_rgba(2, 2, [15, 45, 89, 255].repeat(4)).unwrap()),
            backend: Some(Arc::new(BackendHandle::dummy())),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            single_instance: None,
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            tray: TrayController::new(),
            paste_dialog: PasteDialogState::default(),
            remote_dialog: RemoteImportDialogState::default(),
            pending_open_dialog: None,
            pending_delete_id: None,
            mobile_drawer_open: false,
            pending_toasts: Vec::new(),
            appearance_applied: None,
            locale_applied: None,
            quitting: false,
            is_demo: true,
            custom_titlebar,
        }
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub fn with_single_instance(mut self, instance: SingleInstance) -> Self {
        self.single_instance = Some(instance);
        self
    }

    #[cfg(target_os = "android")]
    pub fn backend_arc(&self) -> Option<Arc<BackendHandle>> {
        self.backend.clone()
    }

    fn persist_profiles(&self) {
        if !self.is_demo {
            let _ = storage::save_profiles(&self.profiles);
        }
    }

    fn persist_settings(&self) {
        if !self.is_demo {
            let _ = storage::save_settings(&self.settings);
        }
    }

    fn sync_remote_schedule(&self) {
        if let Some(ref b) = self.backend {
            b.update_remote_schedule(&self.profiles, &self.snapshots);
        }
    }

    fn select_profile(&mut self, id: Option<String>) {
        self.selected_id = id.clone();
        self.settings.selected_profile_id = id.clone();
        self.editor = id
            .as_deref()
            .and_then(|pid| self.profiles.iter().find(|p| p.id == pid))
            .map(ProfileEditorState::from_profile);
        self.mobile_drawer_open = false;
        self.persist_settings();
    }

    fn create_new_profile(&mut self) {
        let lang = self.settings.language;
        let idx = self.profiles.len() + 1;
        let default_name = match lang {
            Language::ZhCn => format!("网络配置 {idx}"),
            Language::EnUs => format!("Network {idx}"),
        };
        let profile = NetworkProfile::new_blank(default_name);
        let id = profile.id.clone();
        self.profiles.push(profile);
        self.persist_profiles();
        self.select_profile(Some(id));
        self.editor_tab = EditorTab::Basic;
    }

    fn add_profile(&mut self, mut profile: NetworkProfile, start_immediately: bool) {
        let id = profile.id.clone();
        if start_immediately {
            profile.enabled = true;
        }
        self.profiles.push(profile.clone());
        self.persist_profiles();
        self.select_profile(Some(id.clone()));
        if start_immediately {
            self.start_profile_by_id(&id);
        }
        self.sync_remote_schedule();
    }

    fn start_profile_by_id(&mut self, id: &str) {
        let Some(profile) = self.profiles.iter_mut().find(|p| p.id == id) else {
            return;
        };
        profile.enabled = true;
        let snapshot_profile = profile.clone();
        let entry = self
            .snapshots
            .entry(id.to_string())
            .or_insert_with(|| RuntimeNetworkSnapshot::stopped(id));
        entry.state = InstanceRunState::Starting;
        self.persist_profiles();
        if let Some(ref b) = self.backend {
            b.start_profile(&snapshot_profile);
        }
        self.sync_remote_schedule();
    }

    fn stop_profile_by_id(&mut self, id: &str) {
        if let Some(profile) = self.profiles.iter_mut().find(|p| p.id == id) {
            profile.enabled = false;
        }
        if let Some(snap) = self.snapshots.get_mut(id) {
            snap.state = InstanceRunState::Stopped;
            snap.peers.clear();
        }
        self.persist_profiles();
        if let Some(ref b) = self.backend {
            b.stop_profile(id);
        }
        self.sync_remote_schedule();
    }

    fn toggle_profile_by_id(&mut self, id: &str) {
        let active = self.snapshots.get(id).is_some_and(|s| s.state.is_active());
        if active {
            self.stop_profile_by_id(id);
        } else {
            self.start_profile_by_id(id);
        }
    }

    fn stop_all_profiles(&mut self) {
        for p in &mut self.profiles {
            p.enabled = false;
        }
        for snap in self.snapshots.values_mut() {
            snap.state = InstanceRunState::Stopped;
            snap.peers.clear();
        }
        self.persist_profiles();
        if let Some(ref b) = self.backend {
            b.stop_all();
        }
        self.sync_remote_schedule();
    }

    fn sync_all_remote_profiles(&mut self) {
        let targets: Vec<(String, String, Option<RemoteConfigSource>)> = self
            .profiles
            .iter()
            .filter_map(|p| {
                let r = p.remote.as_ref()?;
                (!r.url.trim().is_empty()).then(|| (p.id.clone(), r.url.clone(), Some(r.clone())))
            })
            .collect();
        for (id, url, existing) in targets {
            self.trigger_remote_sync(&id, url, existing.as_ref());
        }
    }

    fn trigger_remote_sync(
        &mut self,
        profile_id: &str,
        url: String,
        existing: Option<&RemoteConfigSource>,
    ) {
        if let Some(ref b) = self.backend {
            self.syncing_profiles.insert(profile_id.to_string());
            b.fetch_remote(Some(profile_id.to_string()), url, existing);
        }
    }

    fn save_current_editor(&mut self) {
        let lang = self.settings.language;
        let Some(ref ed) = self.editor else {
            return;
        };
        let toml_res = ed.build_toml();
        let toml = match toml_res {
            Ok(t) => t,
            Err(err) => {
                self.pending_toasts.push((
                    true,
                    format!("{}: {err:#}", tr(lang, "配置校验失败", "Invalid config")),
                ));
                return;
            }
        };

        let pid = ed.profile_id.clone();
        let new_name = if ed.display_name.trim().is_empty() {
            ed.network_name.trim().to_string()
        } else {
            ed.display_name.trim().to_string()
        };

        let was_active = self
            .snapshots
            .get(&pid)
            .is_some_and(|s| s.state.is_active());

        if let Some(profile) = self.profiles.iter_mut().find(|p| p.id == pid) {
            profile.name = if new_name.is_empty() {
                profile.name.clone()
            } else {
                new_name
            };
            profile.toml_config = toml;
            profile.remote = ed.build_remote_source(profile.remote.as_ref());
            profile.updated_at_unix = Utc::now().timestamp();
            let updated = profile.clone();
            self.editor = Some(ProfileEditorState::from_profile(&updated));
            self.persist_profiles();
            self.sync_remote_schedule();

            if was_active {
                self.start_profile_by_id(&pid);
                self.pending_toasts.push((
                    false,
                    tr(
                        lang,
                        "配置已保存并正在重载网络",
                        "Saved and reloading network",
                    )
                    .to_string(),
                ));
            } else {
                self.pending_toasts.push((
                    false,
                    tr(lang, "配置已保存", "Configuration saved").to_string(),
                ));
            }
        }
    }

    fn duplicate_profile(&mut self, id: &str) {
        let Some(src) = self.profiles.iter().find(|p| p.id == id).cloned() else {
            return;
        };
        let copy_name = format!("{} (Copy)", src.name);
        if let Ok(mut cloned) = NetworkProfile::from_toml(Some(copy_name), &src.toml_config, None) {
            cloned.enabled = false;
            self.add_profile(cloned, false);
        }
    }

    fn delete_profile_confirmed(&mut self, id: &str) {
        self.stop_profile_by_id(id);
        self.profiles.retain(|p| p.id != id);
        self.snapshots.remove(id);
        self.persist_profiles();
        if self.selected_id.as_deref() == Some(id) {
            let next = self.profiles.first().map(|p| p.id.clone());
            self.select_profile(next);
        }
        self.sync_remote_schedule();
    }

    fn process_backend_events(&mut self) {
        let Some(events) = self.backend.as_ref().map(|b| b.drain_events()) else {
            return;
        };
        let lang = self.settings.language;

        for event in events {
            match event {
                BackendEvent::Snapshots(map) => {
                    let now = Instant::now();
                    for (id, snap) in map {
                        if snap.state == InstanceRunState::Running {
                            self.traffic.entry(id.clone()).or_default().push_totals(
                                snap.total_rx_bytes,
                                snap.total_tx_bytes,
                                now,
                            );
                        }
                        self.snapshots.insert(id, snap);
                    }
                }
                BackendEvent::ProfileStateChanged { profile_id, state } => {
                    let entry = self
                        .snapshots
                        .entry(profile_id.clone())
                        .or_insert_with(|| RuntimeNetworkSnapshot::stopped(&profile_id));
                    if let InstanceRunState::Error(ref msg) = state {
                        self.pending_toasts.push((true, msg.clone()));
                    }
                    if matches!(
                        state,
                        InstanceRunState::Stopped | InstanceRunState::Error(_)
                    ) {
                        self.traffic.remove(&profile_id);
                    }
                    entry.state = state;
                }
                BackendEvent::RemoteFetchSucceeded {
                    request_id,
                    profile_id,
                    url,
                    toml_config,
                    etag,
                    sha256,
                    changed,
                    auto_restart,
                } => {
                    // Case 1: New remote import dialog
                    if self.remote_dialog.fetching_request_id == Some(request_id) {
                        self.remote_dialog.fetching_request_id = None;
                        let interval = UPDATE_INTERVAL_MINS
                            .get(self.remote_dialog.interval_idx)
                            .copied()
                            .unwrap_or(60);
                        let remote_src = RemoteConfigSource {
                            url,
                            auto_update: self.remote_dialog.auto_update,
                            interval_minutes: interval,
                            restart_on_change: self.remote_dialog.restart_on_change,
                            last_updated_unix: Some(Utc::now().timestamp()),
                            last_error: None,
                            etag,
                            content_sha256: Some(sha256),
                        };
                        let custom_name = (!self.remote_dialog.name.trim().is_empty())
                            .then(|| self.remote_dialog.name.trim().to_string());
                        match NetworkProfile::from_toml(custom_name, &toml_config, Some(remote_src))
                        {
                            Ok(profile) => {
                                let start_now = self.remote_dialog.start_immediately;
                                self.add_profile(profile, start_now);
                                self.remote_dialog = RemoteImportDialogState::default();
                                self.pending_toasts.push((
                                    false,
                                    tr(lang, "远程配置导入成功", "Remote configuration imported")
                                        .to_string(),
                                ));
                            }
                            Err(err) => {
                                self.remote_dialog.error = Some(format!("{err:#}"));
                            }
                        }
                        continue;
                    }

                    // Case 2: Updating an existing profile
                    if let Some(pid) = profile_id {
                        self.syncing_profiles.remove(&pid);
                        let mut should_restart_here = false;
                        if let Some(profile) = self.profiles.iter_mut().find(|p| p.id == pid) {
                            let now = Utc::now().timestamp();
                            if changed && !toml_config.is_empty() {
                                profile.toml_config = toml_config;
                                profile.updated_at_unix = now;
                            }
                            if let Some(ref mut r) = profile.remote {
                                r.last_updated_unix = Some(now);
                                r.last_error = None;
                                if etag.is_some() {
                                    r.etag = etag;
                                }
                                if !sha256.is_empty() {
                                    r.content_sha256 = Some(sha256);
                                }
                                should_restart_here = changed
                                    && !auto_restart
                                    && r.restart_on_change
                                    && self
                                        .snapshots
                                        .get(&pid)
                                        .is_some_and(|s| s.state.is_active());
                            }
                            let updated = profile.clone();
                            if self.selected_id.as_deref() == Some(pid.as_str()) {
                                self.editor = Some(ProfileEditorState::from_profile(&updated));
                            }
                        }
                        self.persist_profiles();
                        if should_restart_here {
                            self.start_profile_by_id(&pid);
                        }
                        if request_id != 0 {
                            let msg = if changed {
                                tr(lang, "远程配置已更新", "Remote config updated")
                            } else {
                                tr(lang, "远程配置已是最新", "Remote config is up to date")
                            };
                            self.pending_toasts.push((false, msg.to_string()));
                        }
                    }
                }
                BackendEvent::RemoteFetchFailed {
                    request_id,
                    profile_id,
                    error,
                    ..
                } => {
                    if self.remote_dialog.fetching_request_id == Some(request_id) {
                        self.remote_dialog.fetching_request_id = None;
                        self.remote_dialog.error = Some(error);
                        continue;
                    }
                    if let Some(pid) = profile_id {
                        self.syncing_profiles.remove(&pid);
                        if let Some(profile) = self.profiles.iter_mut().find(|p| p.id == pid)
                            && let Some(ref mut r) = profile.remote
                        {
                            r.last_error = Some(error.clone());
                        }
                        self.persist_profiles();
                        if request_id != 0 {
                            self.pending_toasts.push((true, error));
                        }
                    }
                }
                BackendEvent::ServiceStatus(status) => {
                    self.service_status = status;
                }
                BackendEvent::Notice { is_error, message } => {
                    self.pending_toasts.push((is_error, message));
                }
            }
        }
    }

    fn handle_sidebar_action(&mut self, ui: &mut Ui<'_>, action: SidebarAction) {
        let lang = self.settings.language;
        match action {
            SidebarAction::None => {}
            SidebarAction::Select(id) => self.select_profile(Some(id)),
            SidebarAction::ToggleRun(id) => self.toggle_profile_by_id(&id),
            SidebarAction::CreateNew => self.create_new_profile(),
            SidebarAction::OpenPasteDialog => {
                self.paste_dialog = PasteDialogState::default();
                if let Some(clip) = ui.clipboard_text()
                    && clip.contains("network_name")
                {
                    self.paste_dialog.toml = clip;
                }
                self.pending_open_dialog = Some("paste_config");
                self.mobile_drawer_open = false;
            }
            SidebarAction::OpenRemoteDialog => {
                self.remote_dialog = RemoteImportDialogState::default();
                self.pending_open_dialog = Some("remote_import");
                self.mobile_drawer_open = false;
            }
            SidebarAction::ImportFile => {
                let dlg = FileDialog::open_file()
                    .title(tr(lang, "选择 EasyTier 配置文件", "Open EasyTier Config"))
                    .filter("TOML", &["toml", "txt"]);
                ui.show_file_dialog("import_toml", dlg);
                self.mobile_drawer_open = false;
            }
            SidebarAction::SyncRemote(id) => {
                if let Some(p) = self.profiles.iter().find(|p| p.id == id).cloned()
                    && let Some(ref r) = p.remote
                {
                    self.trigger_remote_sync(&id, r.url.clone(), Some(r));
                }
            }
            SidebarAction::Duplicate(id) => self.duplicate_profile(&id),
            SidebarAction::CopyToml(id) => {
                if let Some(p) = self.profiles.iter().find(|p| p.id == id) {
                    ui.copy_text(&p.toml_config);
                    ui.toast(tr(lang, "已复制 TOML 配置", "TOML copied"))
                        .success();
                }
            }
            SidebarAction::Delete(id) => {
                self.pending_delete_id = Some(id);
                self.pending_open_dialog = Some("confirm_delete");
            }
            SidebarAction::SetTheme(mode) => {
                self.settings.theme_mode = mode;
                self.persist_settings();
            }
            SidebarAction::ToggleLanguage => {
                self.settings.language = self.settings.language.toggle();
                self.persist_settings();
            }
            SidebarAction::OpenSettings => {
                self.pending_open_dialog = Some("app_settings");
                self.mobile_drawer_open = false;
            }
        }
    }

    fn render_main_workspace(&mut self, ui: &mut Ui<'_>, narrow: bool) {
        let lang = self.settings.language;
        let t = ui.theme();

        if self.profiles.is_empty() {
            if narrow {
                self.render_mobile_topbar(ui, tr(lang, "EasyTier", "EasyTier"), None);
            } else if self.custom_titlebar {
                ui.row()
                    .w_fill()
                    .px(14)
                    .py(10)
                    .justify_end()
                    .items_center()
                    .bg(t.background)
                    .drag_window()
                    .children(|ui| {
                        window_caption_controls(ui, lang);
                    });
            }
            let empty_action = render_empty_state(ui, lang, &self.logo, narrow);
            match empty_action {
                EmptyAction::None => {}
                EmptyAction::CreateNew => self.create_new_profile(),
                EmptyAction::OpenPasteDialog => {
                    self.handle_sidebar_action(ui, SidebarAction::OpenPasteDialog);
                }
                EmptyAction::OpenRemoteDialog => {
                    self.handle_sidebar_action(ui, SidebarAction::OpenRemoteDialog);
                }
                EmptyAction::ImportFile => {
                    self.handle_sidebar_action(ui, SidebarAction::ImportFile);
                }
            }
            return;
        }

        let Some(selected_id) = self.selected_id.clone() else {
            return;
        };
        let Some(profile) = self.profiles.iter().find(|p| p.id == selected_id).cloned() else {
            return;
        };

        if self
            .editor
            .as_ref()
            .is_none_or(|e| e.profile_id != profile.id)
        {
            self.editor = Some(ProfileEditorState::from_profile(&profile));
        }

        let snap = self
            .snapshots
            .get(&profile.id)
            .cloned()
            .unwrap_or_else(|| RuntimeNetworkSnapshot::stopped(&profile.id));
        let is_active = snap.state.is_active();
        let is_syncing = self.syncing_profiles.contains(&profile.id);
        let (badge_label, badge_tone) = state_badge_info(lang, &snap.state);

        // Top action header bar
        let header_style = Style::row()
            .w_fill()
            .px(if narrow { 12 } else { 20 })
            .py(12)
            .gap(10)
            .items_center()
            .justify_between()
            .bg(t.background);

        let mut want_toggle = false;
        let mut want_sync = false;
        let mut want_save = false;
        let mut want_copy_toml = false;
        let mut want_export_toml = false;
        let mut want_duplicate = false;
        let mut want_delete = false;

        ui.container(header_style).drag_window().children(|ui| {
            ui.row().gap(8).items_center().children(|ui| {
                if narrow
                    && ui
                        .button(tr(lang, "配置列表", "Profiles"))
                        .icon(IconName::Menu)
                        .icon_only()
                        .ghost()
                        .tooltip(tr(lang, "打开配置列表", "Open profiles"))
                        .clicked()
                {
                    self.mobile_drawer_open = true;
                }
                if narrow {
                    crate::ui::widgets::status_dot(ui, &snap.state);
                    ui.text(&profile.name).font_semibold().truncate();
                } else {
                    ui.heading(&profile.name).truncate();
                    ui.badge(badge_label).tone(badge_tone);
                    if profile.remote.is_some() {
                        ui.badge(tr(lang, "远程", "Remote")).icon(IconName::Cloud);
                    }
                }
            });

            ui.row().gap(6).items_center().children(|ui| {
                if profile.remote.is_some() {
                    let sync_tip = tr(lang, "立即同步远程配置", "Sync Remote Config");
                    if ui
                        .button(sync_tip)
                        .icon(IconName::Refresh)
                        .icon_only()
                        .outline()
                        .small()
                        .disabled(is_syncing)
                        .tooltip(sync_tip)
                        .clicked()
                    {
                        want_sync = true;
                    }
                }

                if self.editor.as_ref().is_some_and(|e| e.dirty)
                    && ui
                        .button(tr(lang, "保存", "Save"))
                        .icon(IconName::Save)
                        .outline()
                        .small()
                        .clicked()
                {
                    want_save = true;
                }

                // Prominent Start / Stop button
                let (run_lbl, run_icon) = if is_active {
                    (tr(lang, "停止", "Stop"), IconName::Stop)
                } else {
                    (tr(lang, "启用", "Start"), IconName::Play)
                };
                let run_btn = ui.button(run_lbl).icon(run_icon);
                let run_btn = if narrow { run_btn.small() } else { run_btn };
                let run_btn = if is_active {
                    run_btn.danger()
                } else {
                    run_btn.primary()
                };
                if run_btn.clicked() {
                    want_toggle = true;
                }

                // More actions dropdown
                let more_resp = ui
                    .button(tr(lang, "更多", "More"))
                    .icon(IconName::More)
                    .icon_only()
                    .ghost()
                    .small()
                    .tooltip(tr(lang, "更多操作", "More actions"))
                    .response();
                ui.dropdown_menu(&more_resp).children(|ui| {
                    if ui
                        .menu_item(tr(lang, "复制 TOML 配置", "Copy TOML"))
                        .icon(IconName::Copy)
                        .clicked()
                    {
                        want_copy_toml = true;
                    }
                    #[cfg(not(target_os = "android"))]
                    if ui
                        .menu_item(tr(lang, "导出 .toml 文件", "Export .toml File"))
                        .icon(IconName::Download)
                        .clicked()
                    {
                        want_export_toml = true;
                    }
                    if ui
                        .menu_item(tr(lang, "创建副本", "Duplicate"))
                        .icon(IconName::Files)
                        .clicked()
                    {
                        want_duplicate = true;
                    }
                    ui.menu_separator();
                    if ui
                        .menu_item(tr(lang, "删除此配置", "Delete Profile"))
                        .icon(IconName::Trash)
                        .danger()
                        .clicked()
                    {
                        want_delete = true;
                    }
                });

                if self.custom_titlebar {
                    ui.row().pl(6).items_center().children(|ui| {
                        window_caption_controls(ui, lang);
                    });
                }
            });
        });

        // Main scrollable content: Connection Info (if enabled/error) + Configuration Parameters
        let pad = if narrow { 12 } else { 20 };
        let mut conn_action = ConnectionAction::None;
        let mut editor_action = EditorAction::None;

        ui.scroll().fill().p(pad).gap(16).children(|ui| {
            // 1. Live Connection Info panel when enabled / starting / error
            if snap.state != InstanceRunState::Stopped {
                let traffic = self.traffic.get(&profile.id);
                conn_action = render_connection_panel(
                    ui,
                    lang,
                    &snap,
                    traffic,
                    &mut self.connection_view,
                    narrow,
                );
            }

            // 2. Configuration Parameters panel
            if let Some(ref mut ed) = self.editor {
                editor_action = render_editor_panel(
                    ui,
                    lang,
                    &profile,
                    ed,
                    &mut self.editor_tab,
                    is_syncing,
                    narrow,
                );
            }
        });

        // Apply deferred actions cleanly
        if want_save {
            self.save_current_editor();
        }
        if want_toggle {
            if self.editor.as_ref().is_some_and(|e| e.dirty) && !is_active {
                self.save_current_editor();
            }
            self.toggle_profile_by_id(&profile.id);
        }
        if want_sync && let Some(ref r) = profile.remote {
            self.trigger_remote_sync(&profile.id, r.url.clone(), Some(r));
        }
        if want_copy_toml {
            ui.copy_text(&profile.toml_config);
            ui.toast(tr(lang, "已复制 TOML 配置", "TOML copied"))
                .success();
        }
        if want_export_toml {
            let dlg = FileDialog::save_file()
                .title(tr(lang, "导出 TOML 配置", "Export EasyTier Config"))
                .file_name(format!("{}.toml", profile.name))
                .filter("TOML", &["toml"]);
            ui.show_file_dialog("export_toml", dlg);
        }
        if want_duplicate {
            self.duplicate_profile(&profile.id);
        }
        if want_delete {
            self.pending_delete_id = Some(profile.id.clone());
            self.pending_open_dialog = Some("confirm_delete");
        }

        match conn_action {
            ConnectionAction::None => {}
            ConnectionAction::RetryStart => self.start_profile_by_id(&profile.id),
        }

        match editor_action {
            EditorAction::None => {}
            EditorAction::Save => self.save_current_editor(),
            EditorAction::Reset => {
                self.editor = Some(ProfileEditorState::from_profile(&profile));
            }
            EditorAction::SyncRemoteNow => {
                let url = self
                    .editor
                    .as_ref()
                    .map(|e| e.remote_url.trim().to_string())
                    .filter(|u| !u.is_empty())
                    .or_else(|| profile.remote.as_ref().map(|r| r.url.clone()));
                if let Some(url) = url {
                    self.trigger_remote_sync(&profile.id, url, profile.remote.as_ref());
                }
            }
            EditorAction::CopyToml => {
                let text = self
                    .editor
                    .as_ref()
                    .map(|e| e.raw_toml.clone())
                    .unwrap_or_else(|| profile.toml_config.clone());
                ui.copy_text(text);
                ui.toast(tr(lang, "已复制 TOML 配置", "TOML copied"))
                    .success();
            }
            EditorAction::ExportToml => {
                let dlg = FileDialog::save_file()
                    .title(tr(lang, "导出 TOML 配置", "Export EasyTier Config"))
                    .file_name(format!("{}.toml", profile.name))
                    .filter("TOML", &["toml"]);
                ui.show_file_dialog("export_toml", dlg);
            }
        }
    }

    fn render_mobile_topbar(&mut self, ui: &mut Ui<'_>, title: &str, subtitle: Option<&str>) {
        let t = ui.theme();
        let lang = self.settings.language;
        let bar_style = Style::row()
            .w_fill()
            .px(12)
            .py(10)
            .gap(10)
            .items_center()
            .justify_between()
            .bg(t.background);
        ui.container(bar_style).drag_window().children(|ui| {
            ui.row().gap(10).items_center().children(|ui| {
                if ui
                    .button(tr(lang, "配置列表", "Profiles"))
                    .icon(IconName::Menu)
                    .icon_only()
                    .ghost()
                    .tooltip(tr(lang, "打开配置列表", "Open profiles"))
                    .clicked()
                {
                    self.mobile_drawer_open = true;
                }
                ui.image(&self.logo).w(24).h(24);
                ui.text(title).font_semibold();
                if let Some(sub) = subtitle {
                    ui.text(sub).text_sm().muted();
                }
            });
            ui.row().gap(4).items_center().children(|ui| {
                let theme_icon = match self.settings.theme_mode {
                    ThemeMode::Light => IconName::Sun,
                    ThemeMode::Dark => IconName::Moon,
                    ThemeMode::System => IconName::Monitor,
                };
                if ui
                    .button(tr(lang, "切换主题", "Toggle Theme"))
                    .icon(theme_icon)
                    .icon_only()
                    .ghost()
                    .small()
                    .tooltip(tr(lang, "切换浅色/深色主题", "Switch light/dark theme"))
                    .clicked()
                {
                    self.settings.theme_mode = self.settings.theme_mode.cycle();
                    self.persist_settings();
                }
                if ui
                    .button(tr(lang, "设置", "Settings"))
                    .icon(IconName::Settings)
                    .icon_only()
                    .ghost()
                    .small()
                    .tooltip(tr(lang, "应用设置", "Settings"))
                    .clicked()
                {
                    self.pending_open_dialog = Some("app_settings");
                }
                if self.custom_titlebar {
                    window_caption_controls(ui, lang);
                }
            });
        });
    }
}

impl App for EasyTierApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        if let Some(ref b) = self.backend {
            b.set_waker(ui.waker());
        }
        self.process_backend_events();

        // Sync appearance & locale when changed
        if self.appearance_applied != Some(self.settings.theme_mode) {
            self.appearance_applied = Some(self.settings.theme_mode);
            ui.set_themes(light_theme(), dark_theme());
            ui.set_appearance(self.settings.theme_mode.to_appearance());
        }
        if self.locale_applied != Some(self.settings.language) {
            self.locale_applied = Some(self.settings.language);
            ui.set_locale(self.settings.language.cpui_locale());
        }

        // Flush pending toasts
        for (is_err, msg) in self.pending_toasts.drain(..) {
            if is_err {
                ui.toast(msg).danger();
            } else {
                ui.toast(msg).success();
            }
        }

        // Handle file dialog results (Desktop)
        let lang = self.settings.language;
        if let Some([path]) = ui.file_dialog_result("import_toml") {
            let path = path.clone();
            match std::fs::read_to_string(&path) {
                Ok(content) => {
                    let stem = path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .map(ToOwned::to_owned);
                    match NetworkProfile::from_toml(stem, &content, None) {
                        Ok(profile) => {
                            self.add_profile(profile, false);
                            ui.toast(tr(lang, "配置文件导入成功", "Profile imported"))
                                .success();
                        }
                        Err(err) => {
                            ui.toast(format!("{err:#}")).danger();
                        }
                    }
                }
                Err(err) => {
                    ui.toast(format!("{err}")).danger();
                }
            }
        }
        if let Some([path]) = ui.file_dialog_result("export_toml") {
            let path = path.clone();
            let content = self
                .editor
                .as_ref()
                .and_then(|e| e.build_toml().ok())
                .or_else(|| {
                    self.selected_id
                        .as_deref()
                        .and_then(|id| self.profiles.iter().find(|p| p.id == id))
                        .map(|p| p.toml_config.clone())
                });
            if let Some(toml) = content {
                match std::fs::write(&path, toml) {
                    Ok(()) => {
                        ui.toast(tr(lang, "已导出配置文件", "Configuration exported"))
                            .success();
                    }
                    Err(err) => {
                        ui.toast(format!("{err}")).danger();
                    }
                }
            }
        }

        // Responsive desktop vs mobile layout
        let (win_w, _) = ui.window_size();
        let narrow = win_w < MOBILE_BREAKPOINT;

        if narrow {
            ui.column().fill().children(|ui| {
                self.render_main_workspace(ui, true);
            });

            // Slide-over left sheet for config list on mobile/narrow screens
            if self.mobile_drawer_open {
                ui.open_dialog("mobile_sidebar");
                self.mobile_drawer_open = false;
            }
            let mut sb_action = SidebarAction::None;
            ui.sheet("mobile_sidebar")
                .side(Side::Left)
                .size(292)
                .children(|ui| {
                    sb_action = render_sidebar(
                        ui,
                        self.settings.language,
                        &self.logo,
                        self.settings.theme_mode,
                        &self.profiles,
                        self.selected_id.as_deref(),
                        &self.snapshots,
                        &mut self.search_query,
                    );
                });
            if !matches!(sb_action, SidebarAction::None) {
                ui.close_dialog("mobile_sidebar");
                self.handle_sidebar_action(ui, sb_action);
            }
        } else {
            let mut sidebar_w = self.settings.sidebar_width.clamp(230.0, 360.0);
            let mut sb_action = SidebarAction::None;
            let logo = self.logo.clone();
            let theme_mode = self.settings.theme_mode;
            let lang_now = self.settings.language;

            // Borrow split cleanly via resizable
            let profiles_snapshot = self.profiles.clone();
            let selected_snapshot = self.selected_id.clone();
            let snapshots_clone = self.snapshots.clone();
            let mut search_clone = self.search_query.clone();

            ui.resizable(&mut sidebar_w)
                .min(230)
                .max(360)
                .min_rest(420)
                .first(|ui| {
                    sb_action = render_sidebar(
                        ui,
                        lang_now,
                        &logo,
                        theme_mode,
                        &profiles_snapshot,
                        selected_snapshot.as_deref(),
                        &snapshots_clone,
                        &mut search_clone,
                    );
                })
                .second(|ui| {
                    ui.column().fill().children(|ui| {
                        self.render_main_workspace(ui, false);
                    });
                });

            self.search_query = search_clone;
            if (sidebar_w - self.settings.sidebar_width).abs() > 1.0 {
                self.settings.sidebar_width = sidebar_w;
                self.persist_settings();
            }
            if !matches!(sb_action, SidebarAction::None) {
                self.handle_sidebar_action(ui, sb_action);
            }
        }

        // Open deferred dialogs
        if let Some(dlg) = self.pending_open_dialog.take() {
            ui.open_dialog(dlg);
        }

        // Paste Config Dialog
        if let DialogOutcome::ConfirmPaste {
            name,
            toml,
            start_immediately,
        } = render_paste_dialog(ui, self.settings.language, &mut self.paste_dialog)
        {
            let custom = (!name.trim().is_empty()).then(|| name.trim().to_string());
            match NetworkProfile::from_toml(custom, &toml, None) {
                Ok(profile) => {
                    self.add_profile(profile, start_immediately);
                    ui.toast(tr(
                        self.settings.language,
                        "配置导入成功",
                        "Config imported",
                    ))
                    .success();
                }
                Err(err) => {
                    ui.toast(format!("{err:#}")).danger();
                }
            }
        }

        // Remote Import Dialog
        let had_fetch = self.remote_dialog.fetching_request_id.is_some();
        if let DialogOutcome::SubmitRemoteFetch { url } =
            render_remote_import_dialog(ui, self.settings.language, &mut self.remote_dialog)
            && let Some(ref b) = self.backend
        {
            let req_id = b.fetch_remote(None, url, None);
            self.remote_dialog.fetching_request_id = Some(req_id);
        }
        // Close remote dialog automatically once import succeeds
        if had_fetch
            && self.remote_dialog.fetching_request_id.is_none()
            && self.remote_dialog.error.is_none()
        {
            ui.close_dialog("remote_import");
        }

        // Settings Dialog
        let service_status = self.service_status.clone();
        match render_settings_dialog(
            ui,
            self.settings.language,
            &self.logo,
            &mut self.settings,
            &service_status,
        ) {
            DialogOutcome::SaveSettings => {
                self.persist_settings();
                if let Some(ref b) = self.backend {
                    b.send(BackendCommand::SetLogLevel(self.settings.log_level.clone()));
                }
            }
            DialogOutcome::OpenLogDir => {
                #[cfg(not(target_os = "android"))]
                if let Err(err) = storage::open_path_in_file_manager(&storage::app_log_dir()) {
                    ui.toast(format!("{err}")).danger();
                }
            }
            #[cfg(not(target_os = "android"))]
            DialogOutcome::InstallService => {
                if let Some(ref b) = self.backend {
                    b.send(BackendCommand::InstallService {
                        rpc_portal: self.settings.rpc_portal.clone(),
                        config_server: (!self.settings.config_server_url.trim().is_empty())
                            .then(|| self.settings.config_server_url.clone()),
                        log_level: self.settings.log_level.clone(),
                    });
                }
            }
            #[cfg(not(target_os = "android"))]
            DialogOutcome::UninstallService => {
                if let Some(ref b) = self.backend {
                    b.send(BackendCommand::UninstallService);
                }
            }
            _ => {}
        }

        // Delete confirmation alert dialog
        let del_confirm = ui
            .alert_dialog(
                "confirm_delete",
                tr(
                    self.settings.language,
                    "确认删除此配置？",
                    "Delete this profile?",
                ),
            )
            .description(tr(
                self.settings.language,
                "删除后将立即停止该网络并永久移除配置，无法撤销。",
                "This stops the network if running and permanently deletes the profile.",
            ))
            .cancel(tr(self.settings.language, "取消", "Cancel"))
            .confirm(tr(self.settings.language, "删除", "Delete"))
            .danger();
        if del_confirm.confirmed()
            && let Some(pid) = self.pending_delete_id.take()
        {
            self.delete_profile_confirmed(&pid);
            ui.toast(tr(self.settings.language, "配置已删除", "Profile deleted"));
        }
    }

    fn close_requested(&mut self, _window: Window) -> bool {
        if self.quitting {
            return true;
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        if self.settings.close_to_tray && self.tray.is_available() {
            // Allow close so `update` hides to tray instead of quitting!
            return true;
        }
        true
    }

    fn update(&mut self, app: &mut AppControl<'_>) {
        if self.is_demo {
            return;
        }
        if let Some(ref b) = self.backend {
            b.set_waker(app.waker());
        }
        self.process_backend_events();

        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            self.tray.ensure_initialized(app.waker());

            // SingleInstance activation from a second launch
            if let Some(ref inst) = self.single_instance {
                inst.wake_with(app.waker());
                for activation in inst.activations() {
                    if !app.windows().contains(&Window::MAIN) {
                        app.open_window(Window::MAIN, window_options());
                    }
                    app.focus_window_with_token(Window::MAIN, activation.activation_token());
                }
            }

            // macOS Dock click
            if app.reopened() {
                if app.windows().contains(&Window::MAIN) {
                    app.focus_window(Window::MAIN);
                } else {
                    app.open_window(Window::MAIN, window_options());
                }
            }

            // Handle tray icon clicks & quick profile Start/Stop menu picks!
            let actions = self.tray.poll_actions();
            for act in actions {
                match act {
                    TrayAction::ToggleWindow => {
                        if app.is_window_visible(Window::MAIN)
                            && !app.is_window_minimized(Window::MAIN)
                        {
                            app.hide_window(Window::MAIN);
                        } else if app.windows().contains(&Window::MAIN) {
                            app.focus_window(Window::MAIN);
                        } else {
                            app.open_window(Window::MAIN, window_options());
                        }
                    }
                    TrayAction::ShowWindow => {
                        if app.windows().contains(&Window::MAIN) {
                            app.focus_window(Window::MAIN);
                        } else {
                            app.open_window(Window::MAIN, window_options());
                        }
                    }
                    TrayAction::ToggleProfile(pid) => {
                        self.toggle_profile_by_id(&pid);
                    }
                    TrayAction::StopAll => {
                        self.stop_all_profiles();
                    }
                    TrayAction::SyncAllRemote => {
                        self.sync_all_remote_profiles();
                    }
                    TrayAction::Quit => {
                        self.quitting = true;
                        if let Some(ref b) = self.backend {
                            b.send(BackendCommand::Shutdown);
                        }
                        app.quit();
                        return;
                    }
                }
            }

            let visible = app.is_window_visible(Window::MAIN);
            self.tray.sync(
                self.settings.language,
                visible,
                &self.profiles,
                &self.snapshots,
            );

            // Quit if window was closed AND (user didn't enable close_to_tray OR tray unavailable)
            if app.windows().is_empty()
                && (!self.settings.close_to_tray || !self.tray.is_available())
            {
                self.quitting = true;
                if let Some(ref b) = self.backend {
                    b.send(BackendCommand::Shutdown);
                }
                app.quit();
            }
        }

        #[cfg(any(target_os = "android", target_os = "ios"))]
        if app.windows().is_empty() {
            app.quit();
        }
    }
}
