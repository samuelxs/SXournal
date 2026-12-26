use super::*;
fn choice(ui: &mut Ui, label: &str, active: bool) -> bool {
    let mut btn =
        Button::new(
            RichText::new(label)
                .strong()
                .color(if active { Color32::WHITE } else { INK }),
        );
    if active {
        btn = btn.fill(TEAL)
    }
    ui.add(btn).clicked()
}
fn held(ctx: &Context) -> Option<Tool> {
    ctx.input(|i| {
        if i.modifiers.command || i.modifiers.alt {
            None
        } else {
            [
                (Key::Space, Pan),
                (Key::E, Erase),
                (Key::S, Select),
                (Key::H, Highlight),
                (Key::L, Line),
            ]
            .into_iter()
            .find(|(k, _)| i.key_down(*k))
            .map(|(_, t)| t)
        }
    })
}
impl App {
    fn bars(&mut self, ctx: &Context) {
        let name = self
            .path
            .as_ref()
            .or(self.book.source.as_ref())
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or("Untitled notebook".into());
        let title = format!(
            "{}{}",
            if self.dirty || self.editing.is_some() {
                "• "
            } else {
                ""
            },
            name
        );
        let hint = if self.focus_mode {
            "  ·  F11 to show toolbar"
        } else {
            ""
        };
        ctx.send_viewport_cmd(ViewportCommand::Title(format!("{title} — SXournal{hint}")));
        if !self.recovery.error.is_empty() || !self.message.is_empty() {
            TopBottomPanel::bottom("status").show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if self.recovery.error.is_empty() {
                        if ui.small_button("Dismiss").clicked() {
                            self.message.clear();
                        }
                        ui.label(&self.message);
                    } else {
                        ui.colored_label(Color32::DARK_RED, &self.recovery.error);
                    }
                });
            });
        }
        if self.focus_mode {
            return;
        }
        TopBottomPanel::top("menu")
            .frame(
                Frame::new()
                    .fill(Color32::WHITE)
                    .inner_margin(Margin::symmetric(10, 6)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.;
                    ui.spacing_mut().button_padding = vec2(7., 6.);
                    ui.menu_button(RichText::new("File").strong().color(TEAL), |ui| {
                        ui.set_min_width(170.);
                        ui.label(RichText::new(&title).strong());
                        ui.separator();
                        if ui.button("New    Ctrl+N").clicked() {
                            ui.close_menu();
                            self.request(Action::New, ctx);
                        }
                        if ui.button("Open    Ctrl+O").clicked() {
                            ui.close_menu();
                            self.request(Action::Open, ctx);
                        }
                        if ui.button("Save    Ctrl+S").clicked() {
                            ui.close_menu();
                            self.save(false);
                        }
                        if ui.button("Save as    Ctrl+Shift+S").clicked() {
                            ui.close_menu();
                            self.save(true);
                        }
                        if ui.button("Export PDF").clicked() {
                            ui.close_menu();
                            self.export_pdf();
                        }
                        ui.separator();
                        if ui.button("Updates").clicked() {
                            ui.close_menu();
                            self.finish();
                            self.updates.open();
                        }
                        if ui.button("Mouse controls & shortcuts").clicked() {
                            ui.close_menu();
                            self.finish();
                            self.settings = true;
                        }
                    });
                    ui.separator();
                    for t in TOOLS {
                        if choice(ui, &format!("{t:?}"), self.bindings[0] == t) {
                            self.finish();
                            self.bindings[0] = t;
                            self.selected.clear();
                        }
                    }

                    if ui
                        .add_enabled(self.history.can_undo(), Button::new("Undo"))
                        .clicked()
                    {
                        self.history(false);
                    }
                    if ui
                        .add_enabled(self.history.can_redo(), Button::new("Redo"))
                        .clicked()
                    {
                        self.history(true);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .button("Focus")
                            .on_hover_text("Hide toolbar · F11 or Esc to restore")
                            .clicked()
                        {
                            self.focus_mode = true;
                        }
                        ui.separator();
                        if ui
                            .add_enabled(self.index + 1 < self.book.pages.len(), Button::new(">"))
                            .on_hover_text("Next page")
                            .clicked()
                        {
                            self.goto(self.index + 1);
                        }
                        ui.menu_button(
                            format!("{} / {}", self.index + 1, self.book.pages.len()),
                            |ui| {
                                if ui.button("+ Page").clicked() {
                                    ui.close_menu();
                                    self.book.pages.push(Page::default());
                                    self.goto(self.book.pages.len() - 1);
                                    self.dirty = true;
                                    self.recovery.pending = true;
                                    self.message.clear();
                                }
                                ui.label("Zoom");
                                ui.horizontal(|ui| {
                                    if ui.button("−").clicked() {
                                        self.zoom = (self.zoom / 1.2).max(0.3);
                                    }
                                    if ui
                                        .button(format!("{:.0}%", self.zoom * 100.))
                                        .on_hover_text("Reset view")
                                        .clicked()
                                    {
                                        self.zoom = 1.;
                                        self.pan = Vec2::ZERO;
                                    }
                                    if ui.button("+").clicked() {
                                        self.zoom = (self.zoom * 1.2).min(5.);
                                    }
                                });
                            },
                        )
                        .response
                        .on_hover_text("Add page or adjust zoom");
                        if ui
                            .add_enabled(self.index > 0, Button::new("<"))
                            .on_hover_text("Previous page")
                            .clicked()
                        {
                            self.goto(self.index - 1);
                        }
                    });
                });
            });
    }
    fn dialogs(&mut self, ctx: &Context) {
        if self.settings {
            Modal::new(Id::new("settings")).show(ctx, |ui| {
                ui.set_width(365.);
                ui.heading("Mouse controls");
                ui.add_space(10.);
                Grid::new("keys").spacing([40., 8.]).show(ui, |ui| {
                    for (i, label) in [
                        "Left / primary",
                        "Right",
                        "Middle",
                        "Back / button 4",
                        "Forward / button 5",
                    ]
                    .iter()
                    .enumerate()
                    {
                        ui.label(*label);
                        ComboBox::from_id_salt(i)
                            .selected_text(format!("{:?}", self.bindings[i]))
                            .show_ui(ui, |ui| {
                                for t in TOOLS {
                                    ui.selectable_value(&mut self.bindings[i], t, format!("{t:?}"));
                                }
                            });
                        ui.end_row();
                    }
                });
                ui.add_space(12.);
                ui.strong("Hold key + left drag");
                ui.label("E   Erase     S   Select     H   Highlight     L   Line");
                ui.label("Space   Pan     Shift   Snap line to axis");
                ui.label("T   Type at pointer     Esc   Finish text");
                ui.label("Hold the Erase button still for 0.4 s, then drag to move.");
                ui.label("Shift + select   Toggle item     Delete   Remove");
                ui.label("Ctrl + S   Save     Ctrl + Shift + S   Save as");
                ui.label("Ctrl + Z / Y   Undo / redo     PgUp / PgDn   Page");
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Defaults").clicked() {
                        self.bindings = DEFAULTS
                    }
                    if choice(ui, "Apply", true) {
                        let path = config();
                        if let Err(e) = std::fs::create_dir_all(path.parent().unwrap())
                            .map_err(|e| e.into())
                            .and_then(|_| {
                                write_file(&path, &serde_json::to_vec(&self.bindings).unwrap())
                            })
                        {
                            self.message = e.to_string()
                        }
                        self.settings = false;
                    }
                });
            });
        }
        if let Some(a) = self.confirm {
            Modal::new(Id::new("unsaved")).show(ctx, |ui| {
                ui.heading("Save notebook changes?");
                ui.label("Unsaved annotations will be lost if you discard them.");
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        self.confirm = None
                    }
                    if ui.button("Discard").clicked() {
                        self.perform(a, ctx)
                    }
                    if choice(ui, "Save", true) && self.save(false) {
                        self.perform(a, ctx)
                    }
                });
            });
        }
    }
    pub(super) fn keys(&mut self, ctx: &Context) {
        let key = |k| ctx.input(|i| i.key_pressed(k));
        if key(Key::F11) && self.drag.is_none() {
            self.focus_mode = !self.focus_mode;
        } else if key(Key::Escape)
            && self.focus_mode
            && self.editing.is_none()
            && self.selected.is_empty()
        {
            self.focus_mode = false;
        } else if ctx.input(|i| i.modifiers.command) {
            if key(Key::S) {
                self.save(ctx.input(|i| i.modifiers.shift));
            } else if key(Key::O) {
                self.request(Action::Open, ctx)
            } else if key(Key::N) {
                self.request(Action::New, ctx)
            } else if self.editing.is_none() && self.drag.is_none() {
                if key(Key::Z) {
                    self.history(ctx.input(|i| i.modifiers.shift))
                }
                if key(Key::Y) {
                    self.history(true)
                }
            }
        } else if key(Key::Escape) {
            self.finish();
            self.selected.clear();
        } else if self.editing.is_none() && self.drag.is_none() {
            if key(Key::Delete) {
                self.remove_selected()
            }
            if key(Key::PageDown) && self.index + 1 < self.book.pages.len() {
                self.goto(self.index + 1)
            }
            if key(Key::PageUp) && self.index > 0 {
                self.goto(self.index - 1)
            }
        }
    }
    pub(super) fn ink(&self, tool: Tool) -> [u8; 3] {
        match tool {
            Text => self.text_color,
            Line => self.line_color,
            Highlight => self.marker_color,
            _ => self.pen_color,
        }
    }

    fn apply_color(&mut self, tool: Tool, color: [u8; 3]) {
        match tool {
            Text => {
                self.text_color = color;
                if let Some(i) = self.editing {
                    self.marks()[i].color = color;
                    self.recovery.pending = true;
                }
            }
            Line => self.line_color = color,
            Highlight => self.marker_color = color,
            _ => self.pen_color = color,
        }
    }

    fn apply_size(&mut self, pt: f32) {
        self.text_pt = pt.clamp(6., 96.);
        if let Some(i) = self.editing {
            self.marks()[i].width = self.text_pt / xoj::PT;
            self.recovery.pending = true;
        }
    }

    fn palette_tool(&self) -> Tool {
        if self.editing.is_some() {
            return Text;
        }
        match self.bindings[0] {
            t @ (Pen | Line | Highlight | Text) => t,
            _ => Pen,
        }
    }

    fn note_size(&self) -> f32 {
        self.editing
            .map_or(self.text_pt, |i| self.page().marks[i].width * xoj::PT)
    }

    // Take only wheel events over the handle, before egui smooths them into
    // zoom deltas that could spill into the page after the pointer moves.
    fn palette_wheel(&mut self, ctx: &Context, raw: &mut RawInput) {
        if self.settings || self.confirm.is_some() || self.drag.is_some() {
            return;
        }
        let id = Id::new("floating ink");
        let Some(bounds) = ctx.memory(|m| m.area_rect(id)) else {
            return;
        };
        let mut pointer = ctx.pointer_hover_pos();
        let now = raw.time.unwrap_or_else(|| ctx.input(|i| i.time));
        raw.events.retain(|event| {
            match *event {
                Event::PointerMoved(p) => pointer = Some(p),
                Event::PointerGone => pointer = None,
                Event::MouseWheel {
                    delta,
                    modifiers,
                    unit,
                } if delta.y != 0.
                    && pointer.is_some_and(|p| {
                        bounds.contains(p) && ctx.layer_id_at(p).is_some_and(|l| l.id == id)
                    }) =>
                {
                    let ticks = match unit {
                        MouseWheelUnit::Point => delta.y / 40.,
                        _ => delta.y,
                    };
                    let steps = ticks.abs().round().clamp(1., 96.) as i32 * delta.y.signum() as i32;
                    let tool = self.palette_tool();
                    if modifiers.ctrl {
                        match tool {
                            Text => self.apply_size(self.note_size() + steps as f32),
                            Highlight => {
                                self.marker_width =
                                    (self.marker_width + steps as f32).clamp(1., 60.)
                            }
                            _ => self.width = (self.width + steps as f32 * 0.5).clamp(1., 9.),
                        }
                        self.size_hint = Some((tool, now + 1.2));
                    } else {
                        self.size_hint = None;
                        let color = self
                            .editing
                            .map_or_else(|| self.ink(tool), |i| self.page().marks[i].color);
                        let current = COLORS
                            .iter()
                            .position(|c| *c == color)
                            .map_or(if steps > 0 { -1 } else { 0 }, |i| i as i32);
                        let next = (current + steps).rem_euclid(COLORS.len() as i32);
                        self.apply_color(tool, COLORS[next as usize]);
                    }
                    ctx.request_repaint();
                    return false;
                }
                _ => {}
            }
            true
        });
    }

    fn show_size_hint(&mut self, ctx: &Context, area: Rect, handle: &Response, tool: Tool) {
        let Some((changed, until)) = self.size_hint else {
            return;
        };
        let remaining = until - ctx.input(|i| i.time);
        if remaining <= 0. || changed != tool || handle.clicked() || handle.dragged() {
            self.size_hint = None;
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(remaining));
        let label = match tool {
            Text => format!("{} pt", (self.note_size() * 100.).round() / 100.),
            Highlight => format!("{:.1}", self.marker_width),
            _ => format!("{:.1}", self.width),
        };
        // Paint only, so the readout never intercepts a stroke or wheel event.
        let painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("size readout")));
        let text = painter.layout_no_wrap(label, FontId::proportional(14.), Color32::WHITE);
        let size = text.size() + vec2(14., 8.);
        let x = if handle.rect.right() + size.x + 5. <= area.right() {
            handle.rect.right() + 5.
        } else {
            handle.rect.left() - size.x - 5.
        };
        let rect = Rect::from_min_size(pos2(x, handle.rect.center().y - size.y / 2.), size);
        painter.rect_filled(rect, 6., INK);
        painter.galley(rect.min + vec2(7., 4.), text, Color32::WHITE);
    }

    fn style_palette(&mut self, parent: &Ui, area: Rect) {
        let ctx = parent.ctx();
        let tool = self.palette_tool();
        let color = self
            .editing
            .map_or_else(|| self.ink(tool), |i| self.page().marks[i].color);
        let size = self.note_size();
        let handle = Area::new(Id::new("floating ink"))
            .sense(Sense::click_and_drag())
            .constrain_to(area.shrink(4.))
            .default_pos(pos2(area.right() - 57., area.top() + 30.))
            .default_size(Vec2::splat(32.))
            .show(ctx, |ui| {
                let (_, rect) = ui.allocate_space(Vec2::splat(32.));
                if tool == Text {
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        "A",
                        FontId::proportional(28.),
                        rgb(color),
                    );
                } else {
                    ui.painter().circle_filled(rect.center(), 11., rgb(color));
                }
            })
            .response
            .on_hover_cursor(CursorIcon::PointingHand);
        self.show_size_hint(ctx, area, &handle, tool);
        let popup_id = handle.id.with("style options");
        if handle.clicked() {
            ctx.memory_mut(|m| m.toggle_popup(popup_id));
        }
        if handle.drag_started() && ctx.memory(|m| m.is_popup_open(popup_id)) {
            ctx.memory_mut(|m| m.close_popup());
        }
        let direction = if handle.rect.center().y > area.center().y {
            AboveOrBelow::Above
        } else {
            AboveOrBelow::Below
        };
        popup::popup_above_or_below_widget(
            parent,
            popup_id,
            &handle,
            direction,
            popup::PopupCloseBehavior::CloseOnClickOutside,
            |ui| {
                ui.set_width(208.);
                ui.spacing_mut().item_spacing.x = 4.;
                ui.label(format!("{tool:?} color"));
                ui.horizontal(|ui| {
                    for (i, c) in COLORS.iter().enumerate() {
                        let (r, res) = ui.allocate_exact_size(Vec2::splat(25.), Sense::click());
                        if res
                            .on_hover_text(
                                [
                                    "Midnight", "Blue", "Red", "Teal", "Purple", "Orange", "Yellow",
                                ][i],
                            )
                            .clicked()
                        {
                            self.apply_color(tool, *c);
                            if tool != Text {
                                ui.memory_mut(|m| m.close_popup());
                            }
                        }
                        if color == *c {
                            ui.painter()
                                .circle_stroke(r.center(), 11., Stroke::new(1.5_f32, INK));
                        }
                        ui.painter().circle_filled(r.center(), 8., rgb(*c));
                    }
                });
                if matches!(tool, Pen | Line) {
                    ui.label("Pen and line width");
                    ui.add(Slider::new(&mut self.width, 1.0..=9.));
                } else if tool == Highlight {
                    ui.label("Highlighter width");
                    ui.add(Slider::new(&mut self.marker_width, 1.0..=60.));
                }
                if tool == Text {
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui.button("−").clicked() {
                            self.apply_size(size - 1.);
                        }
                        ui.strong(format!("{} pt", (size * 100.).round() / 100.));
                        if ui.button("+").clicked() {
                            self.apply_size(size + 1.);
                        }
                    });
                    for row in
                        [6, 8, 10, 12, 14, 15, 16, 18, 20, 24, 28, 32, 36, 48, 72, 96].chunks(4)
                    {
                        ui.horizontal(|ui| {
                            for &pt in row {
                                if ui
                                    .add_sized([48., 26.], Button::new(pt.to_string()))
                                    .clicked()
                                {
                                    self.apply_size(pt as f32);
                                }
                            }
                        });
                    }
                }
            },
        );
    }
    pub(super) fn canvas(&mut self, ui: &mut Ui, enabled: bool) {
        let ctx = ui.ctx().clone();
        let area = ui.max_rect();
        if enabled {
            self.style_palette(ui, area);
        }
        let size = Vec2::from(self.page().size);
        let base = ((area.width() - 52.) / size.x).clamp(0.01, 1.);
        let anchor = pos2(area.center().x, area.top() + 22.);
        let hover = ctx
            .input(|i| i.pointer.hover_pos())
            .filter(|p| area.contains(*p) && ctx.layer_id_at(*p) == Some(ui.layer_id()));
        if enabled
            && self.drag.is_none()
            && let Some(p) = hover
        {
            let z = ctx.input(|i| i.zoom_delta());
            let old = self.zoom;
            self.zoom = (old * z).clamp(0.3, 5.);
            self.pan += (p - anchor - self.pan) * (1. - self.zoom / old);
            self.pan += ctx.input(|i| i.smooth_scroll_delta);
        }
        let scale = base * self.zoom;
        let bound = (size.x * scale - area.width()).max(0.) / 2. + area.width() * 0.35;
        self.pan.x = self.pan.x.clamp(-bound, bound);
        self.pan.y = self
            .pan
            .y
            .clamp((area.height() - size.y * scale - 44.).min(0.), 0.);
        let view = View {
            origin: anchor + self.pan - vec2(size.x * scale / 2., 0.),
            scale,
        };
        let paper = Rect::from_min_size(view.origin, size * scale);
        let painter = ui.painter().with_clip_rect(area);
        painter.rect_filled(
            paper.translate(vec2(1., 3.)).expand(1.),
            2.,
            Color32::from_black_alpha(22),
        );
        painter.rect_filled(paper, 0., Color32::WHITE);
        let painter = painter.with_clip_rect(paper.intersect(area));
        if self.cached != Some(self.index) {
            self.cached = Some(self.index);
            self.texture = None;
            if self.page().background.is_some() {
                match self
                    .book
                    .raster(self.page(), 2f32.min(3000. / size.max_elem()))
                {
                    Ok(img) => {
                        let image = ColorImage::from_rgb(
                            [img.width() as usize, img.height() as usize],
                            &img,
                        );
                        self.texture =
                            Some(ctx.load_texture("page", image, TextureOptions::LINEAR));
                    }
                    Err(e) => self.message = format!("PDF rendering failed: {e}"),
                }
            }
        }
        if let Some(tex) = &self.texture {
            painter.image(
                tex.id(),
                paper,
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color32::WHITE,
            );
        }
        // A press outside the note starts the next gesture immediately.
        if enabled && let Some(i) = self.editing {
            let note = self.page().marks[i].bounds().expand(3.);
            if ctx.input(|input|input.events.clone()).iter().any(|e| matches!(e,
                Event::PointerButton{pos,button,pressed:true,..}
                if area.contains(*pos) && ctx.layer_id_at(*pos)==Some(ui.layer_id()) && (*button!=PointerButton::Primary || !note.contains(view.page(*pos)))
            )) {
                self.finish();
            }
        }
        if enabled && self.editing.is_none() {
            self.input(&ctx, view, paper.intersect(area), hover)
        }
        for (i, m) in self.page().marks.iter().enumerate() {
            if self.editing == Some(i) {
                continue;
            }
            let c = rgb(m.color);
            let w = m.width * scale;
            let p = view.screen(m.points[0]);
            if m.tool == Text {
                painter.text(p, Align2::LEFT_TOP, &m.text, FontId::proportional(w), c);
            } else {
                let c = if m.tool == Highlight {
                    c.gamma_multiply(0.38)
                } else {
                    c
                };
                if m.points.len() == 1 {
                    painter.circle_filled(p, w / 2., c);
                } else {
                    painter.add(Shape::line(
                        m.points.iter().map(|p| view.screen(*p)).collect(),
                        Stroke::new(w, c),
                    ));
                }
            }
            if self.selected.contains(&i) {
                let r = m.bounds();
                painter.rect_stroke(
                    Rect::from_min_max(view.screen(r.min.into()), view.screen(r.max.into()))
                        .expand(4.),
                    2.,
                    Stroke::new(1.5_f32, TEAL),
                    StrokeKind::Outside,
                );
            }
        }
        if let Some(d) = &self.drag
            && d.box_select
        {
            let r = Rect::from_two_pos(view.screen(d.start.into()), view.screen(d.last.into()));
            painter.rect_filled(r, 0., TEAL.gamma_multiply(0.12));
            painter.rect_stroke(r, 0., Stroke::new(1_f32, TEAL), StrokeKind::Inside);
        }
        if let Some(i) = self.editing {
            let m = &mut self.marks()[i];
            let p = view.screen(m.points[0]);
            let mut editor =
                ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(p, vec2(350., 40.))));
            editor.set_clip_rect(area);
            let output = TextEdit::multiline(&mut m.text)
                .font(FontId::proportional(m.width * scale))
                .text_color(rgb(m.color))
                .frame(false)
                .margin(Margin::ZERO)
                .desired_rows(1)
                .desired_width(f32::INFINITY)
                .hint_text("Type here…")
                .show(&mut editor);
            m.extent = (output.galley.size() / scale).into();
            if output.response.changed() {
                self.recovery.pending = true;
            }
            // Formatting controls must not commit the note or interrupt typing.
            if enabled && (self.focus || !output.response.has_focus()) {
                output.response.request_focus();
                self.focus = false;
            }
        }
    }

    fn eraser_press(&mut self, ctx: &Context, button: PointerButton, p: Pos2, tol: f32) {
        self.finish();
        let Some(target) = self.page().marks.iter().rposition(|m| m.hit(p, tol)) else {
            self.start(Erase, button, p, tol, false);
            return;
        };
        // Defer deletion until a quick release or drag resolves the gesture.
        self.selected.clear();
        self.begin();
        self.drag = Some(Drag {
            gesture: Gesture::EraserHold {
                deadline: ctx.input(|i| i.time) + 0.4,
                target,
            },
            button,
            tool: Erase,
            start: p,
            last: p,
            box_select: false,
        });
    }

    fn check_eraser_hold(&mut self, ctx: &Context) {
        let Some(d) = &mut self.drag else { return };
        if let Gesture::EraserHold { deadline, target } = d.gesture {
            let remaining = deadline - ctx.input(|i| i.time);
            if remaining > 0. {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(remaining));
                return;
            }
            d.gesture = Gesture::TemporaryMove;
            d.tool = Select;
            self.selected.clear();
            self.selected.push(target);
        }
        if d.gesture == Gesture::TemporaryMove {
            ctx.set_cursor_icon(CursorIcon::Grabbing);
        }
    }

    fn pointer_motion(&mut self, p: Pos2, tol: f32, snap: bool, released: bool) {
        let Some(d) = &mut self.drag else { return };
        if matches!(d.gesture, Gesture::EraserHold { .. }) {
            // Allow four screen points of jitter independent of page zoom.
            if !released && d.start.distance(p) <= tol * (4. / 6.) {
                return;
            }
            d.gesture = Gesture::Direct;
            let start = d.start;
            self.marks().retain(|m| !m.hit(start, tol));
        }
        self.motion(p, tol, snap);
    }

    // Change only this stroke's geometry. Keep its pen color, width and undo snapshot.
    fn straighten_pen(&mut self) {
        if let Some(d) = self.drag.as_mut()
            && d.tool == Pen
        {
            d.tool = Line;
            let last = d.last;
            let mark = self.marks().last_mut().expect("active pen stroke");
            mark.tool = Line;
            if mark.points.len() > 1 {
                mark.extend(last, false);
            }
        }
    }

    fn input(&mut self, ctx: &Context, v: View, paper: Rect, hover: Option<Pos2>) {
        let tool = held(ctx).unwrap_or(self.bindings[0]);
        let tol = 6. / v.scale;
        if let Some(p) = hover.filter(|p| paper.contains(*p)) {
            ctx.set_cursor_icon(match tool {
                Text => CursorIcon::Text,
                Pan => CursorIcon::Grab,
                Select => CursorIcon::Move,
                _ => CursorIcon::Crosshair,
            });
            if self.drag.is_none()
                && ctx.input(|i| i.key_pressed(Key::T) && !i.modifiers.command && !i.modifiers.alt)
            {
                self.start(Text, PointerButton::Primary, v.page(p), tol, false);
                return;
            }
        }
        self.check_eraser_hold(ctx);
        if ctx.input(|i| i.modifiers.ctrl) {
            self.straighten_pen();
        }
        for ev in ctx.input(|i| i.events.clone()) {
            match ev {
                Event::PointerButton {
                    pos,
                    button,
                    pressed: true,
                    modifiers,
                } if self.drag.is_none()
                    && paper.contains(pos)
                    && ctx
                        .layer_id_at(pos)
                        .is_none_or(|layer| layer.order == Order::Background) =>
                {
                    let t = if button == PointerButton::Primary {
                        tool
                    } else {
                        self.bindings[button as usize]
                    };
                    if t == Erase && self.bindings[button as usize] == Erase {
                        self.eraser_press(ctx, button, v.page(pos), tol);
                        self.check_eraser_hold(ctx);
                    } else {
                        self.start(t, button, v.page(pos), tol, modifiers.shift);
                        if modifiers.ctrl {
                            self.straighten_pen();
                        }
                    }
                    if self.editing.is_some() {
                        break;
                    }
                }
                Event::PointerMoved(p) => {
                    if let Some(d) = &self.drag {
                        if d.tool == Pan {
                            self.pan += (v
                                .page(ctx.input(|i| i.pointer.latest_pos()).unwrap_or(p))
                                - d.last)
                                * v.scale;
                            ctx.request_repaint();
                            break;
                        } else {
                            self.pointer_motion(
                                v.page(paper.clamp(p)),
                                tol,
                                ctx.input(|i| i.modifiers.shift),
                                false,
                            )
                        }
                    }
                }
                Event::PointerButton {
                    pos,
                    button,
                    pressed: false,
                    modifiers,
                } if self.drag.as_ref().is_some_and(|d| d.button == button) => {
                    self.pointer_motion(v.page(paper.clamp(pos)), tol, modifiers.shift, true);
                    self.finish();
                }
                Event::WindowFocused(false) => self.finish(),
                _ => {}
            }
        }
        if self
            .drag
            .as_ref()
            .is_some_and(|d| !ctx.input(|i| i.pointer.button_down(d.button)))
        {
            self.finish()
        }
    }
}
impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &Context, raw: &mut RawInput) {
        if !self.updates.visible {
            self.palette_wheel(ctx, raw);
        }
    }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.closing {
            self.finish();
            if self.dirty {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.settings = false;
                self.confirm = Some(Action::Close)
            }
        }
        let active = self.confirm.is_none() && !self.settings && !self.updates.visible;
        if active {
            self.keys(ctx)
        }
        self.bars(ctx);
        CentralPanel::default()
            .frame(Frame::new().fill(Color32::from_rgb(227, 234, 239)))
            .show(ctx, |ui| {
                self.canvas(ui, active && self.confirm.is_none() && !self.settings);
            });
        self.dialogs(ctx);
        if !self.closing && self.confirm.is_none() && !self.settings {
            let idle = self.drag.is_none() && self.editing.is_none();
            if self.updates.poll(ctx, idle, self.dirty) {
                self.request(Action::Close, ctx);
            }
        }
        if !self.closing {
            if self.drag.as_ref().is_some_and(|d| {
                d.tool != Pan && !d.box_select && !matches!(d.gesture, Gesture::EraserHold { .. })
            }) {
                self.recovery.pending = true;
            }
            self.autosave(ctx, std::time::Instant::now());
        }
    }
}

