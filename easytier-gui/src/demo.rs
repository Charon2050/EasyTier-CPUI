use std::collections::HashMap;

use chrono::Utc;

use crate::i18n::Language;
use crate::model::{
    AppSettings, InstanceRunState, NetworkProfile, PeerConnKind, PeerRowSnapshot,
    RemoteConfigSource, RuntimeNetworkSnapshot, TrafficHistory, TrafficSample,
};
use crate::theme::ThemeMode;
use crate::ui::EasyTierApp;

/// Builds a rich demo app with realistic profiles & live peers for headless screenshot verification.
pub fn build_demo_app(
    theme_mode: ThemeMode,
    lang: Language,
    empty: bool,
    custom_titlebar: bool,
) -> EasyTierApp {
    let settings = AppSettings {
        theme_mode,
        language: lang,
        sidebar_width: 268.0,
        ..AppSettings::default()
    };

    if empty {
        return EasyTierApp::new_demo(
            settings,
            Vec::new(),
            HashMap::new(),
            HashMap::new(),
            None,
            custom_titlebar,
        );
    }

    let now = Utc::now().timestamp();

    let p1_toml = r#"instance_name = "office-mesh"
hostname = "workstation-win11"
dhcp = true
listeners = ["tcp://0.0.0.0:11010", "udp://0.0.0.0:11010", "wg://0.0.0.0:11011"]

[network_identity]
network_name = "acme-office-mesh"
network_secret = "s3cr3t-k3y-2026"

[[peer]]
uri = "tcp://public.easytier.cn:11010"

[[proxy_network]]
cidr = "192.168.10.0/24"

[flags]
latency_first = true
private_mode = true
enable_kcp_proxy = true
accept_dns = true
"#;

    let p2_toml = r#"instance_name = "home-lab"
hostname = "workstation-win11"
ipv4 = "10.144.144.8/24"
dhcp = false

[network_identity]
network_name = "charon-homelab"
network_secret = "home-lab-secret"

[[peer]]
uri = "udp://home.example.com:11010"
"#;

    let p3_toml = r#"instance_name = "cloud-cluster"
dhcp = true

[network_identity]
network_name = "prod-k8s-vpc"
network_secret = "cluster-token-xyz"

[[peer]]
uri = "wss://relay.example.com:11012"
"#;

    let mut p1 = NetworkProfile::from_toml(
        Some(if lang == Language::ZhCn {
            "公司研发内网".to_string()
        } else {
            "Office Engineering".to_string()
        }),
        p1_toml,
        Some(RemoteConfigSource {
            url: "https://config.example.com/easytier/office.toml".to_string(),
            auto_update: true,
            interval_minutes: 60,
            restart_on_change: true,
            last_updated_unix: Some(now - 720),
            last_error: None,
            etag: Some("\"v2026.12\"".to_string()),
            content_sha256: Some("a8f3d21c90".to_string()),
        }),
    )
    .unwrap();
    p1.enabled = true;

    let mut p2 = NetworkProfile::from_toml(
        Some(if lang == Language::ZhCn {
            "家庭 NAS 组网".to_string()
        } else {
            "Home NAS Mesh".to_string()
        }),
        p2_toml,
        None,
    )
    .unwrap();
    p2.enabled = true;

    let p3 = NetworkProfile::from_toml(
        Some(if lang == Language::ZhCn {
            "海外集群订阅".to_string()
        } else {
            "Cloud Cluster Sync".to_string()
        }),
        p3_toml,
        Some(RemoteConfigSource {
            url: "https://ops.example.com/cluster.toml".to_string(),
            auto_update: true,
            interval_minutes: 30,
            restart_on_change: true,
            last_updated_unix: Some(now - 3600),
            last_error: None,
            etag: None,
            content_sha256: None,
        }),
    )
    .unwrap();

    let mut snapshots = HashMap::new();
    snapshots.insert(
        p1.id.clone(),
        RuntimeNetworkSnapshot {
            instance_id: p1.id.clone(),
            state: InstanceRunState::Running,
            dev_name: "et0".to_string(),
            virtual_ipv4: "10.126.126.5/24".to_string(),
            virtual_ipv6: String::new(),
            hostname: "workstation-win11".to_string(),
            version: easytier::VERSION.to_string(),
            nat_type: "FullCone".to_string(),
            peer_id: 439_804_259,
            listeners: vec![
                "tcp://0.0.0.0:11010".to_string(),
                "udp://0.0.0.0:11010".to_string(),
                "wg://0.0.0.0:11011".to_string(),
            ],
            proxy_cidrs: vec!["192.168.10.0/24".to_string()],
            peers: vec![
                PeerRowSnapshot {
                    hostname: "workstation-win11".to_string(),
                    virtual_ipv4: "10.126.126.5/24".to_string(),
                    conn_kind: PeerConnKind::Local,
                    cost: 0,
                    latency_ms: None,
                    loss_rate: 0.0,
                    rx_bytes: 0,
                    tx_bytes: 0,
                    tunnel_proto: "Local".to_string(),
                    nat_type: "FullCone".to_string(),
                    version: easytier::VERSION.to_string(),
                    proxy_cidrs: vec!["192.168.10.0/24".to_string()],
                },
                PeerRowSnapshot {
                    hostname: "macbook-pro-m4".to_string(),
                    virtual_ipv4: "10.126.126.12/24".to_string(),
                    conn_kind: PeerConnKind::P2p,
                    cost: 1,
                    latency_ms: Some(4.2),
                    loss_rate: 0.0,
                    rx_bytes: 284_500_000,
                    tx_bytes: 119_200_000,
                    tunnel_proto: "udp".to_string(),
                    nat_type: "FullCone".to_string(),
                    version: easytier::VERSION.to_string(),
                    proxy_cidrs: Vec::new(),
                },
                PeerRowSnapshot {
                    hostname: "shanghai-gpu-node".to_string(),
                    virtual_ipv4: "10.126.126.20/24".to_string(),
                    conn_kind: PeerConnKind::P2p,
                    cost: 1,
                    latency_ms: Some(11.8),
                    loss_rate: 0.0,
                    rx_bytes: 1_420_000_000,
                    tx_bytes: 632_000_000,
                    tunnel_proto: "quic".to_string(),
                    nat_type: "PortRestricted".to_string(),
                    version: easytier::VERSION.to_string(),
                    proxy_cidrs: vec!["172.20.0.0/16".to_string()],
                },
                PeerRowSnapshot {
                    hostname: "pixel-9-pro".to_string(),
                    virtual_ipv4: "10.126.126.31/24".to_string(),
                    conn_kind: PeerConnKind::Relay,
                    cost: 2,
                    latency_ms: Some(36.5),
                    loss_rate: 0.002,
                    rx_bytes: 48_900_000,
                    tx_bytes: 21_400_000,
                    tunnel_proto: "relay".to_string(),
                    nat_type: "Symmetric".to_string(),
                    version: easytier::VERSION.to_string(),
                    proxy_cidrs: Vec::new(),
                },
            ],
            events: vec![
                "[10:12:04] TUN interface et0 initialized (10.126.126.5/24)".to_string(),
                "[10:12:05] Connected to tcp://public.easytier.cn:11010".to_string(),
                "[10:12:06] P2P tunnel established with macbook-pro-m4 via UDP (4.2ms)".to_string(),
                "[10:12:08] P2P tunnel established with shanghai-gpu-node via QUIC (11.8ms)"
                    .to_string(),
            ],
            total_rx_bytes: 1_753_400_000,
            total_tx_bytes: 772_600_000,
            p2p_count: 2,
            relay_count: 1,
            avg_latency_ms: Some(17.5),
        },
    );

    snapshots.insert(
        p2.id.clone(),
        RuntimeNetworkSnapshot {
            instance_id: p2.id.clone(),
            state: InstanceRunState::Running,
            dev_name: "et1".to_string(),
            virtual_ipv4: "10.144.144.8/24".to_string(),
            virtual_ipv6: String::new(),
            hostname: "workstation-win11".to_string(),
            version: easytier::VERSION.to_string(),
            nat_type: "FullCone".to_string(),
            peer_id: 912_341_110,
            listeners: vec!["udp://0.0.0.0:11010".to_string()],
            proxy_cidrs: Vec::new(),
            peers: Vec::new(),
            events: Vec::new(),
            total_rx_bytes: 12_800_000,
            total_tx_bytes: 8_400_000,
            p2p_count: 1,
            relay_count: 0,
            avg_latency_ms: Some(2.4),
        },
    );

    // Realistic 60-second live throughput series (bytes/sec)
    let mut traffic = HashMap::new();
    let mut samples = Vec::with_capacity(60);
    for i in 0..60 {
        let t = i as f64;
        let rx_burst = 5.4 * (-(t - 42.0).powi(2) / 55.0).exp();
        let tx_burst = 2.6 * (-(t - 28.0).powi(2) / 48.0).exp();
        let rx_mb = 5.8 + 3.2 * (t * 0.14).sin() + 1.8 * (t * 0.29 + 1.0).cos() + rx_burst;
        let tx_mb = 2.6 + 1.4 * (t * 0.16 + 0.6).sin() + 0.9 * (t * 0.25).cos() + tx_burst;
        samples.push(TrafficSample {
            rx_bps: rx_mb.max(0.6) * 1024.0 * 1024.0,
            tx_bps: tx_mb.max(0.3) * 1024.0 * 1024.0,
        });
    }
    traffic.insert(p1.id.clone(), TrafficHistory::from_samples(samples));

    let sel = Some(p1.id.clone());
    EasyTierApp::new_demo(
        settings,
        vec![p1, p2, p3],
        snapshots,
        traffic,
        sel,
        custom_titlebar,
    )
}
