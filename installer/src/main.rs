#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod windows_ops;

use eframe::egui::{self, Align, Color32, CornerRadius, Layout, RichText, Stroke, Style, Visuals};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;
use windows_ops::{
    APP_NAME, APP_VERSION, InstallOptions, InstallResult, detect_installed_dir,
    launch_installed_app, run_install, run_uninstall, schedule_self_cleanup,
};

include!(concat!(env!("OUT_DIR"), "/payload_meta.rs"));
const PULSO_PAYLOAD_GZ: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/pulso_payload.bin.gz"));

// Paleta coherente con Pulso
const BG_CANVAS: Color32 = Color32::from_rgb(13, 15, 20);
const BG_HEADER: Color32 = Color32::from_rgb(18, 21, 28);
const BG_SURFACE: Color32 = Color32::from_rgb(24, 28, 37);
const BG_SURFACE_HOVER: Color32 = Color32::from_rgb(33, 39, 51);
const BORDER_SUBTLE: Color32 = Color32::from_rgb(38, 44, 58);

const TEXT_PRIMARY: Color32 = Color32::from_rgb(241, 244, 249);
const TEXT_SECONDARY: Color32 = Color32::from_rgb(156, 166, 184);
const TEXT_MUTED: Color32 = Color32::from_rgb(104, 114, 134);

const ACCENT: Color32 = Color32::from_rgb(32, 212, 142);
const ACCENT_SOFT: Color32 = Color32::from_rgb(20, 52, 43);
const DANGER: Color32 = Color32::from_rgb(235, 87, 87);
const DANGER_SOFT: Color32 = Color32::from_rgb(58, 24, 29);

