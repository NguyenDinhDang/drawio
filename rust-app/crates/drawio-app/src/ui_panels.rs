use drawio_core::{
    color::{DRAWIO_SWATCH_PAIRS, QUICK_COLORS},
    shape_catalog, ArrowHead, CellKind, DashStyle, EdgeStyle, HAlign, Rgba, ShapeCategory,
    ShapeKind, VAlign,
};
use egui::{
    containers::menu::MenuButton, epaint::StrokeKind, Button, Color32, ComboBox, CornerRadius,
    FontId, Frame, Margin, RichText, ScrollArea, Sense, Stroke, TextEdit, Vec2,
};

use crate::{
    app::{DiagramsApp, FormatTab, PendingConfirm},
    canvas::ToolMode,
    icons::{draw_shape_preview, icon_button, ToolIcon},
    theme::{from_color32, to_color32, UiPalette},
};

pub fn show_menubar(ui: &mut egui::Ui, app: &mut DiagramsApp, palette: &UiPalette) {
    let file_label = app.window_file_label();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;

        // Compact brand mark (geometric diagram nodes icon, no draw.io trademark logo)
        let (logo_r, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(logo_r, CornerRadius::same(4), palette.accent_text);
        p.rect_filled(
            egui::Rect::from_min_size(logo_r.min + Vec2::new(4.0, 4.0), Vec2::splat(5.0)),
            CornerRadius::same(1),
            Color32::WHITE,
        );
        p.rect_filled(
            egui::Rect::from_min_size(logo_r.min + Vec2::new(11.0, 11.0), Vec2::splat(5.0)),
            CornerRadius::same(1),
            Color32::WHITE,
        );
        p.line_segment(
            [logo_r.min + Vec2::new(9.0, 6.5), logo_r.min + Vec2::new(13.5, 11.0)],
            Stroke::new(1.5, Color32::WHITE),
        );

        ui.label(
            RichText::new("Diagrams RS")
                .strong()
                .size(13.0)
                .color(palette.strong_text),
        );
        ui.label(RichText::new("·").color(palette.faint_text));
        ui.label(
            RichText::new(&file_label)
                .size(12.0)
                .color(palette.secondary_text),
        );
        if app.dirty {
            ui.label(RichText::new("●").size(9.0).color(palette.accent_text))
                .on_hover_text("Unsaved changes");
        }

        ui.add_space(10.0);

        egui::MenuBar::new().ui(ui, |ui| {
            MenuButton::new("File").ui(ui, |ui| {
                if ui.button("New  (Ctrl+N)").clicked() {
                    app.request_guarded(PendingConfirm::NewBlank);
                    ui.close();
                }
                if ui.button("New from Template…").clicked() {
                    app.show_templates_dialog = true;
                    ui.close();
                }
                if ui.button("Open…  (Ctrl+O)").clicked() {
                    app.request_guarded(PendingConfirm::OpenFile);
                    ui.close();
                }
                ui.separator();
                if ui.button("Save  (Ctrl+S)").clicked() {
                    app.save_file(false);
                    ui.close();
                }
                if ui.button("Save As…  (Ctrl+Shift+S)").clicked() {
                    app.save_file(true);
                    ui.close();
                }
                ui.checkbox(&mut app.doc.compressed, "Compressed .drawio format");
                ui.separator();
                if ui.button("Export SVG…").clicked() {
                    app.export_svg_dialog();
                    ui.close();
                }
                if ui.button("Export PNG…").clicked() {
                    app.export_png_dialog(2.0);
                    ui.close();
                }
                ui.separator();
                if ui.button("Quit").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    ui.close();
                }
            });

            MenuButton::new("Edit").ui(ui, |ui| {
                if ui
                    .add_enabled(app.history.can_undo(), Button::new("Undo  (Ctrl+Z)"))
                    .clicked()
                {
                    app.undo();
                    ui.close();
                }
                if ui
                    .add_enabled(app.history.can_redo(), Button::new("Redo  (Ctrl+Y)"))
                    .clicked()
                {
                    app.redo();
                    ui.close();
                }
                ui.separator();
                let has_sel = !app.selection.is_empty();
                if ui.add_enabled(has_sel, Button::new("Cut  (Ctrl+X)")).clicked() {
                    app.cut_selection();
                    ui.close();
                }
                if ui.add_enabled(has_sel, Button::new("Copy  (Ctrl+C)")).clicked() {
                    app.copy_selection();
                    ui.close();
                }
                if ui
                    .add_enabled(!app.clipboard.is_empty(), Button::new("Paste  (Ctrl+V)"))
                    .clicked()
                {
                    app.paste_clipboard();
                    ui.close();
                }
                if ui
                    .add_enabled(has_sel, Button::new("Duplicate  (Ctrl+D)"))
                    .clicked()
                {
                    app.duplicate_selection();
                    ui.close();
                }
                if ui
                    .add_enabled(has_sel, Button::new("Delete  (Del)"))
                    .clicked()
                {
                    app.delete_selection();
                    ui.close();
                }
                ui.separator();
                if ui.button("Select All  (Ctrl+A)").clicked() {
                    app.select_all();
                    ui.close();
                }
                if ui.button("Select Vertices").clicked() {
                    app.select_by_kind(CellKind::Vertex);
                    ui.close();
                }
                if ui.button("Select Edges").clicked() {
                    app.select_by_kind(CellKind::Edge);
                    ui.close();
                }
                if ui.add_enabled(has_sel, Button::new("Edit Text  (F2)")).clicked() {
                    if let Some(id) = app.selection.first().cloned() {
                        let idx = app.active_page.min(app.doc.pages.len().saturating_sub(1));
                        app.canvas.start_editing(&app.doc.pages[idx].model, &id);
                    }
                    ui.close();
                }
            });

            MenuButton::new("View").ui(ui, |ui| {
                let idx = app.active_page.min(app.doc.pages.len().saturating_sub(1));
                let m = &mut app.doc.pages[idx].model;
                if ui.checkbox(&mut m.grid, "Grid  (G)").changed() {
                    app.dirty = true;
                }
                ui.checkbox(&mut m.page_view, "Page View");
                ui.checkbox(&mut m.guides, "Guides");
                ui.checkbox(&mut m.shadow, "Global Shadows");
                ui.checkbox(&mut app.canvas.show_connection_points, "Connection Points");
                ui.separator();
                ui.checkbox(&mut app.show_sidebar, "Shapes Sidebar");
                ui.checkbox(&mut app.show_format_panel, "Format Panel");
                ui.separator();
                if ui.button("Zoom In  (Ctrl++)").clicked() {
                    app.canvas.zoom = (app.canvas.zoom * 1.2).clamp(0.15, 5.0);
                    ui.close();
                }
                if ui.button("Zoom Out  (Ctrl+-)").clicked() {
                    app.canvas.zoom = (app.canvas.zoom / 1.2).clamp(0.15, 5.0);
                    ui.close();
                }
                if ui.button("Reset Zoom 100%  (Ctrl+0)").clicked() {
                    app.canvas.zoom = 1.0;
                    ui.close();
                }
                if ui.button("Fit Window").clicked() {
                    app.request_fit = true;
                    ui.close();
                }
                ui.separator();
                let dark = app.scheme.is_dark();
                if ui.button(if dark { "Switch to Light Theme" } else { "Switch to Dark Theme" }).clicked() {
                    app.toggle_theme(ui.ctx());
                    ui.close();
                }
            });

            MenuButton::new("Arrange").ui(ui, |ui| {
                let has_sel = !app.selection.is_empty();
                let multi = app.selection.len() >= 2;
                if ui.add_enabled(has_sel, Button::new("Bring to Front")).clicked() {
                    app.push_undo();
                    let sel = app.selection.clone();
                    app.active_model_mut().bring_to_front(&sel);
                    ui.close();
                }
                if ui.add_enabled(has_sel, Button::new("Send to Back")).clicked() {
                    app.push_undo();
                    let sel = app.selection.clone();
                    app.active_model_mut().send_to_back(&sel);
                    ui.close();
                }
                if ui.add_enabled(has_sel, Button::new("Bring Forward")).clicked() {
                    app.push_undo();
                    let sel = app.selection.clone();
                    app.active_model_mut().bring_forward(&sel);
                    ui.close();
                }
                if ui.add_enabled(has_sel, Button::new("Send Backward")).clicked() {
                    app.push_undo();
                    let sel = app.selection.clone();
                    app.active_model_mut().send_backward(&sel);
                    ui.close();
                }
                ui.separator();
                if ui.add_enabled(multi, Button::new("Align Left")).clicked() {
                    app.align_selection("left");
                    ui.close();
                }
                if ui.add_enabled(multi, Button::new("Align Center")).clicked() {
                    app.align_selection("center");
                    ui.close();
                }
                if ui.add_enabled(multi, Button::new("Align Right")).clicked() {
                    app.align_selection("right");
                    ui.close();
                }
                if ui.add_enabled(multi, Button::new("Align Top")).clicked() {
                    app.align_selection("top");
                    ui.close();
                }
                if ui.add_enabled(multi, Button::new("Align Middle")).clicked() {
                    app.align_selection("middle");
                    ui.close();
                }
                if ui.add_enabled(multi, Button::new("Align Bottom")).clicked() {
                    app.align_selection("bottom");
                    ui.close();
                }
                if ui.add_enabled(app.selection.len() >= 3, Button::new("Distribute Horizontally")).clicked() {
                    app.distribute_selection(true);
                    ui.close();
                }
                if ui.add_enabled(app.selection.len() >= 3, Button::new("Distribute Vertically")).clicked() {
                    app.distribute_selection(false);
                    ui.close();
                }
                ui.separator();
                if ui.add_enabled(has_sel, Button::new("Rotate +90°")).clicked() {
                    app.rotate_selection(90.0);
                    ui.close();
                }
                if ui.add_enabled(has_sel, Button::new("Rotate -90°")).clicked() {
                    app.rotate_selection(-90.0);
                    ui.close();
                }
            });

            MenuButton::new("Extras").ui(ui, |ui| {
                if ui.button("Auto-Layout (Top → Bottom)").clicked() {
                    app.push_undo();
                    app.active_model_mut().auto_layout_hierarchical();
                    app.request_fit = true;
                    app.dirty = true;
                    ui.close();
                }
                if ui.button("Edit XML Source…").clicked() {
                    app.open_xml_dialog();
                    ui.close();
                }
            });

            MenuButton::new("Help").ui(ui, |ui| {
                if ui.button("Keyboard Shortcuts").clicked() {
                    app.show_shortcuts_dialog = true;
                    ui.close();
                }
                if ui.button("About Diagrams RS").clicked() {
                    app.show_about_dialog = true;
                    ui.close();
                }
            });
        });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let theme_icon = if app.scheme.is_dark() {
                ToolIcon::Sun
            } else {
                ToolIcon::Moon
            };
            if icon_button(
                ui,
                theme_icon,
                "Toggle Light / Dark theme",
                false,
                true,
                palette.accent_text,
                palette.accent_bg,
                palette.text,
            )
            .clicked()
            {
                app.toggle_theme(ui.ctx());
            }
            if icon_button(
                ui,
                ToolIcon::FormatPanel,
                "Toggle Format Panel",
                app.show_format_panel,
                true,
                palette.accent_text,
                palette.accent_bg,
                palette.text,
            )
            .clicked()
            {
                app.show_format_panel = !app.show_format_panel;
            }
            if icon_button(
                ui,
                ToolIcon::Sidebar,
                "Toggle Shapes Sidebar",
                app.show_sidebar,
                true,
                palette.accent_text,
                palette.accent_bg,
                palette.text,
            )
            .clicked()
            {
                app.show_sidebar = !app.show_sidebar;
            }
        });
    });
}

