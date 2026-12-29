use drawio_core::{
    codec::{decode_mxgraph_model, encode_mxgraph_model},
    templates::{build_template, template_catalog},
};
use egui::{Button, RichText, ScrollArea, TextEdit, Window};

use crate::{
    app::{DiagramsApp, PendingConfirm},
    theme::UiPalette,
};

pub fn show_dialogs(ctx: &egui::Context, app: &mut DiagramsApp, palette: &UiPalette) {
    // 1. New from Template dialog
    if app.show_templates_dialog {
        let mut open = true;
        let mut pick: Option<String> = None;
        let mut pick_file: Option<std::path::PathBuf> = None;
        Window::new("New from Template")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(480.0)
            .show(ctx, |ui| {
                ui.label(RichText::new("Built-in Starters").strong().color(palette.strong_text));
                ui.add_space(4.0);
                for tpl in template_catalog() {
                    ui.horizontal(|ui| {
                        if ui.add_sized([160.0, 26.0], Button::new(tpl.name)).clicked() {
                            pick = Some(tpl.name.to_string());
                        }
                        ui.label(RichText::new(tpl.description).size(11.5).color(palette.secondary_text));
                    });
                }

                // Offer real templates from the drawio repo if running inside the workspace
                let repo_tpl_candidates = [
                    std::path::PathBuf::from("src/main/webapp/templates/basic"),
                    std::path::PathBuf::from("../src/main/webapp/templates/basic"),
                    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                        .join("../../../src/main/webapp/templates/basic"),
                ];
                if let Some(repo_tpl_dir) = repo_tpl_candidates.into_iter().find(|p| p.is_dir()) {
                    ui.separator();
                    ui.label(
                        RichText::new("Repository .xml Templates (Compressed draw.io format)")
                            .strong()
                            .color(palette.strong_text),
                    );
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        for fname in ["flowchart.xml", "classes.xml", "erd.xml", "orgchart.xml", "kanban.xml", "mindmap.xml", "sequence.xml", "swimlanes.xml"] {
                            let p = repo_tpl_dir.join(fname);
                            if p.exists() && ui.button(fname).clicked() {
                                pick_file = Some(p);
                            }
                        }
                    });
                }
            });
        app.show_templates_dialog = open;
        if let Some(name) = pick {
            app.load_document(build_template(&name), None);
            app.show_templates_dialog = false;
            app.toast(&format!("Created '{name}'"));
        } else if let Some(path) = pick_file {
            app.open_path(&path);
            app.show_templates_dialog = false;
        }
    }

    // 2. XML Source viewer / editor
    if app.show_xml_dialog {
        let mut open = true;
        let mut apply = false;
        Window::new("Edit XML Source (<mxGraphModel>)")
            .open(&mut open)
            .default_size([720.0, 480.0])
            .show(ctx, |ui| {
                if let Some(err) = &app.xml_error {
                    ui.label(RichText::new(err).color(palette.error_text));
                }
                ScrollArea::both()
                    .max_height(380.0)
                    .show(ui, |ui| {
                        ui.add(
                            TextEdit::multiline(&mut app.xml_buffer)
                                .code_editor()
                                .desired_width(f32::INFINITY)
                                .desired_rows(22),
                        );
                    });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("Apply XML").clicked() {
                        apply = true;
                    }
                    if ui.button("Refresh from Canvas").clicked() {
                        app.xml_buffer = encode_mxgraph_model(app.active_model());
                        app.xml_error = None;
                    }
                });
            });
        app.show_xml_dialog = open;
        if apply {
            match decode_mxgraph_model(&app.xml_buffer) {
                Ok(model) => {
                    app.push_undo();
                    app.doc.pages[app.active_page].model = model;
                    app.selection.clear();
                    app.dirty = true;
                    app.show_xml_dialog = false;
                    app.xml_error = None;
                    app.request_fit = true;
                    app.toast("Applied XML changes");
                }
                Err(e) => {
                    app.xml_error = Some(e.to_string());
                }
            }
        }
    }

    // 3. Rename Page dialog
    if let Some(idx) = app.rename_page_idx {
        let mut close = false;
        let mut save = false;
        Window::new("Rename Page")
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                let r = ui.text_edit_singleline(&mut app.rename_page_buf);
                r.request_focus();
                ui.horizontal(|ui| {
                    if ui.button("OK").clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        save = true;
                    }
                    if ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        close = true;
                    }
                });
            });
        if save {
            let name = app.rename_page_buf.trim().to_string();
            if !name.is_empty() && idx < app.doc.pages.len() {
                app.push_undo();
                app.doc.pages[idx].name = name;
                app.dirty = true;
            }
            app.rename_page_idx = None;
        } else if close {
            app.rename_page_idx = None;
        }
    }

    // 4. Unsaved Changes confirmation
    if let Some(pending) = app.pending_confirm {
        let mut choice: Option<u8> = None; // 0=save, 1=discard, 2=cancel
        Window::new("Unsaved Changes")
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label("Save your changes before continuing?");
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() {
                        choice = Some(0);
                    }
                    if ui.button("Discard").clicked() {
                        choice = Some(1);
                    }
                    if ui.button("Cancel").clicked() {
                        choice = Some(2);
                    }
                });
            });
        if let Some(c) = choice {
            app.pending_confirm = None;
            if c == 0 {
                app.save_file(false);
                app.execute_pending(pending);
            } else if c == 1 {
                app.execute_pending(pending);
            }
        }
    }

    // 5. Keyboard Shortcuts dialog
    if app.show_shortcuts_dialog {
        let mut open = true;
        Window::new("Keyboard Shortcuts")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                let rows = [
                    ("Ctrl+N / Ctrl+O", "New / Open .drawio or .xml"),
                    ("Ctrl+S / Ctrl+Shift+S", "Save / Save As"),
                    ("Ctrl+Z / Ctrl+Y", "Undo / Redo"),
                    ("Ctrl+C / X / V / D", "Copy / Cut / Paste / Duplicate"),
                    ("Ctrl+A / Esc", "Select All / Deselect"),
                    ("Delete / Backspace", "Delete selected cells"),
                    ("F2 / Double-click", "Edit label inline"),
                    ("Arrow / Shift+Arrow", "Nudge 1px / 10px"),
                    ("V / H / G", "Select tool / Pan tool / Toggle Grid"),
                    ("Middle-drag / Space+drag", "Pan canvas"),
                    ("Ctrl+Wheel / +/- / 0", "Zoom / Reset 100%"),
                    ("/", "Focus shape search"),
                ];
                egui::Grid::new("shortcuts_grid").spacing([18.0, 4.0]).show(ui, |ui| {
                    for (k, d) in rows {
                        ui.label(RichText::new(k).monospace().strong().color(palette.strong_text));
                        ui.label(d);
                        ui.end_row();
                    }
                });
            });
        app.show_shortcuts_dialog = open;
    }

    // 6. About dialog
    if app.show_about_dialog {
        let mut open = true;
        Window::new("About Diagrams RS")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(RichText::new("Diagrams RS v0.1.0").strong().size(16.0));
                ui.add_space(4.0);
                ui.label("Native Rust diagram editor (Phase 1 MVP) built with egui/eframe (OpenGL glow).");
                ui.label("No webview / Electron required.");
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Supports plain & compressed .drawio / .xml files, SVG & PNG export (resvg).")
                        .color(palette.secondary_text),
                );
            });
        app.show_about_dialog = open;
    }

    // 7. Toast notification banner
    if let Some((msg, until)) = app.toast.clone() {
        let now = ctx.input(|i| i.time);
        if now < until {
            egui::Area::new(egui::Id::unique("toast_banner"))
                .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -40.0))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    egui::Frame::new()
                        .fill(palette.strong_text)
                        .corner_radius(egui::CornerRadius::same(6))
                        .inner_margin(egui::Margin::symmetric(14, 7))
                        .show(ui, |ui| {
                            ui.label(RichText::new(msg).color(palette.card_bg).size(12.5));
                        });
                });
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        } else {
            app.toast = None;
        }
    }

    let _ = PendingConfirm::NewBlank;
}