#[cfg(test)]
#[test]
fn text_style_round_trip() {
    let mut app = App::default();
    let point = pos2(50., 60.);
    app.start(Text, PointerButton::Secondary, point, 4., false);
    app.marks()[0].text = "Size".into();
    app.finish();
    let old = app.page().marks[0].clone();
    app.start(Text, PointerButton::Secondary, point, 4., false);
    app.apply_size(24.);
    app.apply_color(Text, COLORS[2]);
    app.finish();
    app.history(false);
    assert_eq!(app.page().marks[0], old);
    app.history(true);
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("styled.xoj");
    xoj::save(&app.book, &path).unwrap();
    let book = xoj::open(&path).unwrap();
    let saved = &book.pages[0].marks[0];
    assert_eq!(saved.width * xoj::PT, 24.);
    assert_eq!(saved.color, COLORS[2]);
    assert!(book.export().unwrap().starts_with(b"%PDF"));
}

#[cfg(test)]
#[test]
fn ctrl_pen_is_straight_until_release() {
    let ctx = Context::default();
    let mut app = App {
        bindings: DEFAULTS,
        pen_color: COLORS[2],
        line_color: COLORS[1],
        ..App::default()
    };
    let frame = |app: &mut App, modifiers, events| {
        let _ = ctx.run(
            RawInput {
                modifiers,
                events,
                ..Default::default()
            },
            |ctx| {
                app.input(
                    ctx,
                    View {
                        origin: Pos2::ZERO,
                        scale: 1.,
                    },
                    Rect::EVERYTHING,
                    None,
                );
            },
        );
    };
    let down = |modifiers| Event::PointerButton {
        pos: pos2(10., 10.),
        button: PointerButton::Primary,
        pressed: true,
        modifiers,
    };
    let up = Event::PointerButton {
        pos: pos2(110., 60.),
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    };
    let bend = Event::PointerMoved(pos2(45., 120.));
    frame(
        &mut app,
        Modifiers::CTRL,
        vec![
            down(Modifiers::CTRL),
            bend.clone(),
            Event::PointerMoved(pos2(80., 45.)),
        ],
    );
    assert_eq!(app.page().marks[0].points, vec![[10., 10.], [80., 45.]]);
    frame(&mut app, Modifiers::NONE, vec![up.clone()]);
    let mark = &app.page().marks[0];
    assert_eq!(mark.points, vec![[10., 10.], [110., 60.]]);
    assert_eq!(mark.color, COLORS[2]);
    assert_eq!(mark.tool, Line);
    assert!(app.drag.is_none());
    assert_eq!(app.bindings[0], Pen);
    frame(
        &mut app,
        Modifiers::NONE,
        vec![down(Modifiers::NONE), bend.clone(), up.clone()],
    );
    assert_eq!(app.page().marks[1].points.len(), 3);
    frame(&mut app, Modifiers::NONE, vec![down(Modifiers::NONE), bend]);
    frame(&mut app, Modifiers::CTRL, vec![up]);
    assert_eq!(app.page().marks[2].points.len(), 2);
    app.history(false);
    assert_eq!(app.page().marks.len(), 2);
}