pub fn show_toolbar(ui: &mut egui::Ui, app: &mut DiagramsApp, palette: &UiPalette) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;

        // File quick actions
        if icon_button(
            ui, ToolIcon::Open, "Open (Ctrl+O)", false, true,
            palette.accent_text, palette.accent_bg, palette.text,
        ).clicked() {
            app.request_guarded(PendingConfirm::OpenFile);
        }
        if icon_button(
            ui, ToolIcon::Save, "Save (Ctrl+S)", false, true,
            palette.accent_text, palette.accent_bg, palette.text,
        ).clicked() {
            app.save_file(false);
        }

        ui.separator();

        // Tool mode
        if icon_button(
            ui, ToolIcon::Select, "Select Tool (V)", app.canvas.tool == ToolMode::Select, true,
            palette.accent_text, palette.accent_bg, palette.text,
        ).clicked() {
            app.canvas.tool = ToolMode::Select;
        }
        if icon_button(
            ui, ToolIcon::Pan, "Pan Tool (H / Space)", app.canvas.tool == ToolMode::Pan, true,
            palette.accent_text, palette.accent_bg, palette.text,
        ).clicked() {
            app.canvas.tool = ToolMode::Pan;
        }
        if icon_button(
            ui, ToolIcon::Connect, "Connect Tool (drag between shapes)", app.canvas.tool == ToolMode::Connect, true,
            palette.accent_text, palette.accent_bg, palette.text,
        ).clicked() {
            app.canvas.tool = ToolMode::Connect;
        }

        ui.separator();

        // Undo / Redo
        if icon_button(
            ui, ToolIcon::Undo, "Undo (Ctrl+Z)", false, app.history.can_undo(),
            palette.accent_text, palette.accent_bg, palette.text,
        ).clicked() {
            app.undo();
        }
        if icon_button(
            ui, ToolIcon::Redo, "Redo (Ctrl+Y)", false, app.history.can_redo(),
            palette.accent_text, palette.accent_bg, palette.text,
        ).clicked() {
            app.redo();
        }

        ui.separator();

        // Zoom controls
        if icon_button(
            ui, ToolIcon::ZoomOut, "Zoom Out (Ctrl+-)", false, true,
            palette.accent_text, palette.accent_bg, palette.text,
        ).clicked() {
            app.canvas.zoom = (app.canvas.zoom / 1.2).clamp(0.15, 5.0);
        }
        let zoom_pct = format!("{:.0}%", app.canvas.zoom * 100.0);
        ComboBox::from_id_salt("toolbar_zoom")
            .selected_text(zoom_pct)
            .width(64.0)
            .show_ui(ui, |ui| {
                for pct in [25, 50, 75, 100, 125, 150, 200, 300] {
                    if ui.button(format!("{pct}%")).clicked() {
                        app.canvas.zoom = pct as f32 / 100.0;
                    }
                }
                ui.separator();
                if ui.button("Fit Window").clicked() {
                    app.request_fit = true;
                }
            });
        if icon_button(
            ui, ToolIcon::ZoomIn, "Zoom In (Ctrl++)", false, true,
            palette.accent_text, palette.accent_bg, palette.text,
        ).clicked() {
            app.canvas.zoom = (app.canvas.zoom * 1.2).clamp(0.15, 5.0);
        }
        if icon_button(
            ui, ToolIcon::FitPage, "Fit Window", false, true,
            palette.accent_text, palette.accent_bg, palette.text,
        ).clicked() {
            app.request_fit = true;
        }

        ui.separator();

        // Edit & Z-order
        let has_sel = !app.selection.is_empty();
        if icon_button(
            ui, ToolIcon::Delete, "Delete (Del)", false, has_sel,
            palette.accent_text, palette.accent_bg, palette.text,
        ).clicked() {
            app.delete_selection();
        }
        if icon_button(
            ui, ToolIcon::ToFront, "Bring to Front", false, has_sel,
            palette.accent_text, palette.accent_bg, palette.text,
        ).clicked() {
            app.push_undo();
            let sel = app.selection.clone();
            app.active_model_mut().bring_to_front(&sel);
        }
        if icon_button(
            ui, ToolIcon::ToBack, "Send to Back", false, has_sel,
            palette.accent_text, palette.accent_bg, palette.text,
        ).clicked() {
            app.push_undo();
            let sel = app.selection.clone();
            app.active_model_mut().send_to_back(&sel);
        }

        ui.separator();

        // Quick Shadow & Grid toggles
        let shadow_on = app.selection.first().and_then(|id| app.active_model().cell(id)).is_some_and(|c| c.style.shadow());
        if icon_button(
            ui, ToolIcon::Shadow, "Toggle Shadow on selection", shadow_on, has_sel,
            palette.accent_text, palette.accent_bg, palette.text,
        ).clicked() {
            app.toggle_style_bool("shadow");
        }
        let grid_on = app.active_model().grid;
        if icon_button(
            ui, ToolIcon::Grid, "Toggle Grid (G)", grid_on, true,
            palette.accent_text, palette.accent_bg, palette.text,
        ).clicked() {
            app.active_model_mut().grid = !grid_on;
            app.dirty = true;
        }

        ui.separator();

        // Default connector routing & arrowhead
        ui.label(RichText::new("Line:").size(11.5).color(palette.secondary_text));
        ComboBox::from_id_salt("toolbar_edge_style")
            .selected_text(app.canvas.default_edge_style.display_name())
            .width(92.0)
            .show_ui(ui, |ui| {
                for es in [EdgeStyle::Orthogonal, EdgeStyle::Straight, EdgeStyle::Curved] {
                    if ui.selectable_label(app.canvas.default_edge_style == es, es.display_name()).clicked() {
                        app.canvas.default_edge_style = es;
                        app.apply_edge_style_to_selection(es);
                    }
                }
            });
        ComboBox::from_id_salt("toolbar_arrow")
            .selected_text(app.canvas.default_end_arrow.display_name())
            .width(86.0)
            .show_ui(ui, |ui| {
                for ah in ArrowHead::ALL {
                    if ui.selectable_label(app.canvas.default_end_arrow == *ah, ah.display_name()).clicked() {
                        app.canvas.default_end_arrow = *ah;
                        app.apply_end_arrow_to_selection(*ah);
                    }
                }
            });
    });
}

