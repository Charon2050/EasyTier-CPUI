use cpui::{
    Align, Color, ColorStop, FillRule, Font, GradientShape, IconName, LineCap, Path, Rect, Sizing,
    Sort, SortDirection, StrokeStyle, Style, TableColumn, Ui,
};

use crate::i18n::{Language, tr};
use crate::model::{
    InstanceRunState, PeerConnKind, RuntimeNetworkSnapshot, TRAFFIC_HISTORY_LEN, TrafficHistory,
    TrafficSample,
};
use crate::ui::widgets::{bare_ip, format_bytes, format_rate, metric_card, surface_card};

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
    traffic: Option<&TrafficHistory>,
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
                    ui.text(tr(
                        lang,
                        "正在初始化虚拟网卡并连接节点...",
                        "Initializing interface and connecting to peers...",
                    ))
                    .font_medium();
                });
            });
            return;
        }

        // Running: live KPI metric strip
        let card_min = if narrow { 150 } else { 180 };
        let vip_bare = bare_ip(&snap.virtual_ipv4);
        let vip_display = if snap.virtual_ipv4.is_empty() {
            tr(lang, "分配中...", "Assigning...").to_string()
        } else {
            snap.virtual_ipv4.clone()
        };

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

        // Live Traffic Curve card
        render_traffic_chart(ui, lang, traffic, narrow);

        // Peers & Routes content card (no redundant section title row)
        surface_card(ui, |ui| {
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
                                        ui.text(&peer.hostname)
                                            .text_sm()
                                            .font_semibold()
                                            .truncate();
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
                                        let ip = bare_ip(&peer.virtual_ipv4);
                                        ui.row().gap(4).items_center().children(|ui| {
                                            ui.text(if ip.is_empty() { "-" } else { ip })
                                                .text_sm()
                                                .mono()
                                                .muted();
                                            if !ip.is_empty() {
                                                let tip = tr(lang, "复制 IP", "Copy IP");
                                                if ui
                                                    .button(tip)
                                                    .icon(IconName::Copy)
                                                    .icon_only()
                                                    .ghost()
                                                    .small()
                                                    .tooltip(tip)
                                                    .clicked()
                                                {
                                                    ui.copy_text(ip);
                                                    ui.toast(ip.to_string()).success();
                                                }
                                            }
                                        });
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
                            1 => bare_ip(&pa.virtual_ipv4).cmp(bare_ip(&pb.virtual_ipv4)),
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
                    TableColumn::new(tr(lang, "主机名", "Hostname"))
                        .w_fill()
                        .sortable(),
                    TableColumn::new(tr(lang, "虚拟 IP", "Virtual IP"))
                        .w(150)
                        .sortable(),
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
                let copy_tip = tr(lang, "复制 IP", "Copy IP");
                let table = ui
                    .table(&columns, indices.len())
                    .h(table_h)
                    .selected(&mut view.selected_peer)
                    .sort(&mut view.peer_sort)
                    .show(|row, i| {
                        let p = &snap.peers[indices[i]];
                        row.text(&p.hostname);

                        let ip = bare_ip(&p.virtual_ipv4);
                        row.cell(|ui| {
                            ui.row().gap(4).items_center().children(|ui| {
                                ui.text(if ip.is_empty() { "-" } else { ip }).mono();
                                if !ip.is_empty()
                                    && ui
                                        .button(copy_tip)
                                        .icon(IconName::Copy)
                                        .icon_only()
                                        .ghost()
                                        .small()
                                        .tooltip(copy_tip)
                                        .clicked()
                                {
                                    ui.copy_text(ip);
                                    ui.toast(ip.to_string()).success();
                                }
                            });
                        });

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

            // Collapsible runtime details (interface, listeners, proxy CIDRs, copyable event logs)
            if !snap.dev_name.is_empty()
                || !snap.listeners.is_empty()
                || !snap.proxy_cidrs.is_empty()
                || !snap.events.is_empty()
            {
                let lbl = format!(
                    "{} ({})",
                    tr(lang, "监听器与运行事件", "Listeners & Events"),
                    snap.events.len()
                );
                ui.collapsible(lbl)
                    .open(&mut view.show_events)
                    .children(|ui| {
                        ui.column().w_fill().gap(8).pt(4).children(|ui| {
                            if !snap.dev_name.is_empty() || !snap.listeners.is_empty() {
                                ui.flow().gap(6).children(|ui| {
                                    if !snap.dev_name.is_empty() {
                                        ui.badge(&snap.dev_name).primary();
                                    }
                                    if !snap.listeners.is_empty() {
                                        ui.text(tr(lang, "监听:", "Listeners:")).text_sm().muted();
                                        for l in &snap.listeners {
                                            ui.badge(l);
                                        }
                                    }
                                });
                            }
                            if !snap.proxy_cidrs.is_empty() {
                                ui.flow().gap(6).children(|ui| {
                                    ui.text(tr(lang, "子网代理:", "Subnets:")).text_sm().muted();
                                    for c in &snap.proxy_cidrs {
                                        ui.badge(c).primary();
                                    }
                                });
                            }
                            if !snap.events.is_empty() {
                                let all_events_text = snap
                                    .events
                                    .iter()
                                    .rev()
                                    .take(80)
                                    .cloned()
                                    .collect::<Vec<_>>()
                                    .join("\n");

                                ui.row()
                                    .w_fill()
                                    .justify_between()
                                    .items_center()
                                    .children(|ui| {
                                        ui.text(tr(lang, "事件日志", "Event Log"))
                                            .text_sm()
                                            .muted();
                                        if ui
                                            .button(tr(lang, "复制日志", "Copy Logs"))
                                            .icon(IconName::Copy)
                                            .ghost()
                                            .small()
                                            .clicked()
                                        {
                                            ui.copy_text(&all_events_text);
                                            ui.toast(tr(
                                                lang,
                                                "已复制事件日志",
                                                "Event logs copied",
                                            ))
                                            .success();
                                        }
                                    });

                                let box_style = Style::column()
                                    .w_fill()
                                    .max_h(160)
                                    .p(10)
                                    .bg(t.muted)
                                    .rounded(t.radius);
                                ui.scroll().style(box_style).children(|ui| {
                                    ui.text(&all_events_text)
                                        .text_sm()
                                        .mono()
                                        .muted()
                                        .selectable()
                                        .w_fill();
                                });
                            }
                        });
                    });
            }
        });
    });

    action
}

