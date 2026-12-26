use rune::{col, el, row, text, Cx, El};
use rune_kit::Button;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use wattcheck_core::log::{CableLog, CableLogEntry};
use wattcheck_core::model::{PortSnapshot, SystemReading};
use wattcheck_core::provider::CombinedProvider;
use wattcheck_core::verdict::{ClaimedWattage, Verdict};
use wattcheck_core::vendors;

pub const WINDOW_SIZE: (f32, f32) = (920.0, 720.0);

pub struct AppState {
    pub demo_fixture: bool,
    pub provider: Arc<Mutex<CombinedProvider>>,
    pub log: Arc<Mutex<CableLog>>,
    pub reading: SystemReading,
    pub selected_port: usize,
    pub claimed: ClaimedWattage,
    pub show_raw: bool,
    pub save_label: String,
    pub save_notes: String,
    pub log_entries: Vec<CableLogEntry>,
    pub poll_elapsed: Duration,
}

impl AppState {
    pub fn new(demo: bool) -> Self {
        Self {
            demo_fixture: demo,
            provider: Arc::new(Mutex::new(CombinedProvider::new(demo, ClaimedWattage::Auto))),
            log: Arc::new(Mutex::new(CableLog::load().unwrap_or_default())),
            reading: SystemReading {
                ports: Vec::new(),
                captured_unix_ms: 0,
                demo,
            },
            selected_port: 0,
            claimed: ClaimedWattage::Auto,
            show_raw: false,
            save_label: String::new(),
            save_notes: String::new(),
            log_entries: Vec::new(),
            poll_elapsed: Duration::ZERO,
        }
    }

    pub fn apply_reading(&mut self, reading: SystemReading) {
        if self.selected_port >= reading.ports.len() {
            self.selected_port = 0;
        }
        self.reading = reading;
    }

    pub fn selected_port(&self) -> Option<&PortSnapshot> {
        self.reading.ports.get(self.selected_port)
    }

    pub fn set_claimed(&mut self, claimed: ClaimedWattage) {
        self.claimed = claimed;
        self.refresh_now();
    }

    pub fn toggle_demo(&mut self) {
        self.demo_fixture = !self.demo_fixture;
        *self.provider.lock().unwrap() =
            CombinedProvider::new(self.demo_fixture, self.claimed);
        self.refresh_now();
    }

    pub fn reload_log(&mut self) {
        if let Ok(log) = self.log.lock() {
            self.log_entries = log.entries.clone();
        }
    }

    pub fn refresh_now(&mut self) {
        if let Ok(mut p) = self.provider.lock() {
            p.set_claimed(self.claimed);
            if let Ok(reading) = p.refresh() {
                self.apply_reading(reading);
            }
        }
        self.reload_log();
    }
}

pub fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let dark = cx.system_dark();
    let k = rune_theme_opencode::kit(dark);
    let t = rune_theme_opencode::theme(dark);
    let bg = t.color("background").unwrap_or_else(|| rune::Color::from_rgb8(12, 12, 14));
    let panel = t.color("panel").unwrap_or_else(|| rune::Color::from_rgb8(22, 22, 26));
    let muted = t.color("text-weak").unwrap_or_else(|| rune::Color::from_rgb8(140, 140, 150));
    let accent = rune_theme_opencode::accent(dark);

    let mut header = row()
        .w_full()
        .px(16.0)
        .py(10.0)
        .gap(8.0)
        .center_y()
        .fill(panel);
    header = header.child(
        text("wattcheck")
            .font(rune::TextStyle::new(18.0, 700.0))
            .color(accent),
    );
    header = header.child(
        Button::new(if s.demo_fixture { "Demo on" } else { "Live" })
            .build(k)
            .on_press(|st: &mut AppState| st.toggle_demo()),
    );
    header = header.child(
        Button::new("Refresh")
            .build(k)
            .on_press(|st: &mut AppState| st.refresh_now()),
    );

    let mut tabs = row().px(16.0).gap(6.0).py(8.0);
    for (idx, port) in s.reading.ports.iter().enumerate() {
        let label = port.label.as_str();
        let active = idx == s.selected_port;
        let mut tab = Button::new(label).build(k);
        if active {
            tab = tab.fill(accent.with_alpha(0.2));
        }
        let port_idx = idx;
        tab = tab.on_press(move |st: &mut AppState| {
            st.selected_port = port_idx;
        });
        tabs = tabs.child(tab);
    }

    let mut body = col().grow(1.0).px(16.0).py(12.0).gap(12.0).fill(bg);
    body = body.child(verdict_section(s, k, accent, muted));
    body = body.child(claimed_row(s, k));
    if let Some(port) = s.selected_port() {
        body = body.child(spec_grid(port, muted));
        body = body.child(raw_drawer(s, port));
        body = body.child(save_strip(s, k));
    } else {
        body = body.child(text("No port selected").color(muted));
    }
    body = body.child(history_panel(s, muted));

    col()
        .w_full()
        .h_full()
        .fill(bg)
        .child(header)
        .child(tabs)
        .child(body)
}

