#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod steam;

use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, RichText, Stroke, Vec2};
use std::{
    collections::HashSet,
    sync::mpsc::{channel, Receiver},
};

#[derive(Default)]
struct App {
    input: String,
    sep: String,
    b42: bool,
    rx: Option<Receiver<Result<steam::Output, String>>>,
    out: steam::Output,
    error: String,
    unticked: HashSet<String>,
}

const BG: Color32 = Color32::from_rgb(18, 21, 27);
const CARD: Color32 = Color32::from_rgb(28, 32, 41);
const FIELD: Color32 = Color32::from_rgb(12, 14, 19);
const LINE: Color32 = Color32::from_rgb(48, 55, 70);
const ACCENT: Color32 = Color32::from_rgb(92, 190, 120);
const WARN: Color32 = Color32::from_rgb(232, 176, 75);
const MUTED: Color32 = Color32::from_rgb(140, 150, 168);

fn theme(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut(|s| {
        use egui::{FontId, TextStyle::*};
        s.text_styles.insert(Heading, FontId::proportional(24.0));
        s.text_styles.insert(Body, FontId::proportional(15.0));
        s.text_styles.insert(Button, FontId::proportional(15.0));
        s.spacing.item_spacing = Vec2::new(10.0, 8.0);
        s.spacing.button_padding = Vec2::new(14.0, 6.0);
        let v = &mut s.visuals;
        v.panel_fill = BG;
        v.extreme_bg_color = FIELD;
        v.selection.bg_fill = ACCENT.gamma_multiply(0.4);
        v.selection.stroke = Stroke::new(1.0, ACCENT);
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
            w.corner_radius = CornerRadius::same(7);
        }
        v.widgets.inactive.weak_bg_fill = LINE;
        v.widgets.inactive.bg_fill = LINE;
    });
}

fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(CornerRadius::same(14))
        .shadow(egui::Shadow { offset: [0, 4], blur: 14, spread: 0, color: Color32::from_black_alpha(90) })
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

fn title(ui: &mut egui::Ui, name: &str, color: Color32, count: usize) {
    let (dot, _) = ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
    ui.painter().circle_filled(dot.center(), 5.0, color);
    ui.label(RichText::new(name).strong().size(16.0));
    Frame::new()
        .fill(color.gamma_multiply(0.18))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::symmetric(8, 1))
        .show(ui, |ui| ui.label(RichText::new(count.to_string()).strong().color(color)));
}

fn block(ui: &mut egui::Ui, name: &str, color: Color32, count: usize, text: String) {
    card(ui, |ui| {
        ui.horizontal(|ui| {
            title(ui, name, color, count);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add_enabled(!text.is_empty(), egui::Button::new("Copy")).clicked() {
                    ui.ctx().copy_text(text.clone());
                }
            });
        });
        egui::ScrollArea::vertical().id_salt(name).max_height(120.0).show(ui, |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut text.as_str())
                    .desired_width(f32::INFINITY)
                    .desired_rows(2)
                    .margin(Margin::same(8))
                    .hint_text("Nothing yet"),
            );
        });
    });
}