pub fn show_sidebar(ui: &mut egui::Ui, app: &mut DiagramsApp, palette: &UiPalette) {
    ui.add_space(4.0);
    // Search input matching draw.io's sidebar search
    let resp = ui.add(
        TextEdit::singleline(&mut app.sidebar_search)
            .hint_text("Type / to search shapes…")
            .desired_width(f32::INFINITY),
    );
    if ui.input(|i| i.key_pressed(egui::Key::Slash) && app.canvas.editing_id.is_none() && !ui.ctx().egui_wants_keyboard_input()) {
        resp.request_focus();
    }

    ui.add_space(4.0);
    let query = app.sidebar_search.trim().to_ascii_lowercase();
    let catalog = shape_catalog();

    ScrollArea::vertical()
        .id_salt("sidebar_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for cat in ShapeCategory::ALL {
                let items: Vec<(usize, &drawio_core::ShapeTemplate)> = catalog
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| t.category == *cat)
                    .filter(|(_, t)| {
                        query.is_empty()
                            || t.title.to_ascii_lowercase().contains(&query)
                            || t.keywords.to_ascii_lowercase().contains(&query)
                    })
                    .collect();
                if items.is_empty() {
                    continue;
                }

                let default_open = matches!(cat, ShapeCategory::General | ShapeCategory::Flowchart | ShapeCategory::Arrows)
                    || !query.is_empty();
                egui::CollapsingHeader::new(
                    RichText::new(cat.label()).strong().size(12.0).color(palette.strong_text),
                )
                .id_salt(format!("cat_{}", cat.label()))
                .default_open(default_open)
                .show(ui, |ui| {
                    let cols = ((ui.available_width() / 48.0).floor() as usize).clamp(3, 5);
                    let cell_size = (ui.available_width() - (cols as f32 - 1.0) * 4.0) / cols as f32;
                    let tile_h = 38.0;

                    for chunk in items.chunks(cols) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            for &(idx, tpl) in chunk {
                                let (rect, r) = ui.allocate_exact_size(
                                    Vec2::new(cell_size, tile_h),
                                    Sense::click_and_drag(),
                                );
                                if ui.is_rect_visible(rect) {
                                    let bg = if r.hovered() {
                                        palette.hover_bg
                                    } else {
                                        Color32::TRANSPARENT
                                    };
                                    let border = if r.hovered() {
                                        Stroke::new(1.0, palette.strong_border)
                                    } else {
                                        Stroke::NONE
                                    };
                                    ui.painter().rect(
                                        rect,
                                        CornerRadius::same(4),
                                        bg,
                                        border,
                                        StrokeKind::Inside,
                                    );
                                    draw_shape_preview(ui.painter(), rect, tpl, palette.scheme);
                                }
                                if r.drag_started() {
                                    app.canvas.pending_drop_template = Some(idx);
                                }
                                if r.clicked() {
                                    app.insert_shape_at_center(tpl);
                                }
                                r.on_hover_text(format!("{} — Click to insert or drag onto canvas", tpl.title));
                            }
                        });
                    }
                    ui.add_space(4.0);
                });
            }

            ui.separator();
            ui.add_space(2.0);
            if ui
                .add_sized([ui.available_width(), 26.0], Button::new("+ Templates…"))
                .clicked()
            {
                app.show_templates_dialog = true;
            }
            ui.add_space(8.0);
        });
}