#[cfg(test)]
#[test]
fn compact_toolbar_and_focus() {
    for width in [840., 1180.] {
        let mut app = App::default();
        let ctx = Context::default();
        ctx.style_mut(|s| s.spacing.button_padding = vec2(9., 6.));
        let frame = |app: &mut App, events: Vec<Event>| {
            let mut raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 850.))),
                events,
                ..Default::default()
            };
            app.palette_wheel(&ctx, &mut raw);
            ctx.run(raw, |ctx| {
                app.keys(ctx);
                app.bars(ctx);
                let height = ctx.available_rect().height();
                if app.focus_mode {
                    assert_eq!(height, 850.);
                } else {
                    assert!(height >= 810.);
                }
                CentralPanel::default().show(ctx, |ui| app.canvas(ui, true));
            })
        };
        let output = frame(&mut app, vec![]);
        let label = |name: &str| {
            output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Text(t) if t.galley.text() == name => Some(t.visual_bounding_rect()),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("Missing {name}"))
        };
        assert!(label("Redo").right() < label("<").left());
        assert!(label("Focus").right() <= width);
        for tool in TOOLS {
            label(&format!("{tool:?}"));
        }
        let click = |app: &mut App, pos: Pos2| {
            frame(app, vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(
                    app,
                    vec![Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    }],
                );
            }
        };
        click(&mut app, label("Line").center());
        assert_eq!(app.bindings[0], Line);
        let palette = frame(&mut app, vec![]);
        let dot = palette
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Circle(c) if c.radius == 11. => Some(c.center),
                _ => None,
            })
            .unwrap();
        let wheel = |dy, modifiers| Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            delta: vec2(0., dy),
            modifiers,
        };
        frame(
            &mut app,
            vec![Event::PointerMoved(dot), wheel(1., Modifiers::NONE)],
        );
        assert_eq!(app.width, 2.5);
        let has_label = |out: &FullOutput, value: &str| {
            out.shapes
                .iter()
                .any(|s| matches!(&s.shape,Shape::Text(t) if t.galley.text()==value))
        };
        let hint = frame(&mut app, vec![wheel(1., Modifiers::CTRL)]);
        assert!(has_label(&hint, "3.0"));
        for _ in 0..75 {
            frame(&mut app, vec![]);
        }
        assert!(!has_label(&frame(&mut app, vec![]), "3.0"));
        assert_eq!(app.width, 3.);
        assert_eq!(app.ink(Line), COLORS[1]);
        app.bindings[0] = Highlight;
        frame(&mut app, vec![wheel(-1., Modifiers::CTRL)]);
        assert_eq!(app.marker_width, 17.);
        assert_eq!(app.width, 3.);
        app.bindings[0] = Line;
        frame(&mut app, vec![Event::PointerMoved(pos2(400., 400.))]);
        assert_eq!(app.zoom, 1.);
        let mut page_input = RawInput {
            events: vec![wheel(1., Modifiers::NONE), wheel(-1., Modifiers::CTRL)],
            ..Default::default()
        };
        app.palette_wheel(&ctx, &mut page_input);
        assert_eq!(page_input.events.len(), 2);
        click(&mut app, dot);
        for _ in 0..12 {
            frame(&mut app, vec![]);
        }
        let open = frame(&mut app, vec![]);
        let popup = open
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Circle(c) if c.fill == rgb(COLORS[2]) => Some(c.center),
                _ => None,
            })
            .expect("red swatch");
        assert_eq!(ctx.layer_id_at(popup).unwrap().order, Order::Foreground);
        click(&mut app, popup);
        assert_eq!(app.ink(Line), COLORS[2]);
        assert_ne!(app.ink(Pen), COLORS[2]);
        let grip = dot;
        let moved = grip + vec2(-150., 100.);
        let press = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(&mut app, vec![Event::PointerMoved(grip)]);
        frame(&mut app, vec![press(grip, true)]);
        frame(&mut app, vec![Event::PointerMoved(moved)]);
        frame(&mut app, vec![press(moved, false)]);
        assert_eq!(ctx.layer_id_at(moved).unwrap().order, Order::Middle);
        assert!(app.page().marks.is_empty());
        app.start(Text, PointerButton::Secondary, pos2(100., 100.), 4., false);
        frame(&mut app, vec![]);
        frame(&mut app, vec![Event::Text("Test".into())]);
        let controls = frame(&mut app, vec![]);
        let a = controls
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text() == "A" => Some(t.visual_bounding_rect().center()),
                _ => None,
            })
            .unwrap();
        assert!(
            !controls
                .shapes
                .iter()
                .any(|s| matches!(&s.shape,Shape::Text(t) if t.galley.text()=="+"))
        );
        frame(
            &mut app,
            vec![Event::PointerMoved(a), wheel(-1., Modifiers::NONE)],
        );
        assert_eq!(app.page().marks[0].color, COLORS[6]);
        assert_eq!(app.note_size(), 15.);
        let hint = frame(&mut app, vec![wheel(-1., Modifiers::CTRL)]);
        assert!(has_label(&hint, "14 pt"));
        assert_eq!(app.note_size(), 14.);
        frame(&mut app, vec![wheel(1., Modifiers::CTRL)]);
        assert_eq!(app.note_size(), 15.);
        assert_eq!(app.page().marks[0].color, COLORS[6]);
        assert_eq!(app.zoom, 1.);
        click(&mut app, a);
        for _ in 0..12 {
            frame(&mut app, vec![]);
        }
        let controls = frame(&mut app, vec![]);
        let plus = controls
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text() == "+" => Some(t.visual_bounding_rect().center()),
                _ => None,
            })
            .expect("font size control");
        click(&mut app, plus);
        assert_eq!(app.editing, Some(0));
        assert_eq!(app.page().marks[0].width * xoj::PT, 16.);
        frame(&mut app, vec![Event::Text("!".into())]);
        assert_eq!(app.page().marks[0].text, "Test!");
        app.finish();
        let key = |key| {
            vec![Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]
        };
        frame(&mut app, key(Key::F11));
        assert!(app.focus_mode);
        frame(&mut app, key(Key::Escape));
        assert!(!app.focus_mode);
    }
}