impl App {
    fn retrieve(&mut self, ctx: &egui::Context) {
        let (tx, rx) = channel();
        let (input, ctx) = (self.input.clone(), ctx.clone());
        self.rx = Some(rx);
        self.out = Default::default();
        self.error.clear();
        self.unticked.clear();
        std::thread::spawn(move || {
            let _ = tx.send(steam::scrape(&input));
            ctx.request_repaint();
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if let Some(result) = self.rx.as_ref().and_then(|r| r.try_recv().ok()) {
            self.rx = None;
            match result {
                Ok(o) => self.out = o,
                Err(e) => self.error = e,
            }
        }
        let footer = Frame::new().fill(CARD).inner_margin(Margin::symmetric(18, 10));
        egui::TopBottomPanel::bottom("info").frame(footer).show(ctx, |ui| {
            ui.label(RichText::new("What is \"Multiple Mod ID check\"?").strong().color(WARN));
            ui.label(RichText::new(
                "One Workshop item can hold several mods: variants, B41/B42 versions or add-ons. \
                 All start ticked. Untick any you don’t want in Mods=. Check the mod page if unsure. \
                 Workshop IDs stay the same.",
            ).size(13.0).color(MUTED));
        });
        let frame = Frame::new().fill(BG).inner_margin(Margin::same(18));
        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            ui.horizontal(|ui| {
                let (bar, _) = ui.allocate_exact_size(Vec2::new(6.0, 46.0), egui::Sense::hover());
                ui.painter().rect_filled(bar, CornerRadius::same(3), ACCENT);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.heading(RichText::new("Collection ID Grabber").strong().color(Color32::WHITE));
                    ui.label(RichText::new("Project Zomboid server mod lists").color(MUTED));
                });
            });
            ui.add_space(4.0);
            card(ui, |ui| {
                let idle = self.rx.is_none();
                let mut go = false;
                egui::ScrollArea::vertical().id_salt("input").max_height(120.0).show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut self.input)
                            .hint_text("Paste collection or mod URLs / IDs, one per line")
                            .margin(Margin::symmetric(10, 8))
                            .desired_rows(4)
                            .desired_width(f32::INFINITY),
                    );
                });
                ui.horizontal(|ui| {
                    let label = RichText::new("Retrieve").strong().color(FIELD);
                    let button = egui::Button::new(label).fill(ACCENT).min_size(Vec2::new(115.0, 34.0));
                    let shortcut = ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Enter));
                    go = (ui.add_enabled(idle, button).clicked() || shortcut) && idle;
                    ui.label(RichText::new("or Ctrl+Enter").color(MUTED));
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Separator").color(MUTED));
                    ui.add(egui::TextEdit::singleline(&mut self.sep).desired_width(30.0));
                    ui.checkbox(&mut self.b42, "Build 42 (\\ prefix)");
                    if !idle {
                        ui.spinner();
                        ui.label(RichText::new("Fetching…").color(MUTED));
                    }
                });
                if go {
                    self.retrieve(ui.ctx());
                }
                if !self.error.is_empty() {
                    ui.colored_label(Color32::from_rgb(240, 110, 110), &self.error);
                }
            });
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                let prefix = if self.b42 { "\\" } else { "" };
                let mods: Vec<String> = self
                    .out
                    .mods
                    .iter()
                    .filter(|m| !self.unticked.contains(*m))
                    .map(|m| format!("{prefix}{m}"))
                    .collect();
                let mut maps = self.out.maps.clone();
                if !maps.is_empty() {
                    maps.push("Muldraugh, KY".into());
                }
                block(ui, "WorkshopItems=", ACCENT, self.out.workshop.len(), self.out.workshop.join(&self.sep));
                block(ui, "Mods=", ACCENT, mods.len(), mods.join(&self.sep));
                block(ui, "Map=", ACCENT, self.out.maps.len(), maps.join(";"));
                // warnings only when present
                if !self.out.errors.is_empty() {
                    block(ui, "Failed inputs", WARN, self.out.errors.len(), self.out.errors.join("\n"));
                }
                if !self.out.multi.is_empty() {
                    card(ui, |ui| {
                        ui.horizontal(|ui| title(ui, "Multiple Mod ID check", WARN, self.out.multi.len()));
                        egui::ScrollArea::vertical().id_salt("multi").max_height(260.0).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            for (label, ids) in &self.out.multi {
                                ui.add_space(4.0);
                                ui.label(RichText::new(label).strong());
                                ui.horizontal_wrapped(|ui| {
                                    for id in ids {
                                        let mut on = !self.unticked.contains(id);
                                        if ui.checkbox(&mut on, id).changed() {
                                            if on {
                                                self.unticked.remove(id);
                                            } else {
                                                self.unticked.insert(id.clone());
                                            }
                                        }
                                    }
                                });
                            }
                        });
                    });
                }
                if !self.out.no_mod_id.is_empty() {
                    block(ui, "No Mod ID found", WARN, self.out.no_mod_id.len(), self.out.no_mod_id.join("\n"));
                }
            });
        });
    }
}

fn main() -> eframe::Result {
    let app = App { sep: ";".into(), b42: true, ..Default::default() };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([720.0, 820.0])
            .with_min_inner_size([480.0, 500.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Collection ID Grabber",
        options,
        Box::new(|cc| {
            theme(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
}