fn verdict_section(s: &AppState, k: &rune_kit::Kit, accent: rune::Color, muted: rune::Color) -> El {
    let port = match s.selected_port() {
        Some(p) => p,
        None => return text("Connect a cable or enable Demo").color(muted),
    };
    let verdict = port
        .verdict
        .as_ref()
        .map(|v| v.verdict)
        .unwrap_or(Verdict::NeedsLoad);
    let (pill_label, pill_color) = match verdict {
        Verdict::Pass => ("PASS", rune::Color::from_rgb8(34, 160, 90)),
        Verdict::Overclaimed => ("OVERCLAIMED", rune::Color::from_rgb8(220, 70, 70)),
        Verdict::NoEMarker => ("NO E-MARKER", rune::Color::from_rgb8(220, 160, 40)),
        Verdict::NeedsLoad => ("NEEDS LOAD", rune::Color::from_rgb8(110, 110, 120)),
        Verdict::InspectOnly => ("INSPECT", accent),
    };
    let explanation = port
        .verdict
        .as_ref()
        .map(|v| v.explanation.as_str())
        .unwrap_or("Waiting for port data…");

    col()
        .gap(8.0)
        .child(
            el()
                .px(14.0)
                .py(6.0)
                .radius(999.0)
                .fill(pill_color.with_alpha(0.25))
                .child(
                    text(pill_label)
                        .font(rune::TextStyle::new(15.0, 800.0))
                        .color(pill_color),
                ),
        )
        .child(text(explanation).color(muted))
        .child(
            Button::new(if s.show_raw {
                "Hide raw VDO / PDO"
            } else {
                "Show raw VDO / PDO"
            })
            .build(k)
            .on_press(|st: &mut AppState| st.show_raw = !st.show_raw),
        )
}

fn claimed_row(s: &AppState, k: &rune_kit::Kit) -> El {
    let mut r = row().gap(6.0).center_y();
    r = r.child(text("Claimed jacket").font(rune::TextStyle::new(13.0, 600.0)));
    for (label, claim) in [
        ("Auto", ClaimedWattage::Auto),
        ("60W", ClaimedWattage::W60),
        ("100W", ClaimedWattage::W100),
        ("140W", ClaimedWattage::W140),
        ("240W", ClaimedWattage::W240),
    ] {
        let mut btn = Button::new(label).build(k);
        if s.claimed == claim {
            btn = btn.fill(rune::Color::from_rgb8(60, 60, 72));
        }
        btn = btn.on_press(move |st: &mut AppState| st.set_claimed(claim));
        r = r.child(btn);
    }
    r
}

