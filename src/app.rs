use crate::i18n::{self as tr, Lang, Text};
use crate::net::{self, Kind, Link};
use crate::server::{self, Server};
use crate::settings::Settings;
use crate::{audio, firewall, update, widgets::*, window};
use eframe::egui::*;
use std::net::Ipv4Addr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tray_icon::{MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

pub const SIZE: Vec2 = vec2(400.0, 648.0);
const TICK: Duration = Duration::from_millis(50);
const KINDS: [(Kind, Text); 3] = [(Kind::Wifi, tr::WIFI), (Kind::Usb, tr::USB), (Kind::Bluetooth, tr::BLUETOOTH)];

pub struct App {
    lang: Lang,
    settings: Settings,
    key: String,
    server: Result<Server, String>,
    local: bool,
    links: Vec<Link>,
    tab: usize,
    levels: [f32; COLUMNS],
    muted: bool,
    /// We muted the PC, so we unmute it on exit.
    muted_by_us: bool,
    copied: Option<Instant>,
    next_tick: Instant,
    next_scan: Instant,
    tray: Option<TrayIcon>,
    update: Option<Arc<Mutex<Option<String>>>>,
    /// The window is taller to show the update row.
    grown: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext, local: bool) -> Self {
        install_fonts(&cc.egui_ctx);
        cc.egui_ctx.set_theme(Theme::Light);
        window::round_corners();
        let mut settings = Settings::load();
        let lang = settings.get("lang").and_then(Lang::from_code).unwrap_or_else(Lang::system);
        // The key stays the same, so a page saved on the phone keeps working.
        let key = settings.get("key").filter(|k| k.len() >= 10).map(str::to_owned).unwrap_or_else(|| {
            let key = server::new_key();
            settings.set("key", &key);
            key
        });
        // "updates=off" in settings.txt turns them off
        let updates = settings.get("updates") != Some("off");
        let mut app = Self {
            lang,
            settings,
            server: server::start(key.clone(), local).map_err(|e| e.to_string()),
            key,
            local,
            links: Vec::new(),
            tab: 0,
            levels: [0.0; COLUMNS],
            muted: false,
            muted_by_us: false,
            copied: None,
            next_tick: Instant::now(),
            next_scan: Instant::now(),
            tray: tray(&cc.egui_ctx),
            update: updates.then(|| {
                let ctx = cc.egui_ctx.clone();
                update::start("Sound-To-Phone.exe", move || ctx.request_repaint())
            }),
            grown: false,
        };
        app.scan();
        if let Some(first) = app.links.first() {
            app.tab = KINDS.iter().position(|(k, _)| *k == first.kind).unwrap_or(0);
        }
        app
    }

    fn t(&self, text: Text) -> &'static str {
        text[self.lang as usize]
    }

    /// The version that starts after a restart.
    fn new_version(&self) -> Option<String> {
        self.update.as_ref()?.lock().unwrap().clone()
    }

    fn scan(&mut self) {
        self.next_scan = Instant::now() + Duration::from_secs(2);
        self.links =
            if self.local { vec![Link { kind: Kind::Wifi, ip: Ipv4Addr::LOCALHOST }] } else { net::links() };
        self.muted = audio::is_muted();
    }

    fn tick(&mut self, ctx: &Context) {
        let now = Instant::now();
        if now >= self.next_scan {
            self.scan();
        }
        if now >= self.next_tick {
            self.next_tick = now + TICK;
            self.levels.rotate_right(1);
            self.levels[0] = self.server.as_ref().map_or(0.0, |s| s.hub.take_peak());
        }
        let hidden = window::is_hidden();
        let moving = !hidden && self.levels.iter().any(|&l| l > 0.0);
        ctx.request_repaint_after(if moving { TICK } else { Duration::from_millis(250) });
        if let Some(tray) = &self.tray {
            let _ = tray.set_visible(hidden);
        }
    }

    fn title_bar(&mut self, ui: &mut Ui, bar: Rect) {
        let drag = ui.interact(bar, ui.id().with("title"), Sense::click_and_drag());
        if drag.drag_started_by(PointerButton::Primary) {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        let mid = bar.top() + 22.0;
        ui.painter().text(pos2(bar.left() + 24.0, mid), Align2::LEFT_CENTER, self.t(tr::TITLE), font(17.0), INK);
        let place = |i: f32| Rect::from_min_size(pos2(bar.right() - 44.0 * i, bar.top()), vec2(44.0, 44.0));
        let cross = [[vec2(-5.0, -5.0), vec2(5.0, 5.0)], [vec2(5.0, -5.0), vec2(-5.0, 5.0)]];
        for (i, (lang, code)) in Lang::ALL.into_iter().enumerate() {
            let rect = Rect::from_center_size(pos2(bar.right() - 164.0 + 28.0 * i as f32, mid), vec2(28.0, 28.0));
            let r = ui.interact(rect, ui.id().with(code), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            r.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, self.lang == lang, code));
            let on = self.lang == lang;
            let color = if on || r.hovered() || r.has_focus() { INK } else { MUTED };
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, code, font(12.0), color);
            if on {
                let y = rect.center().y + 9.0;
                ui.painter().hline(rect.center().x - 8.0..=rect.center().x + 8.0, y, Stroke::new(1.5_f32, INK));
            }
            if r.clicked() {
                self.lang = lang;
                self.settings.set("lang", lang.code());
            }
        }
        if chrome_button(ui, place(2.0), self.t(tr::TO_TRAY), &[[vec2(-5.0, 0.0), vec2(5.0, 0.0)]]).clicked() {
            window::minimize(self.tray.is_some());
        }
        if chrome_button(ui, place(1.0), self.t(tr::CLOSE), &cross).clicked() {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
    }

    /// The code to scan, or how to get a connection of this kind.
    fn connection(&mut self, ui: &mut Ui, panel: Rect) {
        ui.painter().rect_filled(panel, 12.0, RAISED);
        let (kind, _) = KINDS[self.tab];
        let port = self.server.as_ref().map_or(0, |s| s.port);
        let link = self.links.iter().find(|l| l.kind == kind).filter(|_| port != 0);
        let mut ui = ui.new_child(UiBuilder::new().max_rect(panel.shrink(20.0)));
        if let Some(link) = link {
            let address = format!("http://{}:{port}/#{}", link.ip, self.key);
            qr(&ui, pos2(panel.center().x, panel.top() + 128.0), 216.0, &address);
            ui.add_space(224.0);
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.label(RichText::new(self.t(tr::SCAN)).font(font(15.0)).color(INK));
                let recent = self.copied.is_some_and(|c| c.elapsed() < Duration::from_secs(2));
                if button(ui, self.t(if recent { tr::COPIED } else { tr::COPY })).clicked() {
                    ui.ctx().copy_text(address);
                    self.copied = Some(Instant::now());
                }
            });
            return;
        }
        let steps: &[Text] = match kind {
            Kind::Wifi => &tr::WIFI_STEPS,
            Kind::Usb => &tr::USB_STEPS,
            Kind::Bluetooth => &tr::BLUETOOTH_STEPS,
        };
        ui.spacing_mut().item_spacing = vec2(0.0, 16.0);
        for (i, step) in steps.iter().enumerate() {
            ui.horizontal_top(|ui| {
                let (number, _) = ui.allocate_exact_size(vec2(28.0, 20.0), Sense::hover());
                let text = (i + 1).to_string();
                ui.painter().text(number.left_top(), Align2::LEFT_TOP, text, font(16.0), MUTED);
                ui.add(Label::new(RichText::new(self.t(*step)).font(font(16.0)).color(INK)).wrap());
            });
        }
        if kind == Kind::Bluetooth && button(&mut ui, self.t(tr::OPEN_BLUETOOTH)).clicked() {
            firewall::open("ms-settings:connecteddevices");
        }
        if kind != Kind::Wifi {
            let note = pos2(panel.left() + 20.0, panel.bottom() - 20.0);
            ui.painter().text(note, Align2::LEFT_BOTTOM, self.t(tr::MOBILE_DATA), font(13.0), MUTED);
        }
    }

    fn status(&self) -> (String, bool) {
        let server = match &self.server {
            Ok(s) => s,
            Err(e) => return (format!("{}: {e}", self.t(tr::NO_SERVER)), false),
        };
        if let Some(e) = server.hub.error() {
            return (format!("{}: {e}", self.t(tr::NO_SOUND)), false);
        }
        let phones = server.hub.phones();
        if phones.is_empty() {
            return (self.t(tr::WAITING).into(), false);
        }
        let name = |p: &server::Phone| {
            let (_, kind) = KINDS.iter().find(|(k, _)| *k == p.kind).expect("all kinds are listed");
            format!("{} ({})", p.name, self.t(*kind))
        };
        let names: Vec<_> = phones.iter().map(name).collect();
        (format!("{} {}", self.t(tr::PLAYING_ON), names.join(", ")), true)
    }
}

