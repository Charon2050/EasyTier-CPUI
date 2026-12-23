use cpui::{Align, IconName, Sort, SortDirection, Style, TableColumn, Ui};

use crate::i18n::{Language, tr};
use crate::model::{InstanceRunState, PeerConnKind, RuntimeNetworkSnapshot};
use crate::ui::widgets::{format_bytes, metric_card, section_title, surface_card};

#[derive(Default)]
pub struct ConnectionViewState {
    pub peer_sort: Option<Sort>,
    pub selected_peer: Option<usize>,
    pub show_events: bool,
}

pub enum ConnectionAction {
    None,
    RetryStart,
}

pub fn render_connection_panel(
    ui: &mut Ui<'_>,
    lang: Language,
    snap: &RuntimeNetworkSnapshot,
    view: &mut ConnectionViewState,
    narrow: bool,
) -> ConnectionAction {
    let mut action = ConnectionAction::None;
    let t = ui.theme();

    ui.column().w_fill().gap(12).children(|ui| {
        // Error banner if instance failed
        if let InstanceRunState::Error(ref err) = snap.state {
            ui.alert(err)
                .title(tr(lang, "网络启动失败", "Network Error"))
                .danger();
            ui.row().gap(8).children(|ui| {
                if ui
                    .button(tr(lang, "重试启动", "Retry"))
                    .icon(IconName::Refresh)
                    .outline()
                    .small()
                    .clicked()
                {
                    action = ConnectionAction::RetryStart;
                }
            });
            return;
        }

        // Starting indicator
        if snap.state == InstanceRunState::Starting {
            surface_card(ui, |ui| {
                ui.row().w_fill().gap(10).items_center().children(|ui| {
                    ui.spinner().size(18);
                    ui.text(tr(lang, "正在初始化虚拟网卡并连接节点...", "Initializing interface and connecting to peers..."))
                        .font_medium();
                });
            });
            return;
        }

        // Running: live KPI metric strip
        let card_min = if narrow { 150 } else { 180 };
        let vip_display = if snap.virtual_ipv4.is_empty() {
            tr(lang, "分配中...", "Assigning...").to_string()
        } else {
            snap.virtual_ipv4.clone()
        };
        let vip_bare = snap
            .virtual_ipv4
            .split('/')
            .next()
            .unwrap_or(&snap.virtual_ipv4);

        let peers_summary = format!(
            "{} (P2P {} / {} {})",
            snap.p2p_count + snap.relay_count,
            snap.p2p_count,
            tr(lang, "中继", "Relay"),
            snap.relay_count
        );
        let traffic_summary = format!(
            "↓{}  ↑{}",
            format_bytes(snap.total_rx_bytes),
            format_bytes(snap.total_tx_bytes)
        );
        let nat_summary = if let Some(lat) = snap.avg_latency_ms {
            format!("{} · {:.1} ms", snap.nat_type, lat)
        } else {
            snap.nat_type.clone()
        };

        ui.grid(card_min).w_fill().gap(10).children(|ui| {
            metric_card(
                ui,
                IconName::Globe,
                tr(lang, "虚拟 IPv4", "Virtual IPv4"),
                &vip_display,
                t.accent,
                Some(vip_bare),
                Some(tr(lang, "复制 IP", "Copy IP")),
            );
            metric_card(
                ui,
                IconName::Users,
                tr(lang, "已连接节点", "Connected Peers"),
                &peers_summary,
                t.success,
                None,
                None,
            );
            metric_card(
                ui,
                IconName::ArrowLeftRight,
                tr(lang, "累计流量", "Traffic"),
                &traffic_summary,
                t.accent,
                None,
                None,
            );
            metric_card(
                ui,
                IconName::Zap,
                tr(lang, "NAT / 延迟", "NAT / Latency"),
                &nat_summary,
                t.warning,
                None,
                None,
            );
        });

        // Peers & Routes card
        surface_card(ui, |ui| {
            ui.row()
                .w_fill()
                .justify_between()
                .items_center()
                .children(|ui| {
                    section_title(
                        ui,
                        "peers_hdr",
                        IconName::Server,
                        tr(lang, "对等节点与路由", "Peers & Routes"),
                        Some(tr(
                            lang,
                            "实时展示虚拟局域网内各节点的连接方式（P2P 直连或中继）、协议、延迟与吞吐流量",
                            "Live view of virtual mesh peers, P2P/Relay mode, tunnel protocol, latency, and traffic",
                        )),
                    );
                    ui.row().gap(6).items_center().children(|ui| {
                        if !snap.dev_name.is_empty() {
                            ui.badge(&snap.dev_name);
                        }
                        if !snap.hostname.is_empty() {
                            ui.badge(&snap.hostname).primary();
                        }
                    });
                });

            if snap.peers.is_empty() {
                ui.row().w_fill().py(16).justify_center().children(|ui| {
                    ui.text(tr(lang, "等待发现对等节点...", "Waiting for peers..."))
                        .text_sm()
                        .muted();
                });
            } else if narrow {
                // Mobile-friendly stacked peer cards
                ui.column().w_fill().gap(8).children(|ui| {
                    for (idx, peer) in snap.peers.iter().enumerate() {
                        ui.key(idx, |ui| {
                            let row_style = Style::column()
                                .w_fill()
                                .p(10)
                                .gap(6)
                                .bg(t.muted.alpha(0.55))
                                .rounded(t.radius);
                            ui.container(row_style).children(|ui| {
                                ui.row()
                                    .w_fill()
                                    .justify_between()
                                    .items_center()
                                    .children(|ui| {
                                        ui.text(&peer.hostname).text_sm().font_semibold().truncate();
                                        match peer.conn_kind {
                                            PeerConnKind::Local => {
                                                ui.badge(tr(lang, "本机", "Local")).primary();
                                            }
                                            PeerConnKind::P2p => {
                                                ui.badge("P2P").success();
                                            }
                                            PeerConnKind::Relay => {
                                                ui.badge(format!(
                                                    "{}({})",
                                                    tr(lang, "中继", "Relay"),
                                                    peer.cost
                                                ))
                                                .warning();
                                            }
                                        }
                                    });
                                ui.row()
                                    .w_fill()
                                    .justify_between()
                                    .items_center()
                                    .children(|ui| {
                                        let ip = if peer.virtual_ipv4.is_empty() {
                                            "-".to_string()
                                        } else {
                                            peer.virtual_ipv4.clone()
                                        };
                                        ui.text(ip).text_sm().mono().muted();
                                        let lat = peer
                                            .latency_ms
                                            .map(|ms| format!("{ms:.1} ms"))
                                            .unwrap_or_else(|| "-".to_string());
                                        ui.text(format!("{} · {lat}", peer.tunnel_proto))
                                            .text_sm()
                                            .mono()
                                            .muted();
                                    });
                            });
                        });
                    }
                });
            } else {
                // Desktop sortable table
                let mut indices: Vec<usize> = (0..snap.peers.len()).collect();
                if let Some(sort) = view.peer_sort {
                    indices.sort_by(|&a, &b| {
                        let pa = &snap.peers[a];
                        let pb = &snap.peers[b];
                        let ord = match sort.column {
                            0 => pa.hostname.cmp(&pb.hostname),
                            1 => pa.virtual_ipv4.cmp(&pb.virtual_ipv4),
                            2 => pa.cost.cmp(&pb.cost),
                            4 => pa
                                .latency_ms
                                .unwrap_or(f64::MAX)
                                .total_cmp(&pb.latency_ms.unwrap_or(f64::MAX)),
                            5 => (pa.rx_bytes + pa.tx_bytes).cmp(&(pb.rx_bytes + pb.tx_bytes)),
                            _ => a.cmp(&b),
                        };
                        if sort.direction == SortDirection::Descending {
                            ord.reverse()
                        } else {
                            ord
                        }
                    });
                }

                let columns = [
                    TableColumn::new(tr(lang, "主机名", "Hostname")).w_fill().sortable(),
                    TableColumn::new(tr(lang, "虚拟 IP", "Virtual IP")).w(124).sortable(),
                    TableColumn::new(tr(lang, "模式", "Mode")).w(74).sortable(),
                    TableColumn::new(tr(lang, "协议", "Proto")).w(62),
                    TableColumn::new(tr(lang, "延迟", "Latency"))
                        .w(78)
                        .align(Align::End)
                        .sortable(),
                    TableColumn::new(tr(lang, "流量 (↓/↑)", "RX / TX"))
                        .w(146)
                        .align(Align::End)
                        .sortable(),
                    TableColumn::new(tr(lang, "NAT", "NAT")).w(104),
                ];

                let row_h = t.row_height + 4.0;
                let table_h = ((indices.len().min(7) as f32) * row_h + 34.0).max(110.0);
                let table = ui
                    .table(&columns, indices.len())
                    .h(table_h)
                    .selected(&mut view.selected_peer)
                    .sort(&mut view.peer_sort)
                    .show(|row, i| {
                        let p = &snap.peers[indices[i]];
                        row.text(&p.hostname);
                        row.text(if p.virtual_ipv4.is_empty() {
                            "-"
                        } else {
                            &p.virtual_ipv4
                        })
                        .mono();
                        let mode_str = match p.conn_kind {
                            PeerConnKind::Local => tr(lang, "本机", "Local").to_string(),
                            PeerConnKind::P2p => "P2P".to_string(),
                            PeerConnKind::Relay => {
                                format!("{}({})", tr(lang, "中继", "Relay"), p.cost)
                            }
                        };
                        row.text(mode_str);
                        row.text(&p.tunnel_proto).mono().muted();
                        let lat_str = p
                            .latency_ms
                            .map(|ms| format!("{ms:.1} ms"))
                            .unwrap_or_else(|| "-".to_string());
                        row.text(lat_str).mono();
                        let traffic_str = if p.conn_kind == PeerConnKind::Local {
                            "-".to_string()
                        } else {
                            format!(
                                "{} / {}",
                                format_bytes(p.rx_bytes),
                                format_bytes(p.tx_bytes)
                            )
                        };
                        row.text(traffic_str).mono().muted();
                        row.text(&p.nat_type).muted();
                    });
                if table.sort_changed() {
                    view.selected_peer = None;
                }
            }

            // Collapsible runtime details (listeners, proxy CIDRs, recent events)
            if !snap.listeners.is_empty() || !snap.proxy_cidrs.is_empty() || !snap.events.is_empty()
            {
                let lbl = format!(
                    "{} ({})",
                    tr(lang, "监听器与运行事件", "Listeners & Events"),
                    snap.events.len()
                );
                ui.collapsible(lbl).open(&mut view.show_events).children(|ui| {
                    ui.column().w_fill().gap(8).pt(4).children(|ui| {
                        if !snap.listeners.is_empty() {
                            ui.flow().gap(6).children(|ui| {
                                ui.text(tr(lang, "监听:", "Listeners:"))
                                    .text_sm()
                                    .muted();
                                for l in &snap.listeners {
                                    ui.badge(l);
                                }
                            });
                        }
                        if !snap.proxy_cidrs.is_empty() {
                            ui.flow().gap(6).children(|ui| {
                                ui.text(tr(lang, "子网代理:", "Subnets:"))
                                    .text_sm()
                                    .muted();
                                for c in &snap.proxy_cidrs {
                                    ui.badge(c).primary();
                                }
                            });
                        }
                        if !snap.events.is_empty() {
                            let box_style = Style::column()
                                .w_fill()
                                .max_h(140)
                                .p(10)
                                .gap(3)
                                .bg(t.muted)
                                .rounded(t.radius);
                            ui.scroll().style(box_style).children(|ui| {
                                for ev in snap.events.iter().rev().take(40) {
                                    ui.text(ev).text_sm().mono().muted();
                                }
                            });
                        }
                    });
                });
            }
        });
    });

    action
}