pub fn show_format_panel(ui: &mut egui::Ui, app: &mut DiagramsApp, palette: &UiPalette) {
    let has_sel = !app.selection.is_empty();
    let sel_is_edge = app
        .selection
        .first()
        .and_then(|id| app.active_model().cell(id))
        .is_some_and(|c| c.kind == CellKind::Edge);

    // Tab bar matching draw.io Format panel
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let tabs: &[(FormatTab, &str)] = if has_sel {
            &[
                (FormatTab::Style, "Style"),
                (FormatTab::Text, "Text"),
                (FormatTab::Arrange, "Arrange"),
            ]
        } else {
            &[(FormatTab::Diagram, "Diagram")]
        };
        let active_tab = if has_sel {
            if app.format_tab == FormatTab::Diagram {
                FormatTab::Style
            } else {
                app.format_tab
            }
        } else {
            FormatTab::Diagram
        };
        app.format_tab = active_tab;

        let tab_w = ui.available_width() / tabs.len() as f32;
        for &(tab, label) in tabs {
            let active = active_tab == tab;
            let (r, resp) = ui.allocate_exact_size(Vec2::new(tab_w, 28.0), Sense::click());
            let bg = if active { palette.card_bg } else { palette.panel_bg };
            ui.painter().rect_filled(r, CornerRadius::ZERO, bg);
            if active {
                ui.painter().line_segment(
                    [egui::Pos2::new(r.left(), r.bottom() - 1.0), egui::Pos2::new(r.right(), r.bottom() - 1.0)],
                    Stroke::new(2.0, palette.accent_text),
                );
            }
            ui.painter().text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                label,
                FontId::proportional(12.0),
                if active { palette.strong_text } else { palette.secondary_text },
            );
            if resp.clicked() {
                app.format_tab = tab;
            }
        }
    });
    ui.separator();

    ScrollArea::vertical()
        .id_salt("format_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(4.0);
            match app.format_tab {
                FormatTab::Diagram => show_diagram_tab(ui, app, palette),
                FormatTab::Style => show_style_tab(ui, app, palette, sel_is_edge),
                FormatTab::Text => show_text_tab(ui, app, palette),
                FormatTab::Arrange => show_arrange_tab(ui, app, palette),
            }
        });
}

fn show_diagram_tab(ui: &mut egui::Ui, app: &mut DiagramsApp, palette: &UiPalette) {
    let idx = app.active_page.min(app.doc.pages.len().saturating_sub(1));
    let m = &mut app.doc.pages[idx].model;
    section_header(ui, "View", palette);
    if ui.checkbox(&mut m.grid, "Grid").changed() {
        app.dirty = true;
    }
    ui.horizontal(|ui| {
        ui.label("Grid size:");
        if ui
            .add(egui::DragValue::new(&mut m.grid_size).range(4.0..=100.0).speed(1.0).suffix(" px"))
            .changed()
        {
            app.dirty = true;
        }
    });
    if ui.checkbox(&mut m.page_view, "Page View").changed() {
        app.dirty = true;
    }
    if ui.checkbox(&mut m.guides, "Guides").changed() {
        app.dirty = true;
    }
    if ui.checkbox(&mut m.shadow, "Shadow").changed() {
        app.dirty = true;
    }
    ui.checkbox(&mut app.canvas.show_connection_points, "Connection Points");

    ui.separator();
    section_header(ui, "Background", palette);
    let mut use_bg = m.background.is_some();
    ui.horizontal(|ui| {
        if ui.checkbox(&mut use_bg, "Custom Color").changed() {
            m.background = if use_bg { Some("#FFFFFF".to_string()) } else { None };
            app.dirty = true;
        }
        if let Some(hex) = &mut m.background {
            let mut c = Rgba::parse(hex).map(to_color32).unwrap_or(palette.paper_bg);
            if ui.color_edit_button_srgba(&mut c).changed() {
                *hex = from_color32(c).to_hex();
                app.dirty = true;
            }
        }
    });

    ui.separator();
    section_header(ui, "Paper Size", palette);
    let presets: &[(&str, f32, f32)] = &[
        ("A4 Portrait (827 × 1169)", 827.0, 1169.0),
        ("A4 Landscape (1169 × 827)", 1169.0, 827.0),
        ("US Letter Portrait (850 × 1100)", 850.0, 1100.0),
        ("US Letter Landscape (1100 × 850)", 1100.0, 850.0),
        ("Widescreen 16:9 (1280 × 720)", 1280.0, 720.0),
        ("HD 16:9 (1920 × 1080)", 1920.0, 1080.0),
    ];
    let cur_label = presets
        .iter()
        .find(|(_, w, h)| (m.page_width - w).abs() < 1.0 && (m.page_height - h).abs() < 1.0)
        .map(|(l, _, _)| *l)
        .unwrap_or("Custom");
    ComboBox::from_id_salt("paper_size")
        .selected_text(cur_label)
        .width(ui.available_width() - 8.0)
        .show_ui(ui, |ui| {
            for &(label, w, h) in presets {
                if ui.selectable_label(cur_label == label, label).clicked() {
                    m.page_width = w;
                    m.page_height = h;
                    app.dirty = true;
                }
            }
        });
    ui.horizontal(|ui| {
        ui.label("W:");
        if ui.add(egui::DragValue::new(&mut m.page_width).range(200.0..=5000.0).suffix(" px")).changed() {
            app.dirty = true;
        }
        ui.label("H:");
        if ui.add(egui::DragValue::new(&mut m.page_height).range(200.0..=5000.0).suffix(" px")).changed() {
            app.dirty = true;
        }
    });

    ui.separator();
    section_header(ui, "File Format", palette);
    ui.checkbox(&mut app.doc.compressed, "Compress XML on save (.drawio)");
    ui.add_space(6.0);
    if ui
        .add_sized([ui.available_width(), 26.0], Button::new("Edit XML Source…"))
        .clicked()
    {
        app.open_xml_dialog();
    }
    ui.add_space(4.0);
    if ui
        .add_sized([ui.available_width(), 26.0], Button::new("Auto-Layout Diagram"))
        .clicked()
    {
        app.push_undo();
        app.active_model_mut().auto_layout_hierarchical();
        app.request_fit = true;
        app.dirty = true;
    }
}