fn render_traffic_chart(
    ui: &mut Ui<'_>,
    lang: Language,
    traffic: Option<&TrafficHistory>,
    narrow: bool,
) {
    let t = ui.theme();
    let latest = traffic.map(TrafficHistory::latest).unwrap_or_default();
    let samples: Vec<TrafficSample> = traffic
        .map(|h| h.samples().iter().copied().collect())
        .unwrap_or_default();
    let peak = traffic.map(TrafficHistory::peak_bps).unwrap_or(0.0);
    let y_max = nice_rate_ceiling(peak);

    let rx_color = t.accent;
    let tx_color = t.success;

    surface_card(ui, |ui| {
        ui.row()
            .w_fill()
            .justify_between()
            .items_center()
            .gap(8)
            .children(|ui| {
                ui.row()
                    .gap(if narrow { 10 } else { 14 })
                    .items_center()
                    .children(|ui| {
                        let rx_txt = if narrow {
                            format!("↓{}", format_rate(latest.rx_bps))
                        } else {
                            format!("{} {}", tr(lang, "下行", "RX"), format_rate(latest.rx_bps))
                        };
                        let tx_txt = if narrow {
                            format!("↑{}", format_rate(latest.tx_bps))
                        } else {
                            format!("{} {}", tr(lang, "上行", "TX"), format_rate(latest.tx_bps))
                        };
                        legend_rate(ui, rx_color, &rx_txt);
                        legend_rate(ui, tx_color, &tx_txt);
                    });
                let right_lbl = if narrow {
                    "60s".to_string()
                } else {
                    format!(
                        "{} · {}",
                        tr(lang, "60秒实时流量", "60s Live"),
                        format_rate(y_max)
                    )
                };
                ui.text(right_lbl).text_sm().mono().muted().truncate();
            });

        let chart_h = if narrow { 98.0 } else { 114.0 };
        let grid_color = t.border;
        let label_color = t.muted_foreground;

        ui.canvas(Sizing::FILL, chart_h).paint(move |p| {
            let (w, h) = p.size();
            if w <= 16.0 || h <= 16.0 {
                return;
            }

            let top_pad = 10.0;
            let bot_pad = 8.0;
            let left_pad = 4.0;
            let right_pad = 6.0;
            let plot_w = (w - left_pad - right_pad).max(1.0);
            let plot_h = (h - top_pad - bot_pad).max(1.0);
            let bottom_y = top_pad + plot_h;

            // Subtle horizontal gridlines + Y-axis labels
            let label_font = Font::mono(10.0);
            let levels = [
                (0.0_f32, format_rate(y_max)),
                (0.5_f32, format_rate(y_max * 0.5)),
                (1.0_f32, "0".to_string()),
            ];
            for (frac, lbl) in levels {
                let y = top_pad + plot_h * frac;
                p.line(
                    (left_pad, y),
                    (w - right_pad, y),
                    1.0,
                    grid_color.alpha(0.55),
                );
                let text_y = (y - 12.0).max(0.0);
                p.text(
                    label_font,
                    (left_pad + 2.0, text_y),
                    &lbl,
                    label_color.alpha(0.75),
                );
            }

            if samples.is_empty() {
                return;
            }

            let count = samples.len();
            let slots = TRAFFIC_HISTORY_LEN.max(count).max(2);
            let step_x = plot_w / (slots - 1) as f32;
            let start_slot = slots.saturating_sub(count);

            let map_points = |extract: fn(&TrafficSample) -> f64| -> Vec<(f32, f32)> {
                let mut pts = Vec::with_capacity(count.max(2));
                if count == 1 {
                    let y =
                        bottom_y - ((extract(&samples[0]) / y_max).clamp(0.0, 1.0) as f32) * plot_h;
                    pts.push((left_pad + (start_slot as f32 - 1.0).max(0.0) * step_x, y));
                    pts.push((left_pad + (slots - 1) as f32 * step_x, y));
                } else {
                    for (i, s) in samples.iter().enumerate() {
                        let x = left_pad + (start_slot + i) as f32 * step_x;
                        let ratio = (extract(s) / y_max).clamp(0.0, 1.0) as f32;
                        let y = bottom_y - ratio * plot_h;
                        pts.push((x, y));
                    }
                }
                pts
            };

            let rx_pts = map_points(|s| s.rx_bps);
            let tx_pts = map_points(|s| s.tx_bps);

            let plot_bounds = Rect::new(left_pad, top_pad, plot_w, plot_h);
            draw_smooth_series(p, &rx_pts, bottom_y, plot_bounds, rx_color, 0.24);
            draw_smooth_series(p, &tx_pts, bottom_y, plot_bounds, tx_color, 0.18);
        });
    });
}

