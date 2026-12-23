use cpui::{IconName, Style, Ui};
use easytier::common::config::TomlConfigLoader;

use crate::i18n::{Language, tr};
use crate::model::{
    COMPRESS_ALGOS, ENCRYPTION_ALGOS, NetworkProfile, PRESET_PUBLIC_SERVERS, PortForwardDraft,
    ProfileEditorState, UPDATE_INTERVAL_MINS,
};
use crate::ui::widgets::{
    field_label, format_timestamp, help_tip, section_title, surface_card, switch_row,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EditorTab {
    #[default]
    Basic,
    Routing,
    Advanced,
    Remote,
    RawToml,
}

pub enum EditorAction {
    None,
    Save,
    Reset,
    SyncRemoteNow,
    CopyToml,
    ExportToml,
}

pub fn render_editor_panel(
    ui: &mut Ui<'_>,
    lang: Language,
    profile: &NetworkProfile,
    ed: &mut ProfileEditorState,
    tab: &mut EditorTab,
    is_syncing: bool,
    narrow: bool,
) -> EditorAction {
    let mut action = EditorAction::None;

    surface_card(ui, |ui| {
        // Section header + tab bar
        ui.row()
            .w_fill()
            .justify_between()
            .items_center()
            .gap(8)
            .children(|ui| {
                section_title(
                    ui,
                    "cfg_params",
                    IconName::Wrench,
                    tr(lang, "配置参数", "Configuration"),
                    Some(tr(
                        lang,
                        "修改参数后点击右上角“保存”生效；若网络正在运行，保存将自动平滑重启该实例",
                        "Click Save after editing. Running networks restart automatically to apply changes.",
                    )),
                );
                if ed.dirty {
                    ui.row().gap(6).items_center().children(|ui| {
                        ui.badge(tr(lang, "未保存", "Unsaved")).warning();
                        if ui
                            .button(tr(lang, "重置", "Reset"))
                            .ghost()
                            .small()
                            .clicked()
                        {
                            action = EditorAction::Reset;
                        }
                        if ui
                            .button(tr(lang, "保存", "Save"))
                            .icon(IconName::Save)
                            .primary()
                            .small()
                            .clicked()
                        {
                            action = EditorAction::Save;
                        }
                    });
                }
            });

        let tabs = if narrow {
            [
                (EditorTab::Basic, tr(lang, "基础", "Basic")),
                (EditorTab::Routing, tr(lang, "路由", "Route")),
                (EditorTab::Advanced, tr(lang, "高级", "Adv")),
                (EditorTab::Remote, tr(lang, "远程", "Sync")),
                (EditorTab::RawToml, "TOML"),
            ]
        } else {
            [
                (EditorTab::Basic, tr(lang, "基础网络", "Basic")),
                (EditorTab::Routing, tr(lang, "路由与代理", "Routing")),
                (EditorTab::Advanced, tr(lang, "高级选项", "Advanced")),
                (EditorTab::Remote, tr(lang, "远程订阅", "Remote")),
                (EditorTab::RawToml, "TOML"),
            ]
        };
        if ui.tabs(tab, &tabs).line().changed()
            && *tab == EditorTab::RawToml
            && !ed.raw_toml_dirty
            && let Ok(toml) = ed.build_toml()
        {
            ed.raw_toml = toml;
            ed.raw_toml_error = None;
        }

        ui.column()
            .w_fill()
            .pt(4)
            .gap(14)
            .children(|ui| match *tab {
                EditorTab::Basic => render_basic_tab(ui, lang, ed, narrow),
                EditorTab::Routing => render_routing_tab(ui, lang, ed, narrow),
                EditorTab::Advanced => render_advanced_tab(ui, lang, ed, narrow),
                EditorTab::Remote => {
                    if let Some(a) = render_remote_tab(ui, lang, profile, ed, is_syncing, narrow) {
                        action = a;
                    }
                }
                EditorTab::RawToml => {
                    if let Some(a) = render_raw_toml_tab(ui, lang, ed) {
                        action = a;
                    }
                }
            });
    });

    action
}

fn render_basic_tab(ui: &mut Ui<'_>, lang: Language, ed: &mut ProfileEditorState, narrow: bool) {
    let col_min = if narrow { 220 } else { 320 };

    // Identity group
    ui.grid(col_min).w_fill().gap(12).children(|ui| {
        ui.column().w_fill().gap(6).children(|ui| {
            field_label(
                ui,
                "display_name",
                tr(lang, "配置名称", "Profile Name"),
                Some(tr(
                    lang,
                    "仅用于侧边栏和系统托盘菜单展示的名称",
                    "Display name shown in the sidebar and system tray menu",
                )),
            );
            if ui
                .text_input(&mut ed.display_name)
                .placeholder(tr(lang, "例如：公司内网", "e.g. Office Mesh"))
                .changed()
            {
                ed.dirty = true;
            }
        });

        ui.column().w_fill().gap(6).children(|ui| {
            field_label(
                ui,
                "hostname",
                tr(lang, "本机主机名", "Hostname"),
                Some(tr(
                    lang,
                    "在虚拟局域网和 MagicDNS 中标识本机的名称，留空使用系统主机名",
                    "Device hostname inside the virtual network and MagicDNS; defaults to OS hostname",
                )),
            );
            if ui
                .text_input(&mut ed.hostname)
                .placeholder(tr(lang, "留空自动获取", "Auto detect"))
                .changed()
            {
                ed.dirty = true;
                ed.raw_toml_dirty = false;
            }
        });

        ui.column().w_fill().gap(6).children(|ui| {
            field_label(
                ui,
                "net_name",
                tr(lang, "网络名称", "Network Name"),
                Some(tr(
                    lang,
                    "同一虚拟网络内所有节点必须填写相同的网络名称与密钥",
                    "All peers in the same virtual network must share the same network name and secret",
                )),
            );
            if ui
                .text_input(&mut ed.network_name)
                .placeholder("my-network")
                .changed()
            {
                ed.dirty = true;
                ed.raw_toml_dirty = false;
            }
        });

        ui.column().w_fill().gap(6).children(|ui| {
            field_label(
                ui,
                "net_secret",
                tr(lang, "网络密钥", "Network Secret"),
                Some(tr(
                    lang,
                    "用于加密通信和网络鉴权，请使用足够复杂的随机字符串",
                    "Shared secret used to authenticate and encrypt traffic between nodes",
                )),
            );
            if ui
                .text_input(&mut ed.network_secret)
                .password()
                .revealable()
                .placeholder("••••••••")
                .changed()
            {
                ed.dirty = true;
                ed.raw_toml_dirty = false;
            }
        });
    });

    ui.separator();

    // Virtual IPv4 section
    ui.column().w_fill().gap(10).children(|ui| {
        if switch_row(
            ui,
            "dhcp",
            &mut ed.dhcp,
            tr(
                lang,
                "自动分配虚拟 IP (DHCP)",
                "Auto-assign Virtual IP (DHCP)",
            ),
            tr(
                lang,
                "由 EasyTier 分布式自动分配虚拟 IPv4 地址，避免手动配置冲突",
                "Automatically allocate a conflict-free virtual IPv4 address via distributed DHCP",
            ),
        ) {
            ed.dirty = true;
            ed.raw_toml_dirty = false;
        }

        if !ed.dhcp {
            ui.row().w_fill().gap(10).items_end().children(|ui| {
                ui.column().w_fill().gap(6).children(|ui| {
                    field_label(
                        ui,
                        "vip",
                        tr(lang, "虚拟 IPv4 地址", "Virtual IPv4"),
                        Some(tr(
                            lang,
                            "手动指定本机在虚拟网中的固定 IPv4，如 10.126.126.1",
                            "Static virtual IPv4 address for this node, e.g. 10.126.126.1",
                        )),
                    );
                    if ui
                        .text_input(&mut ed.virtual_ipv4)
                        .placeholder("10.126.126.1")
                        .changed()
                    {
                        ed.dirty = true;
                        ed.raw_toml_dirty = false;
                    }
                });
                ui.column().w(96).gap(6).children(|ui| {
                    field_label(ui, "netlen", tr(lang, "掩码位", "Prefix"), None);
                    if ui
                        .text_input(&mut ed.network_length)
                        .placeholder("24")
                        .changed()
                    {
                        ed.dirty = true;
                        ed.raw_toml_dirty = false;
                    }
                });
            });
        }
    });

    ui.separator();

    // Networking method & peers
    ui.column().w_fill().gap(10).children(|ui| {
        ui.row().w_fill().gap(8).items_center().justify_between().children(|ui| {
            field_label(
                ui,
                "net_method",
                tr(lang, "组网方式", "Networking Mode"),
                Some(tr(
                    lang,
                    "公共服务器：借用共享中继节点发现对端并尝试 P2P；手动节点：连接自建节点列表；独立模式：仅监听等待他人接入",
                    "Public Server: use shared relay for discovery & P2P; Manual: connect to custom peer URIs; Standalone: listen only",
                )),
            );
            let seg = ui.segmented(&mut ed.networking_method).small();
            if seg.children(|g| {
                g.item(0, tr(lang, "公共服务器", "Public"));
                g.item(1, tr(lang, "手动节点", "Manual"));
                g.item(2, tr(lang, "独立监听", "Standalone"));
            }) {
                ed.dirty = true;
                ed.raw_toml_dirty = false;
            }
        });

        match ed.networking_method {
            0 => {
                ui.column().w_fill().gap(8).children(|ui| {
                    field_label(
                        ui,
                        "pub_srv",
                        tr(lang, "公共服务器地址", "Public Server URI"),
                        Some(tr(
                            lang,
                            "填写 tcp://、udp://、wg://、ws:// 或 wss:// 格式的共享节点地址",
                            "Shared peer URI using tcp://, udp://, wg://, ws://, or wss://",
                        )),
                    );
                    if ui
                        .text_input(&mut ed.public_server_url)
                        .placeholder("tcp://public.easytier.cn:11010")
                        .changed()
                    {
                        ed.dirty = true;
                        ed.raw_toml_dirty = false;
                    }
                    ui.flow().gap(6).children(|ui| {
                        for (uri, label) in PRESET_PUBLIC_SERVERS {
                            if ui.button(*label).outline().small().clicked() {
                                ed.public_server_url = (*uri).to_string();
                                ed.dirty = true;
                                ed.raw_toml_dirty = false;
                            }
                        }
                    });
                });
            }
            1 => {
                ui.column().w_fill().gap(6).children(|ui| {
                    field_label(
                        ui,
                        "manual_peers",
                        tr(lang, "对等节点列表 (每行一个)", "Peer URIs (one per line)"),
                        Some(tr(
                            lang,
                            "可同时填写多个节点地址以提高可用性，例如 tcp://1.2.3.4:11010",
                            "Specify one or more peer URIs for redundancy, e.g. tcp://1.2.3.4:11010",
                        )),
                    );
                    if ui
                        .text_input(&mut ed.peer_urls_text)
                        .multiline(4)
                        .placeholder("tcp://1.2.3.4:11010\nudp://5.6.7.8:11010")
                        .changed()
                    {
                        ed.dirty = true;
                        ed.raw_toml_dirty = false;
                    }
                });
            }
            _ => {}
        }
    });
}

fn render_routing_tab(ui: &mut Ui<'_>, lang: Language, ed: &mut ProfileEditorState, narrow: bool) {
    let col_min = if narrow { 220 } else { 260 };

    ui.grid(col_min).w_fill().gap(12).children(|ui| {
        ui.column().w_fill().gap(6).children(|ui| {
            field_label(
                ui,
                "proxy_cidrs",
                tr(lang, "子网代理 (CIDR)", "Subnet Proxy CIDRs"),
                Some(tr(
                    lang,
                    "每行一个网段，将本机可访问的局域网共享给其他节点，支持映射格式如 192.168.1.0/24->10.1.0.0/24",
                    "Expose local subnets to peers (one per line). Supports NAT mapping: 192.168.1.0/24->10.1.0.0/24",
                )),
            );
            if ui
                .text_input(&mut ed.proxy_cidrs_text)
                .multiline(3)
                .placeholder("192.168.1.0/24")
                .changed()
            {
                ed.dirty = true;
                ed.raw_toml_dirty = false;
            }
        });

        ui.column().w_fill().gap(6).children(|ui| {
            field_label(
                ui,
                "exit_nodes",
                tr(lang, "使用的出口节点 IP", "Exit Node IPs"),
                Some(tr(
                    lang,
                    "每行填写一个开启了出口节点功能的远端虚拟 IP，流量将通过该节点转发",
                    "Virtual IPs of remote exit nodes to route outbound traffic through (one per line)",
                )),
            );
            if ui
                .text_input(&mut ed.exit_nodes_text)
                .multiline(3)
                .placeholder("10.126.126.1")
                .changed()
            {
                ed.dirty = true;
                ed.raw_toml_dirty = false;
            }
        });
    });

    ui.separator();

    ui.column().w_fill().gap(8).children(|ui| {
        if switch_row(
            ui,
            "enable_exit_node",
            &mut ed.enable_exit_node,
            tr(lang, "允许本机作为出口节点", "Allow as Exit Node"),
            tr(
                lang,
                "开启后，虚拟网络内其他节点可将公网流量经由本机转发",
                "Allow other mesh peers to route their internet traffic through this device",
            ),
        ) {
            ed.dirty = true;
            ed.raw_toml_dirty = false;
        }

        if switch_row(
            ui,
            "enable_manual_routes",
            &mut ed.enable_manual_routes,
            tr(lang, "自定义路由白名单", "Custom Route Whitelist"),
            tr(
                lang,
                "仅接受以下列出的子网代理路由，留空则不自动写入任何代理路由",
                "Accept only the listed CIDR routes from remote subnet proxies",
            ),
        ) {
            ed.dirty = true;
            ed.raw_toml_dirty = false;
        }

        if ed.enable_manual_routes
            && ui
                .text_input(&mut ed.routes_text)
                .multiline(3)
                .placeholder("10.0.0.0/8")
                .changed()
            {
                ed.dirty = true;
                ed.raw_toml_dirty = false;
            }

        if switch_row(
            ui,
            "enable_socks5",
            &mut ed.enable_socks5,
            tr(lang, "启用内置 SOCKS5 代理", "Built-in SOCKS5 Proxy"),
            tr(
                lang,
                "在本地开启 SOCKS5 服务，无需虚拟网卡也可通过代理访问虚拟网和子网资源",
                "Run a local SOCKS5 server to access mesh peers and subnets without relying on TUN routes",
            ),
        ) {
            ed.dirty = true;
            ed.raw_toml_dirty = false;
        }

        if ed.enable_socks5 {
            ui.row().w_fill().gap(10).items_center().children(|ui| {
                ui.text(tr(lang, "SOCKS5 端口", "SOCKS5 Port")).text_sm();
                if ui
                    .text_input(&mut ed.socks5_port)
                    .w(120)
                    .placeholder("1080")
                    .changed()
                {
                    ed.dirty = true;
                    ed.raw_toml_dirty = false;
                }
            });
        }
    });

    ui.separator();

    // Port forwards
    ui.column().w_fill().gap(8).children(|ui| {
        ui.row()
            .w_fill()
            .justify_between()
            .items_center()
            .children(|ui| {
                field_label(
                    ui,
                    "port_forwards",
                    tr(lang, "端口转发规则", "Port Forwards"),
                    Some(tr(
                        lang,
                        "将本地端口流量直接转发至虚拟网络内指定节点的端口",
                        "Forward traffic from a local bind address to a destination inside the mesh",
                    )),
                );
                if ui
                    .button(tr(lang, "添加规则", "Add Rule"))
                    .icon(IconName::Plus)
                    .outline()
                    .small()
                    .clicked()
                {
                    ed.port_forwards.push(PortForwardDraft {
                        proto: "tcp".to_string(),
                        bind_ip: "127.0.0.1".to_string(),
                        bind_port: "8080".to_string(),
                        dst_ip: "10.126.126.2".to_string(),
                        dst_port: "80".to_string(),
                    });
                    ed.dirty = true;
                    ed.raw_toml_dirty = false;
                }
            });

        let mut remove_idx = None;
        for (i, pf) in ed.port_forwards.iter_mut().enumerate() {
            ui.key(i, |ui| {
                ui.flow().gap(6).children(|ui| {
                    if ui.text_input(&mut pf.proto).w(64).placeholder("tcp").changed() {
                        ed.dirty = true;
                        ed.raw_toml_dirty = false;
                    }
                    if ui
                        .text_input(&mut pf.bind_ip)
                        .w(120)
                        .placeholder("127.0.0.1")
                        .changed()
                    {
                        ed.dirty = true;
                        ed.raw_toml_dirty = false;
                    }
                    if ui
                        .text_input(&mut pf.bind_port)
                        .w(72)
                        .placeholder("8080")
                        .changed()
                    {
                        ed.dirty = true;
                        ed.raw_toml_dirty = false;
                    }
                    ui.text("→").muted();
                    if ui
                        .text_input(&mut pf.dst_ip)
                        .w(120)
                        .placeholder("10.126.126.2")
                        .changed()
                    {
                        ed.dirty = true;
                        ed.raw_toml_dirty = false;
                    }
                    if ui
                        .text_input(&mut pf.dst_port)
                        .w(72)
                        .placeholder("80")
                        .changed()
                    {
                        ed.dirty = true;
                        ed.raw_toml_dirty = false;
                    }
                    if ui
                        .button(tr(lang, "删除", "Remove"))
                        .icon(IconName::Trash)
                        .icon_only()
                        .ghost()
                        .small()
                        .tooltip(tr(lang, "删除此转发规则", "Remove forward rule"))
                        .clicked()
                    {
                        remove_idx = Some(i);
                    }
                });
            });
        }
        if let Some(idx) = remove_idx {
            ed.port_forwards.remove(idx);
            ed.dirty = true;
            ed.raw_toml_dirty = false;
        }
    });
}

fn render_advanced_tab(ui: &mut Ui<'_>, lang: Language, ed: &mut ProfileEditorState, narrow: bool) {
    let col_min = if narrow { 220 } else { 250 };

    // Listeners & transport inputs
    ui.grid(col_min).w_fill().gap(12).children(|ui| {
        ui.column().w_fill().gap(6).children(|ui| {
            field_label(
                ui,
                "listeners",
                tr(lang, "监听地址", "Listeners"),
                Some(tr(
                    lang,
                    "每行一个本地监听 URI（如 tcp://0.0.0.0:11010、udp://0.0.0.0:11010、wg://0.0.0.0:11011）",
                    "Local listening URIs, one per line (e.g. tcp://0.0.0.0:11010, udp://0.0.0.0:11010)",
                )),
            );
            if ui
                .text_input(&mut ed.listener_urls_text)
                .multiline(3)
                .placeholder("tcp://0.0.0.0:11010\nudp://0.0.0.0:11010")
                .changed()
            {
                ed.dirty = true;
                ed.raw_toml_dirty = false;
            }
        });

        ui.column().w_fill().gap(6).children(|ui| {
            field_label(
                ui,
                "mapped_listeners",
                tr(lang, "公网映射地址", "Mapped Listeners"),
                Some(tr(
                    lang,
                    "端口映射或 DDNS 场景下手动通告给其他节点的公网可达地址",
                    "Publicly reachable URIs advertised to peers behind port forwarding or DDNS",
                )),
            );
            if ui
                .text_input(&mut ed.mapped_listeners_text)
                .multiline(3)
                .placeholder("tcp://example.com:11010")
                .changed()
            {
                ed.dirty = true;
                ed.raw_toml_dirty = false;
            }
        });

        ui.column().w_fill().gap(6).children(|ui| {
            field_label(
                ui,
                "dev_name",
                tr(lang, "虚拟网卡名称", "TUN Device Name"),
                Some(tr(
                    lang,
                    "自定义操作系统中创建的虚拟网卡名，留空自动分配",
                    "Custom TUN interface name; leave empty for automatic naming",
                )),
            );
            if ui
                .text_input(&mut ed.dev_name)
                .placeholder(tr(lang, "留空自动", "Auto"))
                .changed()
            {
                ed.dirty = true;
                ed.raw_toml_dirty = false;
            }
        });

        ui.column().w_fill().gap(6).children(|ui| {
            field_label(
                ui,
                "mtu",
                "MTU",
                Some(tr(
                    lang,
                    "虚拟网卡最大传输单元（字节），留空使用默认值（通常 1380）",
                    "Maximum transmission unit in bytes; leave blank for default (1380)",
                )),
            );
            if ui.text_input(&mut ed.mtu).placeholder("1380").changed() {
                ed.dirty = true;
                ed.raw_toml_dirty = false;
            }
        });

        ui.column().w_fill().gap(6).children(|ui| {
            field_label(
                ui,
                "enc_algo",
                tr(lang, "加密算法", "Encryption"),
                Some(tr(
                    lang,
                    "节点间数据包端到端加密算法，全网节点需保持一致",
                    "End-to-end packet encryption algorithm; must match across peers",
                )),
            );
            if ui
                .select(&mut ed.encryption_algo, ENCRYPTION_ALGOS)
                .w_fill()
                .changed()
            {
                ed.dirty = true;
                ed.raw_toml_dirty = false;
            }
        });

        ui.column().w_fill().gap(6).children(|ui| {
            field_label(
                ui,
                "comp_algo",
                tr(lang, "数据压缩", "Compression"),
                Some(tr(
                    lang,
                    "启用 Zstd 压缩可节省带宽，但会增加少量 CPU 开销",
                    "Zstd compression saves bandwidth at the cost of slight CPU usage",
                )),
            );
            if ui
                .select(&mut ed.compress_algo, COMPRESS_ALGOS)
                .w_fill()
                .changed()
            {
                ed.dirty = true;
                ed.raw_toml_dirty = false;
            }
        });
    });

    ui.separator();

    // Feature toggles in clean responsive 2-column grid (zero tiny paragraphs — pure `?` hover tips!)
    let mut dirty = false;
    ui.grid(col_min).w_fill().gap(10).children(|ui| {
        dirty |= switch_row(
            ui,
            "latency_first",
            &mut ed.latency_first,
            tr(lang, "延迟优先路由", "Latency-First Routing"),
            tr(
                lang,
                "优先选择 RTT 延迟最低的路径（即使经过中继），而非单纯最少跳数",
                "Prefer lowest-latency path even via relay instead of fewest hops",
            ),
        );
        dirty |= switch_row(
            ui,
            "private_mode",
            &mut ed.enable_private_mode,
            tr(lang, "私有模式", "Private Mode"),
            tr(
                lang,
                "拒绝为不同网络名称的外部网络提供中继转发，自建节点强烈建议开启",
                "Prevent unauthorized networks from relaying traffic through this node",
            ),
        );
        dirty |= switch_row(
            ui,
            "magic_dns",
            &mut ed.enable_magic_dns,
            tr(lang, "MagicDNS 域名解析", "MagicDNS"),
            tr(
                lang,
                "自动将虚拟网内各节点主机名解析为虚拟 IP（如 hostname.et.net）",
                "Resolve virtual peer hostnames automatically via built-in DNS",
            ),
        );
        dirty |= switch_row(
            ui,
            "multi_thread",
            &mut ed.multi_thread,
            tr(lang, "多线程运行", "Multi-Threaded Runtime"),
            tr(
                lang,
                "使用多线程调度器提升高吞吐场景下的转发性能",
                "Use multi-threaded Tokio worker pool for higher throughput",
            ),
        );
        dirty |= switch_row(
            ui,
            "kcp_proxy",
            &mut ed.enable_kcp_proxy,
            tr(lang, "KCP 代理加速", "KCP Proxy"),
            tr(
                lang,
                "将虚拟网内 TCP 流量通过 KCP 封装传输，显著降低高丢包网络下的卡顿",
                "Tunnel inner TCP over KCP to improve latency on lossy links",
            ),
        );
        dirty |= switch_row(
            ui,
            "quic_proxy",
            &mut ed.enable_quic_proxy,
            tr(lang, "QUIC 代理加速", "QUIC Proxy"),
            tr(
                lang,
                "将虚拟网内 TCP 流量通过 QUIC 代理传输，兼顾抗丢包与拥塞控制",
                "Proxy inner TCP streams over QUIC for better loss recovery",
            ),
        );
        dirty |= switch_row(
            ui,
            "udp_fec",
            &mut ed.enable_udp_fec,
            tr(lang, "UDP 前向纠错 (FEC)", "UDP FEC"),
            tr(
                lang,
                "为原生 UDP 隧道添加前向纠错冗余包，降低弱网丢包率",
                "Enable connection-local forward error correction on native UDP tunnels",
            ),
        );
        dirty |= switch_row(
            ui,
            "p2p_only",
            &mut ed.p2p_only,
            tr(lang, "仅 P2P 直连", "P2P Only"),
            tr(
                lang,
                "禁止走中继节点转发数据，仅与可 P2P 直连的节点通信",
                "Disable data relay fallback and communicate only via direct P2P links",
            ),
        );
        dirty |= switch_row(
            ui,
            "disable_p2p",
            &mut ed.disable_p2p,
            tr(lang, "禁用 P2P 打洞", "Disable P2P"),
            tr(
                lang,
                "仅通过手动配置的节点转发，不主动尝试 NAT 穿透",
                "Disable automatic NAT traversal and route only through configured peers",
            ),
        );
        dirty |= switch_row(
            ui,
            "disable_ipv6",
            &mut ed.disable_ipv6,
            tr(lang, "禁用 IPv6", "Disable IPv6"),
            tr(
                lang,
                "不监听或拨号 IPv6 地址，仅使用 IPv4 通信",
                "Disable IPv6 listeners and outbound IPv6 dialing",
            ),
        );
        dirty |= switch_row(
            ui,
            "no_tun",
            &mut ed.no_tun,
            tr(lang, "无 TUN 网卡模式", "No TUN Mode"),
            tr(
                lang,
                "不创建操作系统虚拟网卡（可配合内置 SOCKS5 或端口转发使用，无需管理员权限）",
                "Skip creating an OS TUN interface (use with SOCKS5 or port forwards without root)",
            ),
        );
        dirty |= switch_row(
            ui,
            "use_smoltcp",
            &mut ed.use_smoltcp,
            tr(lang, "用户态协议栈 (smoltcp)", "Userspace Stack (smoltcp)"),
            tr(
                lang,
                "使用用户态 TCP/IP 协议栈处理子网代理与出口转发，无需配置系统防火墙 NAT",
                "Use userspace smoltcp stack for subnet proxy and exit forwarding",
            ),
        );
        dirty |= switch_row(
            ui,
            "disable_enc",
            &mut ed.disable_encryption,
            tr(lang, "关闭数据包加密", "Disable Encryption"),
            tr(
                lang,
                "关闭虚拟网端到端加密以降低低性能设备 CPU 占用（仅限可信内网使用）",
                "Turn off packet encryption to save CPU on trusted networks only",
            ),
        );
        dirty |= switch_row(
            ui,
            "disable_upnp",
            &mut ed.disable_upnp,
            tr(lang, "禁用 UPnP 映射", "Disable UPnP"),
            tr(
                lang,
                "不向路由器发送 UPnP/NAT-PMP 自动端口映射请求",
                "Do not request automatic router port mapping via UPnP/NAT-PMP",
            ),
        );
        dirty |= switch_row(
            ui,
            "bind_device",
            &mut ed.bind_device,
            tr(lang, "绑定物理网卡", "Bind Physical Device"),
            tr(
                lang,
                "将外网套接字绑定到物理出口网卡，避免与虚拟网路由产生回环",
                "Bind outbound sockets to physical interfaces to prevent routing loops",
            ),
        );
        dirty |= switch_row(
            ui,
            "relay_rpc",
            &mut ed.relay_all_peer_rpc,
            tr(lang, "转发所有 RPC 包", "Relay All Peer RPC"),
            tr(
                lang,
                "允许为非本网络的对等节点转发控制面 RPC 数据包",
                "Relay control-plane RPC packets even for foreign networks",
            ),
        );
    });

    if dirty {
        ed.dirty = true;
        ed.raw_toml_dirty = false;
    }
}

fn render_remote_tab(
    ui: &mut Ui<'_>,
    lang: Language,
    profile: &NetworkProfile,
    ed: &mut ProfileEditorState,
    is_syncing: bool,
    narrow: bool,
) -> Option<EditorAction> {
    let mut action = None;
    let t = ui.theme();

    if switch_row(
        ui,
        "has_remote",
        &mut ed.has_remote,
        tr(lang, "绑定远程配置文件链接", "Link Remote Config URL"),
        tr(
            lang,
            "开启后可从 HTTP/HTTPS 链接自动拉取最新 EasyTier TOML 配置并按周期定时更新",
            "Fetch EasyTier TOML configuration from an HTTP/HTTPS URL and refresh on a schedule",
        ),
    ) {
        ed.dirty = true;
    }

    if !ed.has_remote {
        return None;
    }

    ui.column().w_fill().gap(12).children(|ui| {
        ui.column().w_fill().gap(6).children(|ui| {
            field_label(
                ui,
                "remote_url",
                tr(lang, "远程配置 URL", "Remote Config URL"),
                Some(tr(
                    lang,
                    "指向有效 EasyTier TOML 文件的 HTTP 或 HTTPS 地址",
                    "HTTP/HTTPS URL serving a valid EasyTier TOML configuration file",
                )),
            );
            if ui
                .text_input(&mut ed.remote_url)
                .placeholder("https://example.com/easytier.toml")
                .changed()
            {
                ed.dirty = true;
            }
        });

        let col_min = if narrow { 220 } else { 240 };
        ui.grid(col_min).w_fill().gap(12).children(|ui| {
            ui.column().w_fill().gap(6).children(|ui| {
                if switch_row(
                    ui,
                    "auto_update",
                    &mut ed.remote_auto_update,
                    tr(lang, "定时自动更新", "Scheduled Auto-Update"),
                    tr(
                        lang,
                        "按设定周期在后台静默检查远程配置变更并自动更新本地配置",
                        "Periodically check the remote URL in the background and update when changed",
                    ),
                ) {
                    ed.dirty = true;
                }
            });

            ui.column().w_fill().gap(6).children(|ui| {
                field_label(
                    ui,
                    "interval",
                    tr(lang, "更新频率", "Refresh Interval"),
                    Some(tr(
                        lang,
                        "后台定时拉取远程配置的时间间隔",
                        "How frequently to check the remote URL for updates",
                    )),
                );
                let interval_options: [(usize, &str); 6] = [
                    (0, tr(lang, "每 15 分钟", "Every 15 min")),
                    (1, tr(lang, "每 30 分钟", "Every 30 min")),
                    (2, tr(lang, "每 1 小时", "Every 1 hour")),
                    (3, tr(lang, "每 6 小时", "Every 6 hours")),
                    (4, tr(lang, "每 12 小时", "Every 12 hours")),
                    (5, tr(lang, "每 24 小时", "Every 24 hours")),
                ];
                if ui
                    .select(&mut ed.remote_interval_idx, &interval_options)
                    .w_fill()
                    .disabled(!ed.remote_auto_update)
                    .changed()
                {
                    ed.dirty = true;
                }
            });
        });

        if switch_row(
            ui,
            "restart_on_change",
            &mut ed.remote_restart_on_change,
            tr(lang, "配置变更时自动重启网络", "Auto-Restart on Change"),
            tr(
                lang,
                "当此配置处于运行中且远程 TOML 内容发生变化时，自动使用新配置平滑重启",
                "If this network is running and the remote TOML changes, automatically restart with the new config",
            ),
        ) {
            ed.dirty = true;
        }

        // Sync status card
        if let Some(ref remote) = profile.remote {
            let status_style = Style::row()
                .w_fill()
                .p(12)
                .gap(12)
                .items_center()
                .justify_between()
                .bg(t.muted)
                .rounded(t.radius);
            ui.container(status_style).children(|ui| {
                ui.column().gap(4).children(|ui| {
                    ui.row().gap(8).items_center().children(|ui| {
                        ui.text(tr(lang, "上次同步:", "Last synced:"))
                            .text_sm()
                            .muted();
                        ui.text(format_timestamp(remote.last_updated_unix, lang))
                            .text_sm()
                            .mono()
                            .font_medium();
                        let mins = UPDATE_INTERVAL_MINS
                            .get(ed.remote_interval_idx)
                            .copied()
                            .unwrap_or(60);
                        ui.badge(format!("{mins}m"));
                    });
                    if let Some(ref err) = remote.last_error {
                        ui.text(err).text_sm().text_color(t.danger);
                    }
                });

                let sync_lbl = if is_syncing {
                    tr(lang, "同步中...", "Syncing...")
                } else {
                    tr(lang, "立即同步", "Sync Now")
                };
                if ui
                    .button(sync_lbl)
                    .icon(IconName::Refresh)
                    .outline()
                    .small()
                    .disabled(is_syncing || ed.remote_url.trim().is_empty())
                    .clicked()
                {
                    action = Some(EditorAction::SyncRemoteNow);
                }
            });
        }
    });

    action
}

fn render_raw_toml_tab(
    ui: &mut Ui<'_>,
    lang: Language,
    ed: &mut ProfileEditorState,
) -> Option<EditorAction> {
    let mut action = None;
    let t = ui.theme();

    ui.row()
        .w_fill()
        .justify_between()
        .items_center()
        .gap(8)
        .children(|ui| {
            ui.row().gap(6).items_center().children(|ui| {
                if ed.raw_toml_error.is_none() {
                    ui.badge(tr(lang, "TOML 语法有效", "Valid TOML"))
                        .success()
                        .icon(IconName::Check);
                } else {
                    ui.badge(tr(lang, "TOML 语法错误", "TOML Error"))
                        .danger()
                        .icon(IconName::Alert);
                }
                help_tip(
                    ui,
                    "raw_toml_tip",
                    tr(
                        lang,
                        "可直接编辑完整 EasyTier TOML（支持 ACL、VPN Portal、自定义 DNS 等全部高级字段）",
                        "Edit complete EasyTier TOML directly, including ACL, VPN Portal, and custom DNS zones",
                    ),
                );
            });

            ui.row().gap(6).items_center().children(|ui| {
                if ui
                    .button(tr(lang, "粘贴覆盖", "Paste"))
                    .icon(IconName::Clipboard)
                    .outline()
                    .small()
                    .clicked()
                    && let Some(clip) = ui.clipboard_text()
                        && !clip.trim().is_empty()
                    {
                        ed.raw_toml = clip;
                        ed.raw_toml_dirty = true;
                        ed.dirty = true;
                        ed.raw_toml_error = TomlConfigLoader::new_from_str(&ed.raw_toml)
                            .err()
                            .map(|e| e.to_string());
                    }
                if ui
                    .button(tr(lang, "复制", "Copy"))
                    .icon(IconName::Copy)
                    .outline()
                    .small()
                    .clicked()
                {
                    action = Some(EditorAction::CopyToml);
                }
                #[cfg(not(target_os = "android"))]
                if ui
                    .button(tr(lang, "导出", "Export"))
                    .icon(IconName::Download)
                    .outline()
                    .small()
                    .clicked()
                {
                    action = Some(EditorAction::ExportToml);
                }
            });
        });

    if ui
        .text_input(&mut ed.raw_toml)
        .multiline(16)
        .placeholder("# EasyTier TOML configuration")
        .changed()
    {
        ed.raw_toml_dirty = true;
        ed.dirty = true;
        ed.raw_toml_error = TomlConfigLoader::new_from_str(&ed.raw_toml)
            .err()
            .map(|e| e.to_string());
    }

    if let Some(ref err) = ed.raw_toml_error {
        ui.text(err).text_sm().text_color(t.danger);
    }

    action
}