fn show_style_tab(ui: &mut egui::Ui, app: &mut DiagramsApp, palette: &UiPalette, is_edge: bool) {
    let Some(first_id) = app.selection.first().cloned() else {
        return;
    };
    let Some(cell_snap) = app.active_model().cell(&first_id).cloned() else {
        return;
    };
    let st = &cell_snap.style;

    // Classic draw.io color pair presets
    section_header(ui, "Preset Styles", palette);
    let swatch_w = (ui.available_width() - 7.0 * 3.0) / 8.0;
    for row in DRAWIO_SWATCH_PAIRS.chunks(8) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            for &(fill_hex, stroke_hex) in row {
                let fc = Rgba::parse(fill_hex).map(to_color32).unwrap_or(Color32::WHITE);
                let sc = Rgba::parse(stroke_hex).map(to_color32).unwrap_or(Color32::BLACK);
                let (r, resp) = ui.allocate_exact_size(Vec2::new(swatch_w, 19.0), Sense::click());
                ui.painter().rect(r, CornerRadius::same(3), fc, Stroke::new(1.5, sc), StrokeKind::Inside);
                if resp.clicked() {
                    app.apply_style_change(|s| {
                        s.set("fillColor", fill_hex);
                        s.set("strokeColor", stroke_hex);
                    });
                }
                resp.on_hover_text(format!("Fill {fill_hex} / Line {stroke_hex}"));
            }
        });
    }

    ui.separator();

    if !is_edge {
        // Shape selector
        section_header(ui, "Shape", palette);
        let cur_kind = st.shape_kind();
        ComboBox::from_id_salt("shape_kind_picker")
            .selected_text(cur_kind.display_name())
            .width(ui.available_width() - 8.0)
            .show_ui(ui, |ui| {
                for &k in ShapeKind::ALL {
                    if ui.selectable_label(cur_kind == k, k.display_name()).clicked() {
                        app.apply_style_change(|s| s.set_shape_kind(k));
                    }
                }
            });

        // Fill & Gradient
        ui.separator();
        section_header(ui, "Fill", palette);
        let mut has_fill = st.get("fillColor") != Some("none");
        let mut fill_c = palette
            .scheme
            .resolve_fill(st.get("fillColor"))
            .map(to_color32)
            .unwrap_or(palette.paper_bg);
        ui.horizontal(|ui| {
            if ui.checkbox(&mut has_fill, "Fill").changed() {
                let hex = from_color32(fill_c).to_hex();
                app.apply_style_change(|s| {
                    if has_fill {
                        s.set("fillColor", hex.clone());
                    } else {
                        s.set("fillColor", "none");
                    }
                });
            }
            if has_fill && ui.color_edit_button_srgba(&mut fill_c).changed() {
                let hex = from_color32(fill_c).to_hex();
                app.apply_style_change(|s| s.set("fillColor", hex.clone()));
            }
        });

        let mut has_grad = st.get("gradientColor").is_some_and(|v| v != "none");
        let mut grad_c = st
            .get("gradientColor")
            .and_then(Rgba::parse)
            .map(to_color32)
            .unwrap_or(Color32::from_rgb(0xB3, 0xB3, 0xB3));
        ui.horizontal(|ui| {
            if ui.checkbox(&mut has_grad, "Gradient").changed() {
                let hex = from_color32(grad_c).to_hex();
                app.apply_style_change(|s| {
                    if has_grad {
                        s.set("gradientColor", hex.clone());
                    } else {
                        s.remove("gradientColor");
                    }
                });
            }
            if has_grad && ui.color_edit_button_srgba(&mut grad_c).changed() {
                let hex = from_color32(grad_c).to_hex();
                app.apply_style_change(|s| s.set("gradientColor", hex.clone()));
            }
        });
    }

    // Line / Stroke
    ui.separator();
    section_header(ui, "Line", palette);
    let mut has_stroke = st.get("strokeColor") != Some("none");
    let mut stroke_c = palette
        .scheme
        .resolve_stroke(st.get("strokeColor"))
        .map(to_color32)
        .unwrap_or(Color32::BLACK);
    let mut stroke_w = st.stroke_width();
    ui.horizontal(|ui| {
        if ui.checkbox(&mut has_stroke, "Line").changed() {
            let hex = from_color32(stroke_c).to_hex();
            app.apply_style_change(|s| {
                if has_stroke {
                    s.set("strokeColor", hex.clone());
                } else {
                    s.set("strokeColor", "none");
                }
            });
        }
        if has_stroke && ui.color_edit_button_srgba(&mut stroke_c).changed() {
            let hex = from_color32(stroke_c).to_hex();
            app.apply_style_change(|s| s.set("strokeColor", hex.clone()));
        }
        if ui
            .add(egui::DragValue::new(&mut stroke_w).range(0.0..=20.0).speed(0.25).suffix(" pt"))
            .changed()
        {
            let v = format!("{stroke_w:.1}");
            app.apply_style_change(|s| s.set("strokeWidth", v.clone()));
        }
    });

    // Dash style buttons
    let dash = st.dash_style();
    ui.horizontal(|ui| {
        for (d, lbl) in [
            (DashStyle::Solid, "Solid"),
            (DashStyle::Dashed, "Dashed"),
            (DashStyle::Dotted, "Dotted"),
        ] {
            if ui.selectable_label(dash == d, lbl).clicked() {
                app.apply_style_change(|s| s.set_dash_style(d));
            }
        }
    });

    if is_edge {
        ui.separator();
        section_header(ui, "Connector", palette);
        let es = st.edge_style();
        ui.horizontal(|ui| {
            for s_opt in [EdgeStyle::Orthogonal, EdgeStyle::Straight, EdgeStyle::Curved] {
                if ui.selectable_label(es == s_opt, s_opt.display_name()).clicked() {
                    app.apply_style_change(|s| s.set_edge_style(s_opt));
                }
            }
        });
        let sa = st.start_arrow();
        let ea = st.end_arrow();
        let mut sfill = st.start_fill();
        let mut efill = st.end_fill();
        ui.horizontal(|ui| {
            ui.label("Start:");
            ComboBox::from_id_salt("fmt_start_arrow")
                .selected_text(sa.display_name())
                .width(96.0)
                .show_ui(ui, |ui| {
                    for &ah in ArrowHead::ALL {
                        if ui.selectable_label(sa == ah, ah.display_name()).clicked() {
                            app.apply_style_change(|s| s.set("startArrow", ah.as_str()));
                        }
                    }
                });
            if ui.checkbox(&mut sfill, "Fill").changed() {
                app.apply_style_change(|s| s.set("startFill", if sfill { "1" } else { "0" }));
            }
        });
        ui.horizontal(|ui| {
            ui.label("End:  ");
            ComboBox::from_id_salt("fmt_end_arrow")
                .selected_text(ea.display_name())
                .width(96.0)
                .show_ui(ui, |ui| {
                    for &ah in ArrowHead::ALL {
                        if ui.selectable_label(ea == ah, ah.display_name()).clicked() {
                            app.apply_style_change(|s| s.set("endArrow", ah.as_str()));
                        }
                    }
                });
            if ui.checkbox(&mut efill, "Fill").changed() {
                app.apply_style_change(|s| s.set("endFill", if efill { "1" } else { "0" }));
            }
        });
        let mut esize = st.end_size();
        ui.horizontal(|ui| {
            ui.label("Arrow size:");
            if ui.add(egui::DragValue::new(&mut esize).range(3.0..=32.0).speed(0.5)).changed() {
                let v = format!("{esize:.0}");
                app.apply_style_change(|s| {
                    s.set("endSize", v.clone());
                    s.set("startSize", v.clone());
                });
            }
        });
        if ui.button("Clear Waypoints").clicked() {
            app.clear_edge_waypoints();
        }
    }

    // Effects
    ui.separator();
    section_header(ui, "Effects", palette);
    let mut rounded = st.is_rounded();
    let mut shadow = st.shadow();
    let mut glass = st.glass();
    ui.horizontal(|ui| {
        if ui.checkbox(&mut rounded, "Rounded").changed() {
            app.apply_style_change(|s| s.set("rounded", if rounded { "1" } else { "0" }));
        }
        if ui.checkbox(&mut shadow, "Shadow").changed() {
            app.apply_style_change(|s| s.set("shadow", if shadow { "1" } else { "0" }));
        }
        if !is_edge && ui.checkbox(&mut glass, "Glass").changed() {
            app.apply_style_change(|s| s.set("glass", if glass { "1" } else { "0" }));
        }
    });
    if rounded && !is_edge {
        let mut arc = st.get_f32("arcSize", 15.0);
        ui.horizontal(|ui| {
            ui.label("Corner %:");
            if ui.add(egui::Slider::new(&mut arc, 0.0..=50.0).show_value(true)).changed() {
                let v = format!("{arc:.0}");
                app.apply_style_change(|s| s.set("arcSize", v.clone()));
            }
        });
    }
    let mut opacity_pct = st.opacity() * 100.0;
    ui.horizontal(|ui| {
        ui.label("Opacity:");
        if ui.add(egui::Slider::new(&mut opacity_pct, 5.0..=100.0).suffix("%")).changed() {
            let v = format!("{opacity_pct:.0}");
            app.apply_style_change(|s| s.set("opacity", v.clone()));
        }
    });
}