fn legend_rate(ui: &mut Ui<'_>, color: Color, text: &str) {
    ui.row().gap(6).items_center().children(|ui| {
        ui.canvas(8, 8).paint(move |p| {
            p.rounded(Rect::new(0.0, 0.0, 8.0, 8.0), 4.0, color);
        });
        ui.text(text).text_sm().mono().font_medium().truncate();
    });
}

fn draw_smooth_series(
    p: &mut cpui::Painter<'_>,
    pts: &[(f32, f32)],
    bottom_y: f32,
    bounds: Rect,
    color: Color,
    fill_alpha: f32,
) {
    if pts.len() < 2 {
        return;
    }

    let mut line = Path::new();
    let mut area = Path::new();
    line.move_to(pts[0].0, pts[0].1);
    area.move_to(pts[0].0, bottom_y);
    area.line_to(pts[0].0, pts[0].1);

    for i in 0..pts.len() - 1 {
        let p0 = pts[i];
        let p1 = pts[i + 1];
        let mid_x = (p0.0 + p1.0) * 0.5;
        line.cubic_to(mid_x, p0.1, mid_x, p1.1, p1.0, p1.1);
        area.cubic_to(mid_x, p0.1, mid_x, p1.1, p1.0, p1.1);
    }

    let last = pts[pts.len() - 1];
    area.line_to(last.0, bottom_y);
    area.close();

    let stops = [
        ColorStop::new(color.alpha(fill_alpha), 0.0),
        ColorStop::new(color.alpha(0.0), 1.0),
    ];
    p.fill_path_gradient(
        &area,
        FillRule::NonZero,
        GradientShape::Linear(180.0),
        &stops,
        bounds,
    );
    p.stroke_path(&line, StrokeStyle::new(2.0).cap(LineCap::Round), color);

    // Subtle glowing live endpoint dot
    p.rounded(
        Rect::new(last.0 - 4.0, last.1 - 4.0, 8.0, 8.0),
        4.0,
        color.alpha(0.28),
    );
    p.rounded(Rect::new(last.0 - 2.2, last.1 - 2.2, 4.4, 4.4), 2.2, color);
}

fn nice_rate_ceiling(peak: f64) -> f64 {
    const MIN_CEIL: f64 = 64.0 * 1024.0; // 64 KB/s floor so idle graphs look calm
    let target = (peak * 1.18).max(MIN_CEIL);
    let exp = target.log2().floor();
    let base = 2.0_f64.powf(exp);
    let norm = target / base;
    let step = if norm <= 1.25 {
        1.25
    } else if norm <= 1.5 {
        1.5
    } else {
        2.0
    };
    base * step
}
