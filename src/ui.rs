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
        TopBottomPanel::top("menu")
            .frame(
                Frame::new()
                    .fill(Color32::WHITE)
                    .inner_margin(Margin::symmetric(14, 9)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("SXournal").size(22.).strong().color(TEAL));
                    ui.separator();
                    if ui.button("New").clicked() {
                        self.request(Action::New, ctx)
                    }
                    if ui
                        .button("Open")
                        .on_hover_text("PDF, .xoj or .sxournal   Ctrl+O")
                        .clicked()
                    {
                        self.request(Action::Open, ctx)
                    }
                    if ui
                        .button("Save")
                        .on_hover_text("Ctrl+S   ·   Save as  Ctrl+Shift+S")
                        .clicked()
                    {
                        self.save(false);
                    }
                    if ui
                        .button("Export PDF")
                        .on_hover_text("Save flattened pages for sharing")
                        .clicked()
                    {
                        self.export_pdf()
                    }
                    ui.separator();
                    if ui
                        .add_enabled(!self.undo.is_empty(), Button::new("Undo"))
                        .clicked()
                    {
                        self.history(false)
                    }
                    if ui
                        .add_enabled(!self.redo.is_empty(), Button::new("Redo"))
                        .clicked()
                    {
                        self.history(true)
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Controls").clicked() {
                            self.finish();
                            self.settings = true;
                        }
                        ui.add(Label::new(RichText::new(title).color(INK)).truncate());
                    });
                });
                ui.add_space(6.);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.;
                    for t in TOOLS {
                        if choice(ui, &format!("{t:?}"), self.bindings[0] == t) {
                            self.finish();
                            self.bindings[0] = t;
                            self.selected.clear();
                        }
                    }
                    ui.separator();
                    let index = if self.bindings[0] == Highlight {
                        &mut self.marker
                    } else {
                        &mut self.color
                    };
                    for (i, c) in COLORS.iter().enumerate() {
                        let (r, res) = ui.allocate_exact_size(Vec2::splat(21.), Sense::click());
                        if res.clicked() {
                            *index = i
                        }
                        if i == *index {
                            ui.painter()
                                .circle_stroke(r.center(), 10., Stroke::new(1.5_f32, INK));
                        }
                        ui.painter().circle_filled(r.center(), 7.4, rgb(*c));
                    }
                    ui.separator();
                    ui.spacing_mut().slider_width = 66.;
                    ui.add(Slider::new(&mut self.width, 1.0..=9.).show_value(false))
                        .on_hover_text("Pen and line width");
                    let (r, _) = ui.allocate_exact_size(vec2(24., 20.), Sense::hover());
                    ui.painter().line_segment(
                        [r.left_center(), r.right_center()],
                        Stroke::new(self.width, rgb(COLORS[self.color])),
                    );
                });
            });
        TopBottomPanel::bottom("nav").frame(Frame::new().fill(Color32::WHITE).inner_margin(Margin::symmetric(12,7))).show(ctx,|ui|{
 ui.horizontal(|ui|{
 if ui.add_enabled(self.index>0,Button::new("<")).clicked(){self.goto(self.index-1)}
 ui.strong(format!("{} / {}",self.index+1,self.book.pages.len()));
 if ui.add_enabled(self.index+1<self.book.pages.len(),Button::new(">")).clicked(){self.goto(self.index+1)}
 if ui.button("+ Page").clicked(){self.book.pages.push(Page::default());self.goto(self.book.pages.len()-1);self.dirty=true;self.recovery.pending=true;self.message.clear();}
 ui.separator();
 if ui.button("−").clicked(){self.zoom=(self.zoom/1.2).max(0.3)}
 if ui.button(format!("{:.0}%",self.zoom*100.)).on_hover_text("Reset view").clicked(){self.zoom=1.;self.pan=Vec2::ZERO;}
 if ui.button("+").clicked(){self.zoom=(self.zoom*1.2).min(5.)}
 ui.separator();
 let msg=if !self.recovery.error.is_empty(){self.recovery.error.clone()}else if !self.message.is_empty(){self.message.clone()}else if self.editing.is_some(){"Esc to finish typing   •   Enter for new line".into()}else{
 format!("Right: {:?}    Middle: {:?}    T: Text    Space: Pan    Ctrl+wheel: Zoom",self.bindings[1],self.bindings[2])};
 ui.add(Label::new(RichText::new(&msg).color(TEAL)).truncate()).on_hover_text(msg);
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
        if ctx.input(|i| i.modifiers.command) {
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
    pub(super) fn canvas(&mut self, ui: &mut Ui, enabled: bool) {
        let ctx = ui.ctx().clone();
        let area = ui.max_rect();
        let size = Vec2::from(self.page().size);
        let base = ((area.width() - 52.) / size.x).clamp(0.01, 1.);
        let anchor = pos2(area.center().x, area.top() + 22.);
        let hover = ctx
            .input(|i| i.pointer.hover_pos())
            .filter(|p| area.contains(*p));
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
            if ctx.input(|input| input.events.iter().any(|e| matches!(e,
                Event::PointerButton{pos,button,pressed:true,..}
                if area.contains(*pos) && (*button!=PointerButton::Primary || !note.contains(view.page(*pos)))
            ))) {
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
            if self.focus {
                output.response.request_focus();
                self.focus = false;
            } else if output.response.lost_focus() || output.response.clicked_elsewhere() {
                self.finish();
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
            if ctx.input(|i| i.key_pressed(Key::T) && !i.modifiers.command && !i.modifiers.alt) {
                self.start(Text, PointerButton::Primary, v.page(p), tol, false);
                return;
            }
        }
        for ev in ctx.input(|i| i.events.clone()) {
            match ev {
                Event::PointerButton {
                    pos,
                    button,
                    pressed: true,
                    modifiers,
                } if self.drag.is_none() && paper.contains(pos) => {
                    let t = if button == PointerButton::Primary {
                        tool
                    } else {
                        self.bindings[button as usize]
                    };
                    self.start(t, button, v.page(pos), tol, modifiers.shift);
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
                            self.motion(
                                v.page(paper.clamp(p)),
                                tol,
                                ctx.input(|i| i.modifiers.shift),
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
                    self.motion(v.page(paper.clamp(pos)), tol, modifiers.shift);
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
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.closing {
            self.finish();
            if self.dirty {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.settings = false;
                self.confirm = Some(Action::Close)
            }
        }
        let active = self.confirm.is_none() && !self.settings;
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
        if !self.closing {
            if self
                .drag
                .as_ref()
                .is_some_and(|d| d.tool != Pan && !d.box_select)
            {
                self.recovery.pending = true;
            }
            self.autosave(ctx, std::time::Instant::now());
        }
    }
}
