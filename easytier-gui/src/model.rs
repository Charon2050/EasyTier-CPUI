use std::collections::VecDeque;
use std::time::Instant;

use anyhow::{Context, Result};
use chrono::Utc;
use easytier::common::config::{ConfigLoader, NetworkConfig, NetworkConfigExt, TomlConfigLoader};
use easytier::proto::api::manage::{
    NetworkInstanceRunningInfo, NetworkingMethod, PortForwardConfig,
};
use easytier::proto::common::{CompressionAlgoPb, NatType};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::i18n::Language;
use crate::theme::ThemeMode;

pub const DEFAULT_PUBLIC_SERVER: &str = "tcp://public.easytier.cn:11010";

pub const PRESET_PUBLIC_SERVERS: &[(&str, &str)] = &[
    ("tcp://public.easytier.cn:11010", "EasyTier Official (TCP)"),
    ("udp://public.easytier.cn:11010", "EasyTier Official (UDP)"),
    ("wss://public.easytier.cn:11012", "EasyTier Official (WSS)"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RunMode {
    #[default]
    Normal,
    Service,
    RemoteRpc,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme_mode: ThemeMode,
    pub language: Language,
    pub sidebar_width: f32,
    pub run_mode: RunMode,
    pub rpc_portal: String,
    pub remote_rpc_address: String,
    pub config_server_url: String,
    pub log_level: String,
    pub close_to_tray: bool,
    pub selected_profile_id: Option<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme_mode: ThemeMode::System,
            language: Language::detect(),
            sidebar_width: 268.0,
            run_mode: RunMode::Normal,
            rpc_portal: String::new(),
            remote_rpc_address: "tcp://127.0.0.1:15888".to_string(),
            config_server_url: String::new(),
            log_level: "info".to_string(),
            close_to_tray: true,
            selected_profile_id: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct RemoteConfigSource {
    pub url: String,
    pub auto_update: bool,
    pub interval_minutes: u64,
    pub restart_on_change: bool,
    pub last_updated_unix: Option<i64>,
    pub last_error: Option<String>,
    pub etag: Option<String>,
    pub content_sha256: Option<String>,
}

impl Default for RemoteConfigSource {
    fn default() -> Self {
        Self {
            url: String::new(),
            auto_update: true,
            interval_minutes: 60,
            restart_on_change: true,
            last_updated_unix: None,
            last_error: None,
            etag: None,
            content_sha256: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkProfile {
    pub id: String,
    pub name: String,
    pub toml_config: String,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub remote: Option<RemoteConfigSource>,
    #[serde(default)]
    pub updated_at_unix: i64,
}

impl NetworkProfile {
    pub fn new_blank(name: impl Into<String>) -> Self {
        let id = Uuid::new_v4().to_string();
        let name = name.into();
        let hostname = gethostname::gethostname().to_string_lossy().to_string();
        let mut cfg = NetworkConfig {
            instance_id: Some(id.clone()),
            dhcp: Some(true),
            hostname: Some(hostname),
            network_name: Some(format!("net-{}", &id[..6])),
            network_secret: Some(Uuid::new_v4().simple().to_string()[..12].to_string()),
            networking_method: Some(NetworkingMethod::PublicServer as i32),
            public_server_url: Some(DEFAULT_PUBLIC_SERVER.to_string()),
            ..Default::default()
        };
        cfg.listener_urls = vec![
            "tcp://0.0.0.0:11010".to_string(),
            "udp://0.0.0.0:11010".to_string(),
            "wg://0.0.0.0:11011".to_string(),
        ];
        let toml_config = cfg
            .gen_config()
            .map(|c| c.dump())
            .unwrap_or_else(|_| default_minimal_toml(&id, &name));
        Self {
            id,
            name,
            toml_config,
            enabled: false,
            remote: None,
            updated_at_unix: Utc::now().timestamp(),
        }
    }

    pub fn from_toml(
        name: Option<String>,
        raw_toml: &str,
        remote: Option<RemoteConfigSource>,
    ) -> Result<Self> {
        let loader =
            TomlConfigLoader::new_from_str(raw_toml).context("TOML 配置解析失败 / Invalid TOML")?;
        let id = Uuid::new_v4().to_string();
        let inferred_name = name
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                let net = loader.get_network_identity().network_name;
                if !net.is_empty() && net != "default" {
                    Some(net)
                } else {
                    let inst = loader.get_inst_name();
                    (!inst.is_empty() && inst != "default").then_some(inst)
                }
            })
            .unwrap_or_else(|| format!("EasyTier-{}", &id[..6]));

        let mut remote = remote;
        if let Some(ref mut r) = remote {
            r.content_sha256 = Some(sha256_hex(raw_toml));
            r.last_updated_unix = Some(Utc::now().timestamp());
            r.last_error = None;
        }

        Ok(Self {
            id,
            name: inferred_name,
            toml_config: raw_toml.trim().to_string(),
            enabled: false,
            remote,
            updated_at_unix: Utc::now().timestamp(),
        })
    }

    pub fn network_name_preview(&self) -> String {
        TomlConfigLoader::new_from_str(&self.toml_config)
            .map(|l| l.get_network_identity().network_name)
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| self.name.clone())
    }

    pub fn parse_loader(&self) -> Result<TomlConfigLoader> {
        let loader = TomlConfigLoader::new_from_str(&self.toml_config)?;
        if let Ok(uuid) = Uuid::parse_str(&self.id) {
            loader.set_id(uuid);
        }
        Ok(loader)
    }
}

pub fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    let digest = hasher.finalize();
    let mut s = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

fn default_minimal_toml(id: &str, name: &str) -> String {
    format!(
        "instance_name = \"{name}\"\ninstance_id = \"{id}\"\ndhcp = true\n\n[network_identity]\nnetwork_name = \"easytier\"\nnetwork_secret = \"\"\n\n[[peer]]\nuri = \"{DEFAULT_PUBLIC_SERVER}\"\n"
    )
}

/// Editable form state backed by EasyTier's `NetworkConfig` schema.
#[derive(Debug, Clone)]
pub struct ProfileEditorState {
    pub profile_id: String,
    pub display_name: String,

    // Basic
    pub network_name: String,
    pub network_secret: String,
    pub hostname: String,
    pub dhcp: bool,
    pub virtual_ipv4: String,
    pub network_length: String,
    pub networking_method: usize, // 0 = PublicServer, 1 = Manual, 2 = Standalone
    pub public_server_url: String,
    pub peer_urls_text: String,

    // Routing & Proxy
    pub proxy_cidrs_text: String,
    pub enable_manual_routes: bool,
    pub routes_text: String,
    pub enable_exit_node: bool,
    pub exit_nodes_text: String,
    pub enable_socks5: bool,
    pub socks5_port: String,
    pub port_forwards: Vec<PortForwardDraft>,

    // Advanced
    pub listener_urls_text: String,
    pub mapped_listeners_text: String,
    pub dev_name: String,
    pub mtu: String,
    pub encryption_algo: usize, // 0=aes-gcm, 1=aes-256-gcm, 2=chacha20, 3=openssl-aes-gcm, 4=openssl-aes-256-gcm, 5=openssl-chacha20
    pub compress_algo: usize,   // 0=None, 1=Zstd

    // Flags
    pub latency_first: bool,
    pub enable_private_mode: bool,
    pub enable_magic_dns: bool,
    pub multi_thread: bool,
    pub enable_kcp_proxy: bool,
    pub disable_kcp_input: bool,
    pub enable_quic_proxy: bool,
    pub disable_quic_input: bool,
    pub enable_udp_fec: bool,
    pub enable_udp_fec_kcp: bool,
    pub enable_udp_fec_quic: bool,
    pub disable_p2p: bool,
    pub p2p_only: bool,
    pub disable_ipv6: bool,
    pub no_tun: bool,
    pub use_smoltcp: bool,
    pub disable_encryption: bool,
    pub disable_udp_hole_punching: bool,
    pub disable_tcp_hole_punching: bool,
    pub disable_sym_hole_punching: bool,
    pub disable_upnp: bool,
    pub bind_device: bool,
    pub proxy_forward_by_system: bool,
    pub relay_all_peer_rpc: bool,
    pub disable_relay_data: bool,
    pub enable_udp_broadcast_relay: bool,
    pub enable_relay_network_whitelist: bool,
    pub relay_network_whitelist_text: String,

    // Remote subscription
    pub has_remote: bool,
    pub remote_url: String,
    pub remote_auto_update: bool,
    pub remote_interval_idx: usize,
    pub remote_restart_on_change: bool,

    // Raw TOML
    pub raw_toml: String,
    pub raw_toml_error: Option<String>,
    pub dirty: bool,
    pub raw_toml_dirty: bool,
}

#[derive(Debug, Clone, Default)]
pub struct PortForwardDraft {
    pub proto: String,
    pub bind_ip: String,
    pub bind_port: String,
    pub dst_ip: String,
    pub dst_port: String,
}

pub const ENCRYPTION_ALGOS: &[(usize, &str)] = &[
    (0, "aes-gcm"),
    (1, "aes-256-gcm"),
    (2, "chacha20"),
    (3, "openssl-aes-gcm"),
    (4, "openssl-aes-256-gcm"),
    (5, "openssl-chacha20"),
];

pub const COMPRESS_ALGOS: &[(usize, &str)] = &[(0, "None"), (1, "Zstd")];

pub const UPDATE_INTERVAL_MINS: &[u64] = &[15, 30, 60, 360, 720, 1440];

impl ProfileEditorState {
    pub fn from_profile(profile: &NetworkProfile) -> Self {
        let parsed_cfg = TomlConfigLoader::new_from_str(&profile.toml_config)
            .and_then(NetworkConfig::new_from_config)
            .unwrap_or_default();

        let method = match NetworkingMethod::try_from(parsed_cfg.networking_method.unwrap_or(0)) {
            Ok(NetworkingMethod::Manual) => 1,
            Ok(NetworkingMethod::Standalone) => 2,
            _ => {
                if !parsed_cfg.peer_urls.is_empty() && parsed_cfg.public_server_url.is_none() {
                    1
                } else {
                    0
                }
            }
        };

        let mut peer_list = parsed_cfg.peer_urls.clone();
        if peer_list.is_empty() {
            peer_list = parsed_cfg.peers.iter().map(|p| p.uri.clone()).collect();
        }
        let public_server_url = parsed_cfg
            .public_server_url
            .clone()
            .or_else(|| peer_list.first().cloned())
            .unwrap_or_else(|| DEFAULT_PUBLIC_SERVER.to_string());

        let encryption_algo = match parsed_cfg
            .encryption_algorithm
            .as_deref()
            .unwrap_or("aes-gcm")
        {
            "aes-256-gcm" => 1,
            "chacha20" => 2,
            "openssl-aes-gcm" => 3,
            "openssl-aes-256-gcm" => 4,
            "openssl-chacha20" => 5,
            _ => 0,
        };

        let compress_algo = match parsed_cfg.data_compress_algo {
            Some(v) if v == CompressionAlgoPb::Zstd as i32 => 1,
            _ => 0,
        };

        let (has_remote, remote_url, remote_auto_update, remote_interval_idx, remote_restart) =
            if let Some(ref r) = profile.remote {
                let idx = UPDATE_INTERVAL_MINS
                    .iter()
                    .position(|&m| m == r.interval_minutes)
                    .unwrap_or(2);
                (true, r.url.clone(), r.auto_update, idx, r.restart_on_change)
            } else {
                (false, String::new(), true, 2, true)
            };

        let port_forwards = parsed_cfg
            .port_forwards
            .iter()
            .map(|pf| PortForwardDraft {
                proto: pf.proto.clone(),
                bind_ip: pf.bind_ip.clone(),
                bind_port: pf.bind_port.to_string(),
                dst_ip: pf.dst_ip.clone(),
                dst_port: pf.dst_port.to_string(),
            })
            .collect();

        Self {
            profile_id: profile.id.clone(),
            display_name: profile.name.clone(),
            network_name: parsed_cfg.network_name.unwrap_or_default(),
            network_secret: parsed_cfg.network_secret.unwrap_or_default(),
            hostname: parsed_cfg.hostname.unwrap_or_default(),
            dhcp: parsed_cfg.dhcp.unwrap_or(true),
            virtual_ipv4: parsed_cfg.virtual_ipv4.unwrap_or_default(),
            network_length: parsed_cfg.network_length.unwrap_or(24).to_string(),
            networking_method: method,
            public_server_url,
            peer_urls_text: peer_list.join("\n"),
            proxy_cidrs_text: parsed_cfg.proxy_cidrs.join("\n"),
            enable_manual_routes: parsed_cfg.enable_manual_routes.unwrap_or(false),
            routes_text: parsed_cfg.routes.join("\n"),
            enable_exit_node: parsed_cfg.enable_exit_node.unwrap_or(false),
            exit_nodes_text: parsed_cfg.exit_nodes.join("\n"),
            enable_socks5: parsed_cfg.enable_socks5.unwrap_or(false),
            socks5_port: parsed_cfg.socks5_port.unwrap_or(1080).to_string(),
            port_forwards,
            listener_urls_text: parsed_cfg.listener_urls.join("\n"),
            mapped_listeners_text: parsed_cfg.mapped_listeners.join("\n"),
            dev_name: parsed_cfg.dev_name.unwrap_or_default(),
            mtu: parsed_cfg.mtu.map(|m| m.to_string()).unwrap_or_default(),
            encryption_algo,
            compress_algo,
            latency_first: parsed_cfg.latency_first.unwrap_or(false),
            enable_private_mode: parsed_cfg.enable_private_mode.unwrap_or(false),
            enable_magic_dns: parsed_cfg.enable_magic_dns.unwrap_or(false),
            multi_thread: parsed_cfg.multi_thread.unwrap_or(true),
            enable_kcp_proxy: parsed_cfg.enable_kcp_proxy.unwrap_or(false),
            disable_kcp_input: parsed_cfg.disable_kcp_input.unwrap_or(false),
            enable_quic_proxy: parsed_cfg.enable_quic_proxy.unwrap_or(false),
            disable_quic_input: parsed_cfg.disable_quic_input.unwrap_or(false),
            enable_udp_fec: parsed_cfg.enable_udp_fec.unwrap_or(false),
            enable_udp_fec_kcp: parsed_cfg.enable_udp_fec_kcp.unwrap_or(false),
            enable_udp_fec_quic: parsed_cfg.enable_udp_fec_quic.unwrap_or(false),
            disable_p2p: parsed_cfg.disable_p2p.unwrap_or(false),
            p2p_only: parsed_cfg.p2p_only.unwrap_or(false),
            disable_ipv6: parsed_cfg.disable_ipv6.unwrap_or(false),
            no_tun: parsed_cfg.no_tun.unwrap_or(false),
            use_smoltcp: parsed_cfg.use_smoltcp.unwrap_or(false),
            disable_encryption: parsed_cfg.disable_encryption.unwrap_or(false),
            disable_udp_hole_punching: parsed_cfg.disable_udp_hole_punching.unwrap_or(false),
            disable_tcp_hole_punching: parsed_cfg.disable_tcp_hole_punching.unwrap_or(false),
            disable_sym_hole_punching: parsed_cfg.disable_sym_hole_punching.unwrap_or(false),
            disable_upnp: parsed_cfg.disable_upnp.unwrap_or(false),
            bind_device: parsed_cfg.bind_device.unwrap_or(true),
            proxy_forward_by_system: parsed_cfg.proxy_forward_by_system.unwrap_or(false),
            relay_all_peer_rpc: parsed_cfg.relay_all_peer_rpc.unwrap_or(false),
            disable_relay_data: parsed_cfg.disable_relay_data.unwrap_or(false),
            enable_udp_broadcast_relay: parsed_cfg.enable_udp_broadcast_relay.unwrap_or(false),
            enable_relay_network_whitelist: parsed_cfg
                .enable_relay_network_whitelist
                .unwrap_or(false),
            relay_network_whitelist_text: parsed_cfg.relay_network_whitelist.join("\n"),
            has_remote,
            remote_url,
            remote_auto_update,
            remote_interval_idx,
            remote_restart_on_change: remote_restart,
            raw_toml: profile.toml_config.clone(),
            raw_toml_error: TomlConfigLoader::new_from_str(&profile.toml_config)
                .err()
                .map(|e| e.to_string()),
            dirty: false,
            raw_toml_dirty: false,
        }
    }

    pub fn build_toml(&self) -> Result<String> {
        if self.raw_toml_dirty {
            TomlConfigLoader::new_from_str(&self.raw_toml)?;
            return Ok(self.raw_toml.trim().to_string());
        }

        let method = match self.networking_method {
            1 => NetworkingMethod::Manual,
            2 => NetworkingMethod::Standalone,
            _ => NetworkingMethod::PublicServer,
        };

        let parse_lines = |s: &str| -> Vec<String> {
            s.lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(ToOwned::to_owned)
                .collect()
        };

        let network_length = self
            .network_length
            .trim()
            .parse::<i32>()
            .ok()
            .filter(|&v| (1..=32).contains(&v))
            .unwrap_or(24);
        let socks5_port = self
            .socks5_port
            .trim()
            .parse::<i32>()
            .ok()
            .filter(|&p| (1..=65535).contains(&p));
        let mtu = self
            .mtu
            .trim()
            .parse::<i32>()
            .ok()
            .filter(|&m| (400..=65535).contains(&m));

        let encryption_algorithm = ENCRYPTION_ALGOS
            .get(self.encryption_algo)
            .map(|(_, s)| (*s).to_string());
        let data_compress_algo = if self.compress_algo == 1 {
            Some(CompressionAlgoPb::Zstd as i32)
        } else {
            Some(CompressionAlgoPb::None as i32)
        };

        let port_forwards = self
            .port_forwards
            .iter()
            .filter_map(|pf| {
                let bind_port = pf.bind_port.trim().parse::<u32>().ok()?;
                let dst_port = pf.dst_port.trim().parse::<u32>().ok()?;
                if pf.bind_ip.trim().is_empty() || pf.dst_ip.trim().is_empty() {
                    return None;
                }
                Some(PortForwardConfig {
                    bind_ip: pf.bind_ip.trim().to_string(),
                    bind_port,
                    dst_ip: pf.dst_ip.trim().to_string(),
                    dst_port,
                    proto: if pf.proto.trim().is_empty() {
                        "tcp".to_string()
                    } else {
                        pf.proto.trim().to_string()
                    },
                    comment: None,
                })
            })
            .collect();

        let cfg = NetworkConfig {
            instance_id: Some(self.profile_id.clone()),
            dhcp: Some(self.dhcp),
            virtual_ipv4: (!self.dhcp && !self.virtual_ipv4.trim().is_empty())
                .then(|| self.virtual_ipv4.trim().to_string()),
            network_length: Some(network_length),
            hostname: (!self.hostname.trim().is_empty()).then(|| self.hostname.trim().to_string()),
            network_name: Some(self.network_name.trim().to_string()),
            network_secret: Some(self.network_secret.clone()),
            networking_method: Some(method as i32),
            public_server_url: (method == NetworkingMethod::PublicServer
                && !self.public_server_url.trim().is_empty())
            .then(|| self.public_server_url.trim().to_string()),
            peer_urls: if method == NetworkingMethod::Manual {
                parse_lines(&self.peer_urls_text)
            } else {
                Vec::new()
            },
            proxy_cidrs: parse_lines(&self.proxy_cidrs_text),
            listener_urls: parse_lines(&self.listener_urls_text),
            mapped_listeners: parse_lines(&self.mapped_listeners_text),
            latency_first: Some(self.latency_first),
            dev_name: (!self.dev_name.trim().is_empty()).then(|| self.dev_name.trim().to_string()),
            use_smoltcp: Some(self.use_smoltcp),
            disable_ipv6: Some(self.disable_ipv6),
            enable_kcp_proxy: Some(self.enable_kcp_proxy),
            disable_kcp_input: Some(self.disable_kcp_input),
            enable_quic_proxy: Some(self.enable_quic_proxy),
            disable_quic_input: Some(self.disable_quic_input),
            disable_p2p: Some(self.disable_p2p),
            p2p_only: Some(self.p2p_only),
            bind_device: Some(self.bind_device),
            no_tun: Some(self.no_tun),
            enable_exit_node: Some(self.enable_exit_node),
            exit_nodes: parse_lines(&self.exit_nodes_text),
            relay_all_peer_rpc: Some(self.relay_all_peer_rpc),
            multi_thread: Some(self.multi_thread),
            enable_relay_network_whitelist: Some(self.enable_relay_network_whitelist),
            relay_network_whitelist: parse_lines(&self.relay_network_whitelist_text),
            enable_manual_routes: Some(self.enable_manual_routes),
            routes: parse_lines(&self.routes_text),
            proxy_forward_by_system: Some(self.proxy_forward_by_system),
            disable_encryption: Some(self.disable_encryption),
            enable_socks5: Some(self.enable_socks5),
            socks5_port,
            disable_udp_hole_punching: Some(self.disable_udp_hole_punching),
            disable_tcp_hole_punching: Some(self.disable_tcp_hole_punching),
            disable_sym_hole_punching: Some(self.disable_sym_hole_punching),
            disable_upnp: Some(self.disable_upnp),
            disable_relay_data: Some(self.disable_relay_data),
            enable_udp_broadcast_relay: Some(self.enable_udp_broadcast_relay),
            enable_udp_fec: Some(self.enable_udp_fec),
            enable_udp_fec_kcp: Some(self.enable_udp_fec_kcp),
            enable_udp_fec_quic: Some(self.enable_udp_fec_quic),
            mtu,
            enable_magic_dns: Some(self.enable_magic_dns),
            enable_private_mode: Some(self.enable_private_mode),
            data_compress_algo,
            encryption_algorithm,
            port_forwards,
            ..Default::default()
        };

        let loader = cfg.gen_config()?;
        Ok(loader.dump())
    }

    pub fn build_remote_source(
        &self,
        existing: Option<&RemoteConfigSource>,
    ) -> Option<RemoteConfigSource> {
        let url = self.remote_url.trim();
        if !self.has_remote || url.is_empty() {
            return None;
        }
        let interval = UPDATE_INTERVAL_MINS
            .get(self.remote_interval_idx)
            .copied()
            .unwrap_or(60);
        let mut src = existing.cloned().unwrap_or_default();
        src.url = url.to_string();
        src.auto_update = self.remote_auto_update;
        src.interval_minutes = interval;
        src.restart_on_change = self.remote_restart_on_change;
        Some(src)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstanceRunState {
    Stopped,
    Starting,
    Running,
    Error(String),
}

impl InstanceRunState {
    pub fn is_active(&self) -> bool {
        matches!(self, Self::Starting | Self::Running)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerConnKind {
    Local,
    P2p,
    Relay,
}

#[derive(Debug, Clone)]
pub struct PeerRowSnapshot {
    pub hostname: String,
    pub virtual_ipv4: String,
    pub conn_kind: PeerConnKind,
    pub cost: i32,
    pub latency_ms: Option<f64>,
    pub loss_rate: f32,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub tunnel_proto: String,
    pub nat_type: String,
    pub version: String,
    pub proxy_cidrs: Vec<String>,
}

pub const TRAFFIC_HISTORY_LEN: usize = 60;

#[derive(Debug, Clone, Copy, Default)]
pub struct TrafficSample {
    pub rx_bps: f64,
    pub tx_bps: f64,
}

#[derive(Debug, Clone, Default)]
pub struct TrafficHistory {
    samples: VecDeque<TrafficSample>,
    last_rx_bytes: Option<u64>,
    last_tx_bytes: Option<u64>,
    last_at: Option<Instant>,
}

impl TrafficHistory {
    pub fn from_samples(samples: Vec<TrafficSample>) -> Self {
        let mut q = VecDeque::with_capacity(TRAFFIC_HISTORY_LEN);
        for s in samples.into_iter().take(TRAFFIC_HISTORY_LEN) {
            q.push_back(s);
        }
        Self {
            samples: q,
            last_rx_bytes: None,
            last_tx_bytes: None,
            last_at: None,
        }
    }

    pub fn push_totals(&mut self, rx_bytes: u64, tx_bytes: u64, now: Instant) {
        if let (Some(prev_rx), Some(prev_tx), Some(prev_at)) =
            (self.last_rx_bytes, self.last_tx_bytes, self.last_at)
        {
            let dt = now.saturating_duration_since(prev_at).as_secs_f64();
            if dt >= 0.2 {
                let dt = dt.clamp(0.2, 10.0);
                let rx_bps = rx_bytes.saturating_sub(prev_rx) as f64 / dt;
                let tx_bps = tx_bytes.saturating_sub(prev_tx) as f64 / dt;
                if self.samples.len() >= TRAFFIC_HISTORY_LEN {
                    self.samples.pop_front();
                }
                self.samples.push_back(TrafficSample { rx_bps, tx_bps });
                self.last_rx_bytes = Some(rx_bytes);
                self.last_tx_bytes = Some(tx_bytes);
                self.last_at = Some(now);
            }
        } else {
            self.last_rx_bytes = Some(rx_bytes);
            self.last_tx_bytes = Some(tx_bytes);
            self.last_at = Some(now);
            if self.samples.is_empty() {
                self.samples.push_back(TrafficSample::default());
            }
        }
    }

    pub fn samples(&self) -> &VecDeque<TrafficSample> {
        &self.samples
    }

    pub fn latest(&self) -> TrafficSample {
        self.samples.back().copied().unwrap_or_default()
    }

    pub fn peak_bps(&self) -> f64 {
        self.samples
            .iter()
            .fold(0.0_f64, |acc, s| acc.max(s.rx_bps).max(s.tx_bps))
    }
}

#[derive(Debug, Clone)]
pub struct RuntimeNetworkSnapshot {
    pub instance_id: String,
    pub state: InstanceRunState,
    pub dev_name: String,
    pub virtual_ipv4: String,
    pub virtual_ipv6: String,
    pub hostname: String,
    pub version: String,
    pub nat_type: String,
    pub peer_id: u32,
    pub listeners: Vec<String>,
    pub proxy_cidrs: Vec<String>,
    pub peers: Vec<PeerRowSnapshot>,
    pub events: Vec<String>,
    pub total_rx_bytes: u64,
    pub total_tx_bytes: u64,
    pub p2p_count: usize,
    pub relay_count: usize,
    pub avg_latency_ms: Option<f64>,
}

impl RuntimeNetworkSnapshot {
    pub fn stopped(id: impl Into<String>) -> Self {
        Self {
            instance_id: id.into(),
            state: InstanceRunState::Stopped,
            dev_name: String::new(),
            virtual_ipv4: String::new(),
            virtual_ipv6: String::new(),
            hostname: String::new(),
            version: easytier::VERSION.to_string(),
            nat_type: "Unknown".to_string(),
            peer_id: 0,
            listeners: Vec::new(),
            proxy_cidrs: Vec::new(),
            peers: Vec::new(),
            events: Vec::new(),
            total_rx_bytes: 0,
            total_tx_bytes: 0,
            p2p_count: 0,
            relay_count: 0,
            avg_latency_ms: None,
        }
    }

    pub fn from_running_info(instance_id: String, info: &NetworkInstanceRunningInfo) -> Self {
        let state = if let Some(ref err) = info.error_msg
            && !err.is_empty()
        {
            InstanceRunState::Error(err.clone())
        } else if info.running {
            InstanceRunState::Running
        } else {
            InstanceRunState::Starting
        };

        let my = info.my_node_info.as_ref();
        let virtual_ipv4 = my
            .and_then(|m| m.virtual_ipv4.as_ref())
            .map(format_ipv4_inet)
            .unwrap_or_default();
        let virtual_ipv6 = my
            .and_then(|m| m.virtual_ipv6.as_ref())
            .map(format_ipv6_inet)
            .unwrap_or_default();
        let hostname = my.map(|m| m.hostname.clone()).unwrap_or_default();
        let version = my
            .map(|m| m.version.clone())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| easytier::VERSION.to_string());
        let peer_id = my.map(|m| m.peer_id).unwrap_or(0);
        let nat_type = my
            .and_then(|m| m.stun_info.as_ref())
            .map(|s| format_nat_type(s.udp_nat_type))
            .unwrap_or_else(|| "Unknown".to_string());
        let listeners = my
            .map(|m| m.listeners.iter().map(|u| u.url.clone()).collect())
            .unwrap_or_default();

        let mut peers = Vec::new();
        let mut total_rx = 0_u64;
        let mut total_tx = 0_u64;
        let mut p2p_count = 0_usize;
        let mut relay_count = 0_usize;
        let mut lat_sum = 0.0_f64;
        let mut lat_cnt = 0_usize;
        let mut my_proxy_cidrs = Vec::new();

        // Add local node row first
        if let Some(m) = my {
            peers.push(PeerRowSnapshot {
                hostname: m.hostname.clone(),
                virtual_ipv4: virtual_ipv4.clone(),
                conn_kind: PeerConnKind::Local,
                cost: 0,
                latency_ms: None,
                loss_rate: 0.0,
                rx_bytes: 0,
                tx_bytes: 0,
                tunnel_proto: "Local".to_string(),
                nat_type: nat_type.clone(),
                version: version.clone(),
                proxy_cidrs: Vec::new(),
            });
        }

        for pair in &info.peer_route_pairs {
            let Some(route) = pair.route.as_ref() else {
                continue;
            };
            if route.peer_id == peer_id {
                my_proxy_cidrs = route.proxy_cidrs.clone();
                if let Some(first) = peers.first_mut() {
                    first.proxy_cidrs = route.proxy_cidrs.clone();
                }
                continue;
            }
            let cost = route.cost;
            let conn_kind = if cost <= 1 {
                p2p_count += 1;
                PeerConnKind::P2p
            } else {
                relay_count += 1;
                PeerConnKind::Relay
            };

            let mut rx = 0_u64;
            let mut tx = 0_u64;
            let mut min_lat_us: Option<u64> = None;
            let mut loss_rate = 0.0_f32;
            let mut protos = Vec::new();

            if let Some(peer) = pair.peer.as_ref() {
                for conn in &peer.conns {
                    if let Some(stats) = conn.stats.as_ref() {
                        rx = rx.saturating_add(stats.rx_bytes);
                        tx = tx.saturating_add(stats.tx_bytes);
                        if stats.latency_us > 0 {
                            min_lat_us = Some(
                                min_lat_us
                                    .map_or(stats.latency_us, |cur| cur.min(stats.latency_us)),
                            );
                        }
                    }
                    if conn.loss_rate > loss_rate {
                        loss_rate = conn.loss_rate;
                    }
                    if let Some(tun) = conn.tunnel.as_ref()
                        && !tun.tunnel_type.is_empty()
                        && !protos.contains(&tun.tunnel_type)
                    {
                        protos.push(tun.tunnel_type.clone());
                    }
                }
            }

            let latency_ms = min_lat_us
                .map(|us| us as f64 / 1000.0)
                .or_else(|| (route.path_latency > 0).then_some(route.path_latency as f64));
            if let Some(l) = latency_ms {
                lat_sum += l;
                lat_cnt += 1;
            }

            total_rx = total_rx.saturating_add(rx);
            total_tx = total_tx.saturating_add(tx);

            peers.push(PeerRowSnapshot {
                hostname: route.hostname.clone(),
                virtual_ipv4: route
                    .ipv4_addr
                    .as_ref()
                    .map(format_ipv4_inet)
                    .unwrap_or_default(),
                conn_kind,
                cost,
                latency_ms,
                loss_rate,
                rx_bytes: rx,
                tx_bytes: tx,
                tunnel_proto: if protos.is_empty() {
                    if conn_kind == PeerConnKind::Relay {
                        "relay".to_string()
                    } else {
                        "-".to_string()
                    }
                } else {
                    protos.join(",")
                },
                nat_type: route
                    .stun_info
                    .as_ref()
                    .map(|s| format_nat_type(s.udp_nat_type))
                    .unwrap_or_else(|| "Unknown".to_string()),
                version: route.version.clone(),
                proxy_cidrs: route.proxy_cidrs.clone(),
            });
        }

        let avg_latency_ms = (lat_cnt > 0).then(|| lat_sum / lat_cnt as f64);

        Self {
            instance_id,
            state,
            dev_name: info.dev_name.clone(),
            virtual_ipv4,
            virtual_ipv6,
            hostname,
            version,
            nat_type,
            peer_id,
            listeners,
            proxy_cidrs: my_proxy_cidrs,
            peers,
            events: info.events.clone(),
            total_rx_bytes: total_rx,
            total_tx_bytes: total_tx,
            p2p_count,
            relay_count,
            avg_latency_ms,
        }
    }
}

fn format_ipv4_inet(inet: &easytier::proto::common::Ipv4Inet) -> String {
    let Some(addr) = inet.address.as_ref() else {
        return String::new();
    };
    let ip = std::net::Ipv4Addr::from(addr.addr);
    if inet.network_length > 0 && inet.network_length <= 32 {
        format!("{ip}/{}", inet.network_length)
    } else {
        ip.to_string()
    }
}

fn format_ipv6_inet(inet: &easytier::proto::common::Ipv6Inet) -> String {
    let Some(addr) = inet.address.as_ref() else {
        return String::new();
    };
    let bits = (u128::from(addr.part1) << 96)
        | (u128::from(addr.part2) << 64)
        | (u128::from(addr.part3) << 32)
        | u128::from(addr.part4);
    let ip = std::net::Ipv6Addr::from(bits);
    if inet.network_length > 0 && inet.network_length <= 128 {
        format!("{ip}/{}", inet.network_length)
    } else {
        ip.to_string()
    }
}

fn format_nat_type(val: i32) -> String {
    match NatType::try_from(val) {
        Ok(NatType::OpenInternet) => "OpenInternet".to_string(),
        Ok(NatType::NoPat) => "NoPAT".to_string(),
        Ok(NatType::FullCone) => "FullCone".to_string(),
        Ok(NatType::Restricted) => "Restricted".to_string(),
        Ok(NatType::PortRestricted) => "PortRestricted".to_string(),
        Ok(NatType::Symmetric) => "Symmetric".to_string(),
        Ok(NatType::SymUdpFirewall) => "SymUdpFirewall".to_string(),
        Ok(NatType::SymmetricEasyInc) => "SymmetricInc".to_string(),
        Ok(NatType::SymmetricEasyDec) => "SymmetricDec".to_string(),
        _ => "Unknown".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_profile_roundtrips_through_editor_and_toml() {
        let profile = NetworkProfile::new_blank("Office");
        let loader = profile.parse_loader().expect("valid generated TOML");
        assert!(!loader.get_network_identity().network_name.is_empty());

        let mut ed = ProfileEditorState::from_profile(&profile);
        ed.network_name = "team-mesh".to_string();
        ed.network_secret = "top-secret-42".to_string();
        ed.enable_kcp_proxy = true;
        ed.enable_private_mode = true;
        ed.proxy_cidrs_text = "192.168.10.0/24".to_string();

        let dumped = ed.build_toml().expect("editor produces valid TOML");
        let reparsed = NetworkProfile::from_toml(Some("Office".into()), &dumped, None)
            .expect("reparse dumped TOML");
        let ed2 = ProfileEditorState::from_profile(&reparsed);
        assert_eq!(ed2.network_name, "team-mesh");
        assert_eq!(ed2.network_secret, "top-secret-42");
        assert!(ed2.enable_kcp_proxy);
        assert!(ed2.enable_private_mode);
        assert_eq!(ed2.proxy_cidrs_text, "192.168.10.0/24");
    }

    #[test]
    fn remote_source_preserves_metadata() {
        let raw = r#"
instance_name = "remote-net"
dhcp = true
[network_identity]
network_name = "remote-corp"
network_secret = "xyz"
"#;
        let src = RemoteConfigSource {
            url: "https://example.com/net.toml".to_string(),
            auto_update: true,
            interval_minutes: 30,
            restart_on_change: true,
            ..Default::default()
        };
        let profile = NetworkProfile::from_toml(None, raw, Some(src)).unwrap();
        assert_eq!(profile.name, "remote-corp");
        let r = profile.remote.as_ref().unwrap();
        assert_eq!(r.interval_minutes, 30);
        assert!(r.content_sha256.is_some());
    }
}