impl eframe::App for App {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        BODY.to_normalized_gamma_f32()
    }

    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.tick(ctx);
        let new = self.new_version();
        if new.is_some() && !self.grown {
            self.grown = true;
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(SIZE + vec2(0.0, 40.0)));
        }
        CentralPanel::default().frame(Frame::new().fill(BODY)).show(ctx, |ui| {
            let full = ui.max_rect();
            let area = |top: f32, bottom: f32| {
                Rect::from_min_max(pos2(full.left() + 24.0, top), pos2(full.right() - 24.0, bottom))
            };
            self.title_bar(ui, Rect::from_min_size(full.min, vec2(full.width(), 44.0)));

            let labels = KINDS.map(|(_, name)| self.t(name));
            let mut row = ui.new_child(UiBuilder::new().max_rect(area(56.0, 96.0)));
            tabs(&mut row, labels, &mut self.tab);
            self.connection(ui, area(108.0, 452.0));

            let (status, listening) = self.status();
            grille(ui, area(472.0, 512.0), &self.levels, listening);
            let mut rest = ui.new_child(UiBuilder::new().max_rect(area(520.0, full.bottom() - 16.0)));
            rest.spacing_mut().item_spacing.y = 8.0;
            rest.add(Label::new(RichText::new(status).font(font(15.0)).color(INK)).truncate());
            let mut muted = self.muted;
            if switch(&mut rest, &mut muted, self.t(tr::MUTE)).changed() {
                audio::set_muted(muted);
                self.muted = muted;
                self.muted_by_us = muted;
            }
            rest.horizontal(|ui| {
                ui.set_height(32.0);
                ui.label(RichText::new(self.t(tr::BLOCKED)).font(font(14.0)).color(MUTED));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button(ui, self.t(tr::ALLOW)).clicked() {
                        firewall::ask();
                    }
                });
            });
            if let Some(version) = new {
                rest.horizontal(|ui| {
                    ui.set_height(32.0);
                    let text = format!("{} {version}", self.t(tr::UPDATED));
                    ui.label(RichText::new(text).font(font(15.0)).color(INK));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(ui, self.t(tr::RESTART)).clicked() && update::restart(&[]) {
                            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                        }
                    });
                });
            }
        });
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        if self.muted_by_us {
            audio::set_muted(false);
        }
    }
}

fn tray(ctx: &Context) -> Option<TrayIcon> {
    let icon = crate::icon();
    let icon = tray_icon::Icon::from_rgba(icon.rgba, icon.width, icon.height).ok()?;
    let ctx = ctx.clone();
    TrayIconEvent::set_event_handler(Some(move |event| {
        if let TrayIconEvent::Click { button_state: MouseButtonState::Up, .. } = event {
            window::show();
            ctx.request_repaint();
        }
    }));
    let tray = TrayIconBuilder::new().with_tooltip(window::TITLE).with_icon(icon).build().ok()?;
    let _ = tray.set_visible(false);
    Some(tray)
}