fn show_text_tab(ui: &mut egui::Ui, app: &mut DiagramsApp, palette: &UiPalette) {
    let Some(first_id) = app.selection.first().cloned() else {
        return;
    };
    let Some(cell_snap) = app.active_model().cell(&first_id).cloned() else {
        return;
    };
    let st = &cell_snap.style;

    section_header(ui, "Font", palette);
    let families = ["Helvetica", "Noto Sans", "Arial", "Courier New", "Georgia", "Verdana"];
    let cur_fam = st.font_family();
    ComboBox::from_id_salt("font_family")
        .selected_text(cur_fam)
        .width(ui.available_width() - 8.0)
        .show_ui(ui, |ui| {
            for fam in families {
                if ui.selectable_label(cur_fam == fam, fam).clicked() {
                    app.apply_style_change(|s| s.set("fontFamily", fam));
                }
            }
        });

    let mut fsize = st.font_size(12.0);
    ui.horizontal(|ui| {
        ui.label("Size:");
        if ui
            .add(egui::DragValue::new(&mut fsize).range(6.0..=96.0).speed(0.5).suffix(" pt"))
            .changed()
        {
            let v = format!("{fsize:.0}");
            app.apply_style_change(|s| s.set("fontSize", v.clone()));
        }
        if ui.selectable_label(st.is_bold(), RichText::new("B").strong()).clicked() {
            app.apply_style_change(|s| s.toggle_font_flag(1));
        }
        if ui.selectable_label(st.is_italic(), RichText::new("I").italics()).clicked() {
            app.apply_style_change(|s| s.toggle_font_flag(2));
        }
        if ui.selectable_label(st.is_underline(), RichText::new("U").underline()).clicked() {
            app.apply_style_change(|s| s.toggle_font_flag(4));
        }
        if ui.selectable_label(st.is_strikethrough(), RichText::new("S").strikethrough()).clicked() {
            app.apply_style_change(|s| s.toggle_font_flag(8));
        }
    });

    ui.separator();
    section_header(ui, "Alignment", palette);
    let ha = st.h_align();
    ui.horizontal(|ui| {
        ui.label("Horizontal:");
        if ui.selectable_label(ha == HAlign::Left, "Left").clicked() {
            app.apply_style_change(|s| s.set("align", "left"));
        }
        if ui.selectable_label(ha == HAlign::Center, "Center").clicked() {
            app.apply_style_change(|s| s.set("align", "center"));
        }
        if ui.selectable_label(ha == HAlign::Right, "Right").clicked() {
            app.apply_style_change(|s| s.set("align", "right"));
        }
    });
    let va = st.v_align();
    ui.horizontal(|ui| {
        ui.label("Vertical:    ");
        if ui.selectable_label(va == VAlign::Top, "Top").clicked() {
            app.apply_style_change(|s| s.set("verticalAlign", "top"));
        }
        if ui.selectable_label(va == VAlign::Middle, "Mid").clicked() {
            app.apply_style_change(|s| s.set("verticalAlign", "middle"));
        }
        if ui.selectable_label(va == VAlign::Bottom, "Bot").clicked() {
            app.apply_style_change(|s| s.set("verticalAlign", "bottom"));
        }
    });

    ui.separator();
    section_header(ui, "Color", palette);
    let mut fc = to_color32(palette.scheme.resolve_font(st.get("fontColor")));
    ui.horizontal(|ui| {
        ui.label("Font Color:");
        if ui.color_edit_button_srgba(&mut fc).changed() {
            let hex = from_color32(fc).to_hex();
            app.apply_style_change(|s| s.set("fontColor", hex.clone()));
        }
    });
    // Quick color dots
    let sw = (ui.available_width() - 7.0 * 3.0) / 8.0;
    for row in QUICK_COLORS.chunks(8) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            for &hex in row {
                let c = Rgba::parse(hex).map(to_color32).unwrap_or(Color32::BLACK);
                let (r, resp) = ui.allocate_exact_size(Vec2::new(sw, 15.0), Sense::click());
                ui.painter().rect(
                    r,
                    CornerRadius::same(2),
                    c,
                    Stroke::new(0.8, palette.border),
                    StrokeKind::Inside,
                );
                if resp.clicked() {
                    app.apply_style_change(|s| s.set("fontColor", hex));
                }
            }
        });
    }

    let mut has_lbg = st.get("labelBackgroundColor").is_some_and(|v| v != "none" && v != "default");
    let mut lbg_c = palette
        .scheme
        .resolve_optional(st.get("labelBackgroundColor"))
        .map(to_color32)
        .unwrap_or(palette.paper_bg);
    ui.horizontal(|ui| {
        if ui.checkbox(&mut has_lbg, "Label Background").changed() {
            let hex = from_color32(lbg_c).to_hex();
            app.apply_style_change(|s| {
                if has_lbg {
                    s.set("labelBackgroundColor", hex.clone());
                } else {
                    s.remove("labelBackgroundColor");
                }
            });
        }
        if has_lbg && ui.color_edit_button_srgba(&mut lbg_c).changed() {
            let hex = from_color32(lbg_c).to_hex();
            app.apply_style_change(|s| s.set("labelBackgroundColor", hex.clone()));
        }
    });

    ui.separator();
    let mut wrap = st.word_wrap();
    if ui.checkbox(&mut wrap, "Word Wrap").changed() {
        app.apply_style_change(|s| s.set("whiteSpace", if wrap { "wrap" } else { "nowrap" }));
    }
    let mut pad = st.spacing();
    ui.horizontal(|ui| {
        ui.label("Padding:");
        if ui.add(egui::DragValue::new(&mut pad).range(0.0..=40.0).suffix(" px")).changed() {
            let v = format!("{pad:.0}");
            app.apply_style_change(|s| s.set("spacing", v.clone()));
        }
    });

    ui.separator();
    section_header(ui, "Label Text", palette);
    let mut label = cell_snap.plain_label();
    if ui
        .add(TextEdit::multiline(&mut label).desired_rows(3).desired_width(f32::INFINITY))
        .changed()
    {
        app.push_undo();
        if let Some(c) = app.active_model_mut().cell_mut(&first_id) {
            c.set_plain_label(&label);
            app.dirty = true;
        }
    }
}