fn main() -> eframe::Result {
    let uninstall_mode = std::env::args().any(|a| a.eq_ignore_ascii_case("--uninstall"));
    let title = if uninstall_mode {
        "Desinstalar Pulso"
    } else {
        "Instalador de Pulso"
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size([660.0, 470.0])
            .with_min_inner_size([620.0, 440.0])
            .with_resizable(false)
            .with_icon(build_app_icon()),
        ..Default::default()
    };

    eframe::run_native(
        title,
        options,
        Box::new(move |cc| Ok(Box::new(SetupWizardApp::new(cc, uninstall_mode)))),
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WizardStep {
    Welcome,
    Options,
    Installing,
    Finished,
    UninstallConfirm,
    Uninstalling,
    UninstallDone,
}

enum WorkerMsg {
    Progress(f32, String),
    InstallOk(InstallResult),
    UninstallOk,
    Err(String),
}

struct SetupWizardApp {
    step: WizardStep,
    options: InstallOptions,
    install_dir_input: String,
    launch_after_install: bool,

    // Estado del desinstalador
    uninstall_dir: PathBuf,
    remove_user_data: bool,
    should_cleanup_self: bool,

    // Progreso de worker en segundo plano
    progress: f32,
    logs: Vec<String>,
    worker_rx: Option<Receiver<WorkerMsg>>,
    install_result: Option<InstallResult>,
    error_message: Option<String>,
}

impl SetupWizardApp {
    fn new(cc: &eframe::CreationContext<'_>, uninstall_mode: bool) -> Self {
        apply_theme(&cc.egui_ctx);

        let options = InstallOptions::default();
        let install_dir_input = options.install_dir.display().to_string();
        let uninstall_dir = detect_installed_dir();

        Self {
            step: if uninstall_mode {
                WizardStep::UninstallConfirm
            } else {
                WizardStep::Welcome
            },
            options,
            install_dir_input,
            launch_after_install: true,
            uninstall_dir,
            remove_user_data: false,
            should_cleanup_self: false,
            progress: 0.0,
            logs: Vec::new(),
            worker_rx: None,
            install_result: None,
            error_message: None,
        }
    }

    fn start_install(&mut self, ctx: egui::Context) {
        self.options.install_dir = PathBuf::from(self.install_dir_input.trim());
        self.error_message = None;
        self.progress = 0.02;
        self.logs.clear();
        self.step = WizardStep::Installing;

        let opts = self.options.clone();
        let (tx, rx) = mpsc::channel();
        self.worker_rx = Some(rx);

        std::thread::spawn(move || {
            let result = run_install(&opts, PULSO_PAYLOAD_GZ, PAYLOAD_RAW_BYTES, |p, msg| {
                let _ = tx.send(WorkerMsg::Progress(p, msg.to_string()));
                ctx.request_repaint();
            });
            match result {
                Ok(res) => {
                    let _ = tx.send(WorkerMsg::InstallOk(res));
                }
                Err(err) => {
                    let _ = tx.send(WorkerMsg::Err(err));
                }
            }
            ctx.request_repaint();
        });
    }

    fn start_uninstall(&mut self, ctx: egui::Context) {
        self.error_message = None;
        self.progress = 0.05;
        self.logs.clear();
        self.step = WizardStep::Uninstalling;

        let dir = self.uninstall_dir.clone();
        let remove_data = self.remove_user_data;
        let (tx, rx) = mpsc::channel();
        self.worker_rx = Some(rx);

        std::thread::spawn(move || {
            let result = run_uninstall(&dir, remove_data, |p, msg| {
                let _ = tx.send(WorkerMsg::Progress(p, msg.to_string()));
                ctx.request_repaint();
            });
            match result {
                Ok(()) => {
                    let _ = tx.send(WorkerMsg::UninstallOk);
                }
                Err(err) => {
                    let _ = tx.send(WorkerMsg::Err(err));
                }
            }
            ctx.request_repaint();
        });
    }

    fn poll_worker(&mut self) {
        let Some(rx) = &self.worker_rx else {
            return;
        };

        let mut finished = false;
        while let Ok(msg) = rx.try_recv() {
            match msg {
                WorkerMsg::Progress(p, text) => {
                    self.progress = p;
                    self.logs.push(text);
                }
                WorkerMsg::InstallOk(res) => {
                    self.progress = 1.0;
                    self.install_result = Some(res);
                    self.step = WizardStep::Finished;
                    finished = true;
                }
                WorkerMsg::UninstallOk => {
                    self.progress = 1.0;
                    self.should_cleanup_self = true;
                    self.step = WizardStep::UninstallDone;
                    finished = true;
                }
                WorkerMsg::Err(err) => {
                    self.error_message = Some(err);
                    finished = true;
                }
            }
        }

        if finished {
            self.worker_rx = None;
        }
    }
}

impl eframe::App for SetupWizardApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_worker();

        if self.worker_rx.is_some() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }

        // Cabecera superior con marca y pasos del asistente
        egui::Panel::top("wizard_header")
            .exact_size(78.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                egui::Frame::NONE
                    .fill(BG_HEADER)
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .inner_margin(egui::Margin::symmetric(24, 14)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    draw_vinyl_badge(ui, 42.0);
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(APP_NAME)
                                    .size(20.0)
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            );
                            ui.label(
                                RichText::new(format!("v{APP_VERSION}"))
                                    .size(12.0)
                                    .color(ACCENT),
                            );
                        });
                        let subtitle = match self.step {
                            WizardStep::UninstallConfirm
                            | WizardStep::Uninstalling
                            | WizardStep::UninstallDone => "Asistente de desinstalación",
                            _ => "Asistente de instalación · Reproductor de música local en Rust",
                        };
                        ui.label(RichText::new(subtitle).size(12.0).color(TEXT_MUTED));
                    });
                });
            });

        // Barra inferior de botones de navegación
        egui::Panel::bottom("wizard_footer")
            .exact_size(64.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                egui::Frame::NONE
                    .fill(BG_HEADER)
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .inner_margin(egui::Margin::symmetric(24, 14)),
            )
            .show(ui, |ui| {
                self.show_footer(ui, &ctx);
            });

        // Cuerpo principal del paso actual
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(BG_CANVAS)
                    .inner_margin(egui::Margin::symmetric(28, 20)),
            )
            .show(ui, |ui| {
                if matches!(
                    self.step,
                    WizardStep::Welcome
                        | WizardStep::Options
                        | WizardStep::Installing
                        | WizardStep::Finished
                ) {
                    draw_stepper(ui, self.step);
                    ui.add_space(16.0);
                }

                if let Some(err) = &self.error_message {
                    egui::Frame::NONE
                        .fill(DANGER_SOFT)
                        .stroke(Stroke::new(1.0, DANGER))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(egui::Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.label(RichText::new(err).size(12.5).color(TEXT_PRIMARY));
                        });
                    ui.add_space(10.0);
                }

                match self.step {
                    WizardStep::Welcome => self.show_welcome(ui),
                    WizardStep::Options => self.show_options(ui),
                    WizardStep::Installing => self.show_progress(ui, "Instalando Pulso..."),
                    WizardStep::Finished => self.show_finished(ui),
                    WizardStep::UninstallConfirm => self.show_uninstall_confirm(ui),
                    WizardStep::Uninstalling => self.show_progress(ui, "Desinstalando Pulso..."),
                    WizardStep::UninstallDone => self.show_uninstall_done(ui),
                }
            });
    }

    fn on_exit(&mut self) {
        if self.should_cleanup_self {
            schedule_self_cleanup(&self.uninstall_dir);
        }
    }
}