#[cfg(test)]
#[test]
fn configured_eraser_hold_moves_only_the_top_mark() {
    use PointerButton::*;
    fn line(app: &mut App) {
        app.start(Line, Primary, pos2(30., 60.), 5., false);
        app.motion(pos2(130., 60.), 5., false);
        app.finish();
    }
    for button in [Primary, Secondary, Middle, Extra1, Extra2] {
        let mut app = App {
            bindings: DEFAULTS,
            ..App::default()
        };
        app.bindings.swap(Middle as usize, button as usize);
        let bindings = app.bindings;
        line(&mut app);
        line(&mut app);
        let ctx = Context::default();
        let frame = |app: &mut App, time, events| {
            let _ = ctx.run(
                RawInput {
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    app.input(
                        ctx,
                        View {
                            scale: 1.,
                            origin: Pos2::ZERO,
                        },
                        Rect::EVERYTHING,
                        None,
                    );
                },
            );
        };
        let press = |pressed, x| Event::PointerButton {
            button,
            pressed,
            pos: pos2(x, 60.),
            modifiers: Modifiers::NONE,
        };
        frame(&mut app, 0., vec![press(true, 80.)]);
        frame(&mut app, 0.39, vec![Event::PointerMoved(pos2(82., 60.))]);
        assert!(app.selected.is_empty());
        assert_eq!(app.page().marks.len(), 2);
        frame(&mut app, 0.41, vec![]);
        assert_eq!(app.selected, vec![1]);
        frame(
            &mut app,
            0.5,
            vec![Event::PointerMoved(pos2(150., 60.)), press(false, 160.)],
        );
        assert_eq!(app.page().marks[0].points[0], [30., 60.]);
        assert_eq!(app.page().marks[1].points[0], [110., 60.]);
        assert!(app.selected.is_empty());
        assert_eq!(app.bindings, bindings);
        app.history(false);
        assert_eq!(app.page().marks[1].points[0], [30., 60.]);
        frame(
            &mut app,
            1.,
            vec![press(true, 80.), Event::WindowFocused(false)],
        );
        assert_eq!(app.page().marks.len(), 2);
        frame(
            &mut app,
            2.,
            vec![press(true, 80.), Event::PointerMoved(pos2(200., 60.))],
        );
        assert!(app.page().marks.is_empty());
        frame(&mut app, 2.6, vec![press(false, 200.)]);
        app.history(false);
        frame(&mut app, 3., vec![press(true, 80.), press(false, 80.)]);
        assert!(app.page().marks.is_empty());
    }
}