fn show_arrange_tab(ui: &mut egui::Ui, app: &mut DiagramsApp, palette: &UiPalette) {
    let Some(first_id) = app.selection.first().cloned() else {
        return;
    };
    let Some(cell_snap) = app.active_model().cell(&first_id).cloned() else {
        return;
    };

    section_header(ui, "Order", palette);
    ui.horizontal(|ui| {
        if ui.button("To Front").clicked() {
            app.push_undo();
            let sel = app.selection.clone();
            app.active_model_mut().bring_to_front(&sel);
        }
        if ui.button("To Back").clicked() {
            app.push_undo();
            let sel = app.selection.clone();
            app.active_model_mut().send_to_back(&sel);
        }
    });
    ui.horizontal(|ui| {
        if ui.button("Forward").clicked() {
            app.push_undo();
            let sel = app.selection.clone();
            app.active_model_mut().bring_forward(&sel);
        }
        if ui.button("Backward").clicked() {
            app.push_undo();
            let sel = app.selection.clone();
            app.active_model_mut().send_backward(&sel);
        }
    });

    if cell_snap.kind == CellKind::Vertex {
        ui.separator();
        section_header(ui, "Position & Size", palette);
        let mut x = cell_snap.geometry.x;
        let mut y = cell_snap.geometry.y;
        let mut w = cell_snap.geometry.width;
        let mut h = cell_snap.geometry.height;
        ui.horizontal(|ui| {
            ui.label("X:");
            if ui.add(egui::DragValue::new(&mut x).speed(1.0).suffix(" pt")).changed() {
                app.push_undo();
                if let Some(c) = app.active_model_mut().cell_mut(&first_id) {
                    c.geometry.x = x;
                    app.dirty = true;
                }
            }
            ui.label("Y:");
            if ui.add(egui::DragValue::new(&mut y).speed(1.0).suffix(" pt")).changed() {
                app.push_undo();
                if let Some(c) = app.active_model_mut().cell_mut(&first_id) {
                    c.geometry.y = y;
                    app.dirty = true;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("W:");
            if ui.add(egui::DragValue::new(&mut w).range(8.0..=4000.0).speed(1.0).suffix(" pt")).changed() {
                app.push_undo();
                if let Some(c) = app.active_model_mut().cell_mut(&first_id) {
                    c.geometry.width = w;
                    app.dirty = true;
                }
            }
            ui.label("H:");
            if ui.add(egui::DragValue::new(&mut h).range(8.0..=4000.0).speed(1.0).suffix(" pt")).changed() {
                app.push_undo();
                if let Some(c) = app.active_model_mut().cell_mut(&first_id) {
                    c.geometry.height = h;
                    app.dirty = true;
                }
            }
        });

        ui.separator();
        section_header(ui, "Angle", palette);
        let mut rot = cell_snap.style.rotation_deg();
        ui.horizontal(|ui| {
            if ui.add(egui::Slider::new(&mut rot, -180.0..=180.0).suffix("°")).changed() {
                let v = format!("{rot:.0}");
                app.apply_style_change(|s| s.set("rotation", v.clone()));
            }
        });
        ui.horizontal(|ui| {
            if ui.button("Rotate -90°").clicked() {
                app.rotate_selection(-90.0);
            }
            if ui.button("Rotate +90°").clicked() {
                app.rotate_selection(90.0);
            }
            if ui.button("Reset 0°").clicked() {
                app.apply_style_change(|s| s.remove("rotation"));
            }
        });
    }

    if app.selection.len() >= 2 {
        ui.separator();
        section_header(ui, "Align Selection", palette);
        ui.horizontal(|ui| {
            if ui.button("Left").clicked() { app.align_selection("left"); }
            if ui.button("Center").clicked() { app.align_selection("center"); }
            if ui.button("Right").clicked() { app.align_selection("right"); }
        });
        ui.horizontal(|ui| {
            if ui.button("Top").clicked() { app.align_selection("top"); }
            if ui.button("Middle").clicked() { app.align_selection("middle"); }
            if ui.button("Bottom").clicked() { app.align_selection("bottom"); }
        });
        if app.selection.len() >= 3 {
            ui.horizontal(|ui| {
                if ui.button("Distribute H").clicked() { app.distribute_selection(true); }
                if ui.button("Distribute V").clicked() { app.distribute_selection(false); }
            });
        }
    }

    ui.separator();
    section_header(ui, "Options", palette);
    let mut locked = cell_snap.locked;
    let mut connectable = cell_snap.connectable;
    if ui.checkbox(&mut locked, "Lock position & size").changed() {
        app.push_undo();
        if let Some(c) = app.active_model_mut().cell_mut(&first_id) {
            c.locked = locked;
            if locked {
                c.style.set("locked", "1");
            } else {
                c.style.remove("locked");
            }
            app.dirty = true;
        }
    }
    if ui.checkbox(&mut connectable, "Connectable").changed() {
        app.push_undo();
        if let Some(c) = app.active_model_mut().cell_mut(&first_id) {
            c.connectable = connectable;
            app.dirty = true;
        }
    }

    ui.separator();
    section_header(ui, "Raw Style", palette);
    let mut raw_style = cell_snap.style.serialize();
    if ui
        .add(TextEdit::multiline(&mut raw_style).desired_rows(3).desired_width(f32::INFINITY))
        .changed()
    {
        app.push_undo();
        if let Some(c) = app.active_model_mut().cell_mut(&first_id) {
            c.style = drawio_core::CellStyle::parse(&raw_style);
            app.dirty = true;
        }
    }
}

pub fn show_page_tabs(ui: &mut egui::Ui, app: &mut DiagramsApp, palette: &UiPalette) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;

        if icon_button(
            ui,
            ToolIcon::AddPage,
            "Add new page",
            false,
            true,
            palette.accent_text,
            palette.accent_bg,
            palette.text,
        )
        .clicked()
        {
            app.add_page();
        }

        let mut switch_to = None;
        let mut rename_idx = None;
        let mut dup_idx = None;
        let mut del_idx = None;
        let mut move_dir = None;

        let page_count = app.doc.pages.len();
        for (idx, page) in app.doc.pages.iter().enumerate() {
            let active = idx == app.active_page;
            let frame = Frame::new()
                .fill(if active { palette.card_bg } else { palette.panel_bg })
                .stroke(Stroke::new(
                    1.0,
                    if active { palette.strong_border } else { palette.border },
                ))
                .corner_radius(CornerRadius::same(3))
                .inner_margin(Margin::symmetric(10, 3));
            let resp = frame
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(&page.name)
                                .size(12.0)
                                .strong()
                                .color(if active { palette.strong_text } else { palette.secondary_text }),
                        )
                        .sense(Sense::click()),
                    )
                })
                .inner;

            if resp.clicked() {
                switch_to = Some(idx);
            }
            if resp.double_clicked() {
                rename_idx = Some(idx);
            }
            resp.context_menu(|ui| {
                if ui.button("Rename…").clicked() {
                    rename_idx = Some(idx);
                    ui.close();
                }
                if ui.button("Duplicate Page").clicked() {
                    dup_idx = Some(idx);
                    ui.close();
                }
                if ui.add_enabled(idx > 0, Button::new("Move Left")).clicked() {
                    move_dir = Some((idx, -1i32));
                    ui.close();
                }
                if ui.add_enabled(idx + 1 < page_count, Button::new("Move Right")).clicked() {
                    move_dir = Some((idx, 1i32));
                    ui.close();
                }
                ui.separator();
                if ui.add_enabled(page_count > 1, Button::new("Delete Page")).clicked() {
                    del_idx = Some(idx);
                    ui.close();
                }
            });
        }

        if let Some(i) = switch_to {
            app.switch_page(i);
        }
        if let Some(i) = rename_idx {
            app.rename_page_idx = Some(i);
            app.rename_page_buf = app.doc.pages[i].name.clone();
        }
        if let Some(i) = dup_idx {
            app.duplicate_page(i);
        }
        if let Some((i, dir)) = move_dir {
            let target = (i as i32 + dir) as usize;
            app.doc.pages.swap(i, target);
            app.active_page = target;
            app.dirty = true;
        }
        if let Some(i) = del_idx {
            app.delete_page(i);
        }

        // Right-aligned live status readout
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let mode = if app.doc.compressed { "Compressed" } else { "Plain XML" };
            ui.label(
                RichText::new(format!(
                    "X: {:.0}, Y: {:.0}  |  Selected: {}  |  {:.0}%  |  {}",
                    app.canvas.cursor_world.x,
                    app.canvas.cursor_world.y,
                    app.selection.len(),
                    app.canvas.zoom * 100.0,
                    mode
                ))
                .size(11.0)
                .color(palette.secondary_text),
            );
        });
    });
}

fn section_header(ui: &mut egui::Ui, title: &str, palette: &UiPalette) {
    ui.add_space(2.0);
    ui.label(
        RichText::new(title)
            .strong()
            .size(11.5)
            .color(palette.strong_text),
    );
    ui.add_space(2.0);
}