fn spec_grid(port: &PortSnapshot, muted: rune::Color) -> El {
    let c = &port.cable;
    let negotiated = c
        .negotiated
        .as_ref()
        .map(|n| {
            format!(
                "{:.1}W · {:.2}V · {:.2}A",
                n.watts,
                n.voltage_mv as f64 / 1000.0,
                n.current_ma as f64 / 1000.0
            )
        })
        .unwrap_or_else(|| "—".into());

    let rows = [
        ("Max power (e-marker)", format!("{}W", c.max_watts)),
        ("Voltage / current cap", format!("{}V / {:.0}A", c.max_volts, c.max_amps)),
        ("Live negotiated", negotiated),
        ("PD revision", c.pd_revision.label().to_string()),
        ("Data speed", c.speed_label.clone()),
        (
            "Cable type & length",
            format!(
                "{} · {}",
                c.cable_type_label,
                c.length_label.clone().unwrap_or_else(|| "—".into())
            ),
        ),
        (
            "VID / PID",
            format!(
                "{} · PID 0x{:04X}",
                vendors::vendor_label(c.vendor_id),
                c.product_id
            ),
        ),
    ];

    let mut grid = col()
        .gap(6.0)
        .p(12.0)
        .radius(8.0)
        .fill(rune::Color::from_rgb8(28, 28, 34));
    for (k, v) in rows {
        grid = grid.child(
            row()
                .gap(12.0)
                .child(text(k).color(muted))
                .child(text(v)),
        );
    }
    grid
}

fn raw_drawer(s: &AppState, port: &PortSnapshot) -> El {
    if !s.show_raw {
        return el();
    }
    let raw = &port.cable.raw;
    let body = format!(
        "ID Header: {}\nCert: {}\nProduct: {}\nCable VDO1: {}\nCable VDO2: {}\nPDOs: {}\nRDOs: {}",
        raw.id_header.as_deref().unwrap_or("—"),
        raw.cert_stat.as_deref().unwrap_or("—"),
        raw.product.as_deref().unwrap_or("—"),
        raw.cable_vdo1.as_deref().unwrap_or("—"),
        raw.cable_vdo2.as_deref().unwrap_or("—"),
        if raw.pdos.is_empty() {
            "—".into()
        } else {
            raw.pdos.join(", ")
        },
        if raw.rdos.is_empty() {
            "—".into()
        } else {
            raw.rdos.join(", ")
        },
    );
    col()
        .gap(6.0)
        .p(10.0)
        .radius(8.0)
        .fill(rune::Color::from_rgb8(18, 18, 22))
        .child(text("Raw PD objects").font(rune::TextStyle::new(12.0, 700.0)))
        .child(text(body).font(rune::TextStyle::mono(11.0)))
}

fn save_strip(s: &AppState, k: &rune_kit::Kit) -> El {
    row()
        .gap(8.0)
        .center_y()
        .child(text(format!(
            "Save label: {}",
            if s.save_label.is_empty() {
                "(tap Add to use port name)"
            } else {
                s.save_label.as_str()
            }
        )))
        .child(
            Button::new("Add to log")
                .build(k)
                .on_press(|st: &mut AppState| {
                    if let Some(port) = st.selected_port().cloned() {
                        let label = if st.save_label.is_empty() {
                            port.label.clone()
                        } else {
                            st.save_label.clone()
                        };
                        if let Ok(mut log) = st.log.lock() {
                            let entry = wattcheck_core::log::entry_from_port(
                                &port,
                                &label,
                                &st.save_notes,
                                st.claimed,
                            );
                            log.upsert(entry);
                            let _ = log.save();
                            st.log_entries = log.entries.clone();
                        }
                    }
                }),
        )
}

fn history_panel(s: &AppState, muted: rune::Color) -> El {
    let mut panel = col()
        .gap(6.0)
        .p(10.0)
        .radius(8.0)
        .fill(rune::Color::from_rgb8(24, 24, 30))
        .child(text("Saved cables").font(rune::TextStyle::new(13.0, 700.0)));
    if s.log_entries.is_empty() {
        panel = panel.child(text("No saved cables yet").color(muted));
    } else {
        for entry in s.log_entries.iter().take(8) {
            panel = panel.child(
                text(format!(
                    "{} — {} · {}W",
                    entry.label, entry.port_label, entry.summary.max_watts
                ))
                .color(muted),
            );
        }
    }
    panel
}