impl SetupWizardApp {
    fn show_welcome(&self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new("Bienvenido al instalador de Pulso")
                .size(19.0)
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.add_space(8.0);
        ui.label(
            RichText::new(
                "Este asistente instalará Pulso en tu equipo sin necesidad de permisos de administrador y dejará todo listo para reproducir tu biblioteca local.",
            )
            .size(13.0)
            .color(TEXT_SECONDARY),
        );

        ui.add_space(16.0);
        egui::Frame::NONE
            .fill(BG_SURFACE)
            .stroke(Stroke::new(1.0, BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(16))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Qué incluye esta versión")
                        .size(13.5)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.add_space(6.0);
                for item in [
                    "Motor de audio nativo 100% Rust (MP3, FLAC, WAV, OGG, M4A/AAC)",
                    "Biblioteca local con escaneo en segundo plano, carátulas y buscador",
                    "Playlists personalizadas, cola de reproducción, shuffle y repetición",
                    "Soporte para teclas multimedia del teclado y overlay nativo de Windows",
                ] {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("•").color(ACCENT).strong());
                        ui.label(RichText::new(item).size(12.5).color(TEXT_SECONDARY));
                    });
                }
            });

        ui.add_space(12.0);
        let mb_raw = PAYLOAD_RAW_BYTES as f64 / (1024.0 * 1024.0);
        let mb_comp = PAYLOAD_COMPRESSED_BYTES as f64 / (1024.0 * 1024.0);
        ui.label(
            RichText::new(format!(
                "Espacio requerido en disco: ~{mb_raw:.1} MB  (paquete comprimido: {mb_comp:.1} MB)"
            ))
            .size(11.5)
            .color(TEXT_MUTED),
        );
    }

    fn show_options(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new("Carpeta de destino y accesos directos")
                .size(18.0)
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.add_space(8.0);
        ui.label(
            RichText::new("Carpeta de instalación:")
                .size(12.5)
                .color(TEXT_SECONDARY),
        );
        ui.add_space(4.0);

        ui.horizontal(|ui| {
            let input_w = (ui.available_width() - 110.0).max(200.0);
            ui.add_sized(
                [input_w, 32.0],
                egui::TextEdit::singleline(&mut self.install_dir_input)
                    .margin(egui::Margin::symmetric(10, 6)),
            );
            if ui
                .add_sized([100.0, 32.0], egui::Button::new("Examinar..."))
                .clicked()
                && let Some(folder) = rfd::FileDialog::new()
                    .set_title("Elegí la carpeta de instalación de Pulso")
                    .pick_folder()
            {
                let target = if folder
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.eq_ignore_ascii_case(APP_NAME))
                {
                    folder
                } else {
                    folder.join(APP_NAME)
                };
                self.install_dir_input = target.display().to_string();
            }
        });

        ui.add_space(16.0);
        egui::Frame::NONE
            .fill(BG_SURFACE)
            .stroke(Stroke::new(1.0, BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(16))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Opciones adicionales")
                        .size(13.5)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.add_space(8.0);
                ui.checkbox(
                    &mut self.options.create_desktop_shortcut,
                    "Crear acceso directo en el Escritorio",
                );
                ui.add_space(4.0);
                ui.checkbox(
                    &mut self.options.create_start_menu_shortcut,
                    "Crear accesos directos en el Menú Inicio",
                );
                ui.add_space(4.0);
                ui.checkbox(
                    &mut self.options.register_in_windows,
                    "Registrar en \"Aplicaciones instaladas\" de Windows (con desinstalador)",
                );
            });
    }

    fn show_progress(&self, ui: &mut egui::Ui, heading: &str) {
        ui.label(RichText::new(heading).size(18.0).strong().color(TEXT_PRIMARY));
        ui.add_space(12.0);

        // Barra de progreso personalizada
        let bar_w = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(egui::vec2(bar_w, 12.0), egui::Sense::hover());
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), BORDER_SUBTLE);
        let fill_w = rect.width() * self.progress.clamp(0.0, 1.0);
        if fill_w > 1.0 {
            let fill_rect = egui::Rect::from_min_max(
                rect.min,
                egui::pos2(rect.left() + fill_w, rect.max.y),
            );
            ui.painter()
                .rect_filled(fill_rect, CornerRadius::same(6), ACCENT);
        }

        ui.add_space(6.0);
        ui.label(
            RichText::new(format!("{}%", (self.progress * 100.0).round() as u32))
                .size(12.0)
                .color(ACCENT),
        );

        ui.add_space(12.0);
        egui::Frame::NONE
            .fill(BG_SURFACE)
            .stroke(Stroke::new(1.0, BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::same(12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(130.0);
                egui::ScrollArea::vertical()
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        for line in &self.logs {
                            ui.label(RichText::new(line).size(12.0).color(TEXT_SECONDARY));
                        }
                    });
            });
    }

    fn show_finished(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new("¡Pulso se instaló correctamente!")
                .size(20.0)
                .strong()
                .color(ACCENT),
        );
        ui.add_space(10.0);

        if let Some(res) = &self.install_result {
            egui::Frame::NONE
                .fill(BG_SURFACE)
                .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::same(16))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new("Ubicación instalada:")
                            .size(12.0)
                            .color(TEXT_MUTED),
                    );
                    ui.label(
                        RichText::new(res.install_dir.display().to_string())
                            .size(13.0)
                            .color(TEXT_PRIMARY),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(
                            "Ya podés abrir Pulso desde el Escritorio, el Menú Inicio o haciendo clic en Finalizar.",
                        )
                        .size(12.5)
                        .color(TEXT_SECONDARY),
                    );
                });
        }

        ui.add_space(16.0);
        ui.checkbox(&mut self.launch_after_install, "Abrir Pulso al finalizar");
    }

    fn show_uninstall_confirm(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new("¿Querés desinstalar Pulso?")
                .size(19.0)
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.add_space(8.0);
        ui.label(
            RichText::new(format!(
                "Se eliminarán la aplicación, los accesos directos y el registro en Windows desde:\n{}",
                self.uninstall_dir.display()
            ))
            .size(13.0)
            .color(TEXT_SECONDARY),
        );

        ui.add_space(16.0);
        egui::Frame::NONE
            .fill(BG_SURFACE)
            .stroke(Stroke::new(1.0, BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::same(16))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.checkbox(
                    &mut self.remove_user_data,
                    "Eliminar también mis playlists y configuración guardada (tus archivos de música NO se borran)",
                );
            });
    }

    fn show_uninstall_done(&self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new("Pulso fue desinstalado")
                .size(20.0)
                .strong()
                .color(ACCENT),
        );
        ui.add_space(8.0);
        ui.label(
            RichText::new(
                "Se limpiaron los archivos de la aplicación y los accesos directos. Tus canciones locales permanecen intactas.",
            )
            .size(13.0)
            .color(TEXT_SECONDARY),
        );
    }

    fn show_footer(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            match self.step {
                WizardStep::Welcome => {
                    if primary_button(ui, "Siguiente  →").clicked() {
                        self.step = WizardStep::Options;
                    }
                    if ui.add_sized([96.0, 34.0], egui::Button::new("Cancelar")).clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
                WizardStep::Options => {
                    let can_install = !self.install_dir_input.trim().is_empty();
                    if ui
                        .add_enabled(can_install, accent_button("Instalar"))
                        .clicked()
                    {
                        self.start_install(ctx.clone());
                    }
                    if ui.add_sized([96.0, 34.0], egui::Button::new("←  Atrás")).clicked() {
                        self.step = WizardStep::Welcome;
                    }
                }
                WizardStep::Installing => {
                    if self.error_message.is_some() {
                        if ui.add_sized([110.0, 34.0], egui::Button::new("←  Volver")).clicked() {
                            self.error_message = None;
                            self.step = WizardStep::Options;
                        }
                    } else {
                        ui.add_enabled(false, accent_button("Instalando..."));
                    }
                }
                WizardStep::Finished => {
                    if primary_button(ui, "Finalizar").clicked() {
                        if self.launch_after_install
                            && let Some(res) = &self.install_result
                        {
                            let _ = launch_installed_app(&res.exe_path);
                        }
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
                WizardStep::UninstallConfirm => {
                    let btn = egui::Button::new(
                        RichText::new("Desinstalar")
                            .size(13.5)
                            .strong()
                            .color(TEXT_PRIMARY),
                    )
                    .fill(DANGER)
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::same(8));
                    if ui.add_sized([120.0, 34.0], btn).clicked() {
                        self.start_uninstall(ctx.clone());
                    }
                    if ui.add_sized([96.0, 34.0], egui::Button::new("Cancelar")).clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
                WizardStep::Uninstalling => {
                    if self.error_message.is_some()
                        && ui.add_sized([96.0, 34.0], egui::Button::new("Cerrar")).clicked()
                    {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
                WizardStep::UninstallDone => {
                    if primary_button(ui, "Cerrar").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            }
        });
    }
}

fn accent_button(text: &str) -> egui::Button<'_> {
    egui::Button::new(
        RichText::new(text)
            .size(13.5)
            .strong()
            .color(BG_CANVAS),
    )
    .fill(ACCENT)
    .stroke(Stroke::NONE)
    .corner_radius(CornerRadius::same(8))
    .min_size(egui::vec2(120.0, 34.0))
}

fn primary_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let resp = ui.add(accent_button(text));
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn draw_stepper(ui: &mut egui::Ui, current: WizardStep) {
    let active_idx = match current {
        WizardStep::Welcome => 0,
        WizardStep::Options => 1,
        WizardStep::Installing => 2,
        WizardStep::Finished => 3,
        _ => 0,
    };

    let labels = ["1. Bienvenida", "2. Opciones", "3. Instalación", "4. Listo"];
    ui.horizontal(|ui| {
        for (i, label) in labels.iter().enumerate() {
            let is_active = i == active_idx;
            let is_done = i < active_idx;

            let (bg, border, text_col) = if is_active {
                (ACCENT_SOFT, Stroke::new(1.0, ACCENT), TEXT_PRIMARY)
            } else if is_done {
                (BG_SURFACE, Stroke::new(1.0, ACCENT), ACCENT)
            } else {
                (BG_SURFACE, Stroke::new(1.0, BORDER_SUBTLE), TEXT_MUTED)
            };

            egui::Frame::NONE
                .fill(bg)
                .stroke(border)
                .corner_radius(CornerRadius::same(14))
                .inner_margin(egui::Margin::symmetric(10, 4))
                .show(ui, |ui| {
                    ui.label(RichText::new(*label).size(11.5).color(text_col));
                });

            if i + 1 < labels.len() {
                ui.label(RichText::new("›").size(13.0).color(TEXT_MUTED));
            }
        }
    });
}

fn draw_vinyl_badge(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let p = ui.painter();
    p.rect(
        rect,
        CornerRadius::same(10),
        BG_SURFACE,
        Stroke::new(1.0, BORDER_SUBTLE),
        egui::StrokeKind::Inside,
    );
    p.circle_stroke(rect.center(), size * 0.30, Stroke::new(2.0, TEXT_SECONDARY));
    p.circle_filled(rect.center(), size * 0.11, ACCENT);
}

fn build_app_icon() -> egui::IconData {
    let size = 32_u32;
    let center = size as f32 * 0.5;
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let dist = (dx * dx + dy * dy).sqrt();
            let px: [u8; 4] = if dist < 4.0 {
                [32, 212, 142, 255]
            } else if (9.0..=11.5).contains(&dist) {
                [156, 166, 184, 255]
            } else if dist <= 15.0 {
                [20, 24, 32, 255]
            } else {
                [0, 0, 0, 0]
            };
            rgba.extend_from_slice(&px);
        }
    }
    egui::IconData {
        rgba,
        width: size,
        height: size,
    }
}

fn apply_theme(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.panel_fill = BG_CANVAS;
    visuals.window_fill = BG_SURFACE;
    visuals.extreme_bg_color = BG_HEADER;
    visuals.faint_bg_color = BG_SURFACE;

    visuals.widgets.inactive.bg_fill = BG_SURFACE;
    visuals.widgets.inactive.weak_bg_fill = BG_SURFACE;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = BG_SURFACE_HOVER;
    visuals.widgets.hovered.weak_bg_fill = BG_SURFACE_HOVER;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    visuals.widgets.active.bg_fill = ACCENT_SOFT;
    visuals.widgets.active.weak_bg_fill = ACCENT_SOFT;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);

    visuals.selection.bg_fill = ACCENT_SOFT;
    visuals.selection.stroke = Stroke::new(1.0, ACCENT);

    let mut style = Style {
        visuals,
        ..Default::default()
    };
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);

    ctx.set_theme(egui::Theme::Dark);
    ctx.set_style_of(egui::Theme::Dark, style);
}
