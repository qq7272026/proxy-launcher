use super::*;

fn workspace_frame() -> egui::Frame {
    egui::Frame::central_panel(&egui::Style::default())
        .fill(egui::Color32::from_rgb(247, 249, 252))
        .inner_margin(egui::Margin::symmetric(28, 12))
}

fn app_brand_image() -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied(
        [icon_data::ICON_SIZE as usize, icon_data::ICON_SIZE as usize],
        &icon_data::ICON_RGBA,
    )
}

/// 启动器统一视觉样式，避免在每个控件里重复设置间距与字体。
fn configure_style(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::light();
    style.visuals.panel_fill = egui::Color32::from_rgb(247, 249, 252);
    style.visuals.window_fill = egui::Color32::WHITE;
    style.visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, BORDER);
    style.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(7);
    style.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(7);
    style.visuals.selection.bg_fill = ACCENT.gamma_multiply(0.13);
    style.visuals.selection.stroke = egui::Stroke::new(1.0_f32, ACCENT);
    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.button_padding = egui::vec2(13.0, 7.0);
    ctx.set_style(style);
}

fn label(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>) {
    ui.add(egui::Label::new(text.into()).selectable(false));
}

impl LauncherApp {
    fn sync_icons(&mut self) {
        if self.icon_paths.len() != self.cfg.apps.len()
            || self
                .icon_paths
                .iter()
                .zip(&self.cfg.apps)
                .any(|(a, b)| a != &b.path)
        {
            self.icon_paths = self.cfg.apps.iter().map(|app| app.path.clone()).collect();
            self.icons.clear();
        }
    }

    /// 删除后立即取消同帧操作，避免后续条目被误当作原目标。
    fn remove_app(&mut self, ctx: &egui::Context, index: usize) {
        self.cfg.apps.remove(index);
        self.status.remove(index);
        self.focus_app = None;
        self.pending_launch = None;
        self.pending_discover = None;
        ctx.data_mut(|data| {
            data.remove::<egui::containers::collapsing_header::CollapsingState>(egui::Id::new((
                "app_advanced",
                index,
            )));
        });
        self.sync_icons();
        self.dirty = true;
    }

    fn nav_button(&self, ui: &mut egui::Ui, page: Page, text: &str) -> egui::Response {
        let selected = self.page == page;
        ui.add(
            egui::Button::new(
                egui::RichText::new(text)
                    .size(14.0)
                    .strong()
                    .color(if selected { ACCENT } else { MUTED }),
            )
            .fill(if selected {
                ACCENT.gamma_multiply(0.11)
            } else {
                egui::Color32::TRANSPARENT
            })
            .stroke(egui::Stroke::NONE)
            .min_size(egui::vec2(96.0, 36.0)),
        )
    }

    fn header(&mut self, ctx: &egui::Context) {
        let brand = if let Some(texture) =
            ctx.data(|d| d.get_temp::<egui::TextureHandle>(egui::Id::new("app-brand")))
        {
            texture
        } else {
            let texture =
                ctx.load_texture("app-brand", app_brand_image(), egui::TextureOptions::LINEAR);
            ctx.data_mut(|d| d.insert_temp(egui::Id::new("app-brand"), texture.clone()));
            texture
        };
        egui::TopBottomPanel::top("header")
            .frame(
                egui::Frame::new()
                    .fill(egui::Color32::WHITE)
                    .inner_margin(egui::Margin::symmetric(28, 16))
                    .stroke(egui::Stroke::new(1.0_f32, BORDER)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Image::new(egui::load::SizedTexture::from_handle(&brand))
                            .fit_to_exact_size(egui::vec2(38.0, 38.0)),
                    );
                    ui.vertical(|ui| {
                        ui.add_space(2.0);
                        ui.label(
                            egui::RichText::new("Proxy Launcher")
                                .size(21.0)
                                .strong()
                                .color(INK),
                        );
                        ui.label(
                            egui::RichText::new("你的专属应用工作台")
                                .size(11.0)
                                .color(MUTED),
                        );
                    });
                    ui.add_space(26.0);
                    if self.nav_button(ui, Page::QuickLaunch, "快速启动").clicked() {
                        self.page = Page::QuickLaunch;
                        self.focus_app = None;
                    }
                    if self.nav_button(ui, Page::Settings, "配置").clicked() {
                        self.page = Page::Settings;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new("v0.2.0").small().color(MUTED));
                        let (text, color) = if self.proxy_host_configured() {
                            ("代理已配置", egui::Color32::from_rgb(24, 145, 104))
                        } else {
                            ("待设置代理", egui::Color32::from_rgb(199, 130, 32))
                        };
                        ui.label(egui::RichText::new(format!("● {}", text)).color(color));
                    });
                });
            });
    }

    fn proxy_host_configured(&self) -> bool {
        !self.cfg.proxy_host.trim().is_empty() && self.cfg.proxy_port > 0
    }

    fn quick_launch(&mut self, ctx: &egui::Context) {
        self.sync_icons();
        egui::CentralPanel::default()
            .frame(workspace_frame())
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("快速启动")
                                .size(25.0)
                                .strong()
                                .color(INK),
                        );
                        ui.label(
                            egui::RichText::new("点击图标，即刻出发")
                                .size(13.0)
                                .color(MUTED),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("＋ 添加软件").clicked() {
                            self.add_app();
                            self.configure(self.cfg.apps.len() - 1);
                        }
                        let ready = self
                            .cfg
                            .apps
                            .iter()
                            .filter(|app| app_path_state(&app.path) == AppPathState::Ready)
                            .count();
                        ui.label(
                            egui::RichText::new(format!(
                                "{} / {} 已就绪",
                                ready,
                                self.cfg.apps.len()
                            ))
                            .color(MUTED),
                        );
                    });
                });
                ui.add_space(12.0);
                let card_width = 164.0;
                let spacing = 12.0;
                let columns = ((ui.available_width() + spacing) / (card_width + spacing))
                    .floor()
                    .max(1.0) as usize;
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .max_height((ui.available_height() - 60.0).max(100.0))
                    .show(ui, |ui| {
                        for row_start in (0..self.cfg.apps.len()).step_by(columns) {
                            ui.horizontal_top(|ui| {
                                for i in row_start..(row_start + columns).min(self.cfg.apps.len()) {
                                    self.app_card(ctx, ui, i, egui::vec2(card_width, 164.0));
                                    ui.add_space(spacing);
                                }
                            });
                            ui.add_space(spacing);
                        }
                    });
                if let Some(index) = self.focus_app.filter(|_| self.page == Page::QuickLaunch) {
                    let name = self
                        .cfg
                        .apps
                        .get(index)
                        .map(|app| app.name.clone())
                        .unwrap_or_default();
                    let reason = self
                        .cfg
                        .apps
                        .get(index)
                        .map(|app| match app_path_state(&app.path) {
                            AppPathState::Missing => "程序路径不存在",
                            AppPathState::Unsupported => "仅支持 exe / bat / cmd",
                            _ => "尚未配置",
                        })
                        .unwrap_or("请检查配置");
                    egui::Frame::new()
                        .fill(egui::Color32::from_rgb(255, 248, 232))
                        .stroke(egui::Stroke::new(
                            1.0_f32,
                            egui::Color32::from_rgb(237, 207, 142),
                        ))
                        .corner_radius(8)
                        .inner_margin(14)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "「{}」：{}，是否去配置？",
                                        name, reason
                                    ))
                                    .color(INK),
                                );
                                if ui.button("去配置 →").clicked() {
                                    self.configure(index);
                                }
                                if ui.small_button("知道了").clicked() {
                                    self.focus_app = None;
                                }
                            });
                        });
                }
            });
    }

    fn app_card(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, index: usize, size: egui::Vec2) {
        let app = self.cfg.apps[index].clone();
        let path_state = app_path_state(&app.path);
        let configured = path_state == AppPathState::Ready;
        let icon = self.icon(ctx, &app.path);
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
        let active = response.hovered();
        let painter = ui.painter();
        painter.rect(
            rect,
            12.0,
            if active {
                egui::Color32::WHITE
            } else {
                egui::Color32::from_rgb(252, 253, 255)
            },
            egui::Stroke::new(
                1.0_f32,
                if active {
                    ACCENT.gamma_multiply(0.45)
                } else {
                    BORDER
                },
            ),
            egui::StrokeKind::Inside,
        );
        if active {
            painter.rect_filled(
                egui::Rect::from_center_size(
                    rect.center_top() + egui::vec2(0.0, 1.0),
                    egui::vec2(64.0, 3.0),
                ),
                2.0,
                ACCENT,
            );
        }
        let icon_rect = egui::Rect::from_center_size(
            rect.center() - egui::vec2(0.0, 33.0),
            egui::vec2(58.0, 58.0),
        );
        if let Some(texture) = icon {
            painter.image(
                texture.id(),
                icon_rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        } else {
            painter.rect_filled(icon_rect, 15.0, ACCENT.gamma_multiply(0.11));
            painter.text(
                icon_rect.center(),
                egui::Align2::CENTER_CENTER,
                app.name.chars().next().unwrap_or('?'),
                egui::FontId::proportional(30.0),
                ACCENT,
            );
        }
        let text_width = (rect.width() - 22.0).max(0.0);
        let name_galley = painter.layout(
            app.name.clone(),
            egui::FontId::proportional(14.0),
            INK,
            text_width,
        );
        let name_pos = egui::pos2(
            rect.center().x - name_galley.size().x / 2.0,
            rect.top() + 102.0,
        );
        painter.galley(name_pos, name_galley, INK);
        painter.text(
            egui::pos2(rect.center().x, rect.bottom() - 25.0),
            egui::Align2::CENTER_CENTER,
            match path_state {
                AppPathState::Ready => "点击启动",
                AppPathState::Unconfigured => "尚未配置",
                AppPathState::Missing => "路径不存在",
                AppPathState::Unsupported => "文件类型不支持",
            },
            egui::FontId::proportional(11.0),
            if configured {
                MUTED
            } else {
                egui::Color32::from_rgb(188, 124, 36)
            },
        );
        if response.clicked() {
            if configured {
                self.pending_launch = Some(index);
            } else {
                self.focus_app = Some(index);
            }
        }
        response.clone().on_hover_text(if configured {
            format!("启动 {}", app.name)
        } else {
            format!("配置 {}", app.name)
        });
        if let Some((ok, message)) = self.status.get(index).and_then(|s| s.as_ref()) {
            let color = if *ok {
                egui::Color32::from_rgb(24, 145, 104)
            } else {
                egui::Color32::from_rgb(203, 65, 65)
            };
            response.on_hover_text(message);
            painter.circle_filled(rect.right_top() + egui::vec2(-12.0, 12.0), 4.0, color);
        }
    }

    fn add_app(&mut self) {
        self.cfg.apps.push(AppEntry {
            name: "新软件".into(),
            path: String::new(),
            args: String::new(),
            bypass: String::new(),
            chromium_args: true,
            profile_dir: String::new(),
            kill_existing: true,
            webview2_policy: false,
            terminal: false,
            mitm_dir: String::new(),
            mitm_port: default_mitm_port(),
            cdp_port: 0,
            zh_watch: false,
            python_path: String::new(),
            node_path: String::new(),
        });
        self.status.push(None);
        self.dirty = true;
    }

    fn settings(&mut self, ctx: &egui::Context) {
        self.sync_icons();
        egui::TopBottomPanel::bottom("log")
            .resizable(true)
            .default_height(125.0)
            .frame(
                egui::Frame::new()
                    .fill(egui::Color32::WHITE)
                    .inner_margin(egui::Margin::symmetric(28, 8)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("运行日志").strong().color(INK));
                    if ui.small_button("清空日志").clicked() {
                        self.log.clear();
                    }
                });
                egui::ScrollArea::vertical()
                    .stick_to_bottom(true)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for line in &self.log {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(line)
                                        .monospace()
                                        .size(11.0)
                                        .color(MUTED),
                                )
                                .selectable(true),
                            );
                        }
                    });
            });
        egui::CentralPanel::default()
            .frame(workspace_frame())
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("应用配置")
                                .size(25.0)
                                .strong()
                                .color(INK),
                        );
                        ui.label(egui::RichText::new("管理代理、启动参数和程序路径").color(MUTED));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("保存配置").clicked() {
                            self.persist_changes();
                            if self.save_error.is_none() {
                                self.push_log("配置已保存。");
                                self.config_error = None;
                            }
                        }
                        if ui.button("＋ 添加软件").clicked() {
                            self.add_app();
                        }
                        if ui.button("自动发现").clicked() {
                            self.discover_all();
                        }
                    });
                });
                if let Some(error) = self.config_error.clone() {
                    ui.colored_label(
                        egui::Color32::from_rgb(203, 65, 65),
                        format!(
                            "{}。原文件未被覆盖；检查配置或点击“保存配置”确认使用当前内容。",
                            error
                        ),
                    );
                }
                if let Some(error) = self.save_error.clone() {
                    ui.colored_label(
                        egui::Color32::from_rgb(203, 65, 65),
                        format!("保存失败：{}", error),
                    );
                }
                ui.add_space(8.0);
                egui::Frame::new()
                    .fill(egui::Color32::WHITE)
                    .stroke(egui::Stroke::new(1.0_f32, BORDER))
                    .corner_radius(10)
                    .inner_margin(16)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            label(ui, "代理地址");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.cfg.proxy_host)
                                    .desired_width(190.0)
                                    .hint_text("127.0.0.1"),
                            );
                            label(ui, "端口");
                            ui.add(egui::DragValue::new(&mut self.cfg.proxy_port).range(1..=65535));
                            if ui.button("测试代理").clicked() {
                                self.test_proxy();
                            }
                            if let Some((ok, msg)) = &self.proxy_check {
                                ui.colored_label(
                                    if *ok {
                                        egui::Color32::from_rgb(24, 145, 104)
                                    } else {
                                        egui::Color32::from_rgb(203, 65, 65)
                                    },
                                    msg,
                                );
                            }
                        });
                        ui.horizontal(|ui| {
                            label(ui, "不走代理");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.cfg.bypass)
                                    .desired_width(570.0)
                                    .hint_text("分号或逗号分隔"),
                            );
                        });
                    });
                ui.add_space(8.0);
                let mut to_remove = None;
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let mut clear_focus = false;
                        for i in 0..self.cfg.apps.len() {
                            let icon = {
                                let path = self.cfg.apps[i].path.clone();
                                self.icon(ctx, &path)
                            };
                            let focus = self.focus_app == Some(i);
                            let app = &mut self.cfg.apps[i];
                            let frame = egui::Frame::new()
                                .fill(egui::Color32::WHITE)
                                .stroke(egui::Stroke::new(1.0_f32, BORDER))
                                .corner_radius(10)
                                .inner_margin(16);
                            let frame = frame.show(ui, |ui| {
                                if focus {
                                    ui.ctx().data_mut(|_| {
                                        let id = egui::Id::new(("app_advanced", i));
                                    let mut state = egui::containers::collapsing_header::CollapsingState::load(ui.ctx(), id)
                                        .unwrap_or_else(|| egui::containers::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false));
                                    state.set_open(true);
                                    state.store(ui.ctx());
                                    });
                                }
                                ui.horizontal(|ui| {
                                    label(ui, egui::RichText::new(&app.name).size(16.0).strong());
                                    ui.add(
                                        egui::TextEdit::singleline(&mut app.name)
                                            .desired_width(180.0)
                                            .hint_text("程序名称"),
                                    );
                                    let icon = icon.clone();
                                    if let Some(icon) = icon {
                                        ui.add(
                                            egui::Image::from_texture(&icon)
                                                .fit_to_exact_size(egui::vec2(24.0, 24.0)),
                                        );
                                    }
                                    if ui.button("启动").clicked() {
                                        self.pending_launch = Some(i);
                                    }
                                    if ui.small_button("删除").clicked() {
                                        to_remove = Some(i);
                                    }
                                });
                                ui.horizontal(|ui| {
                                    label(ui, "程序路径");
                                    ui.add(
                                        egui::TextEdit::singleline(&mut app.path)
                                            .desired_width(530.0)
                                            .hint_text("C:\\...\\xxx.exe"),
                                    );
                                    if ui.button("浏览…").clicked() {
                                        if let Some(p) = rfd::FileDialog::new()
                                            .add_filter("可执行文件", &["exe", "bat", "cmd"])
                                            .pick_file()
                                        {
                                            app.path = p.display().to_string();
                                        }
                                    }
                                    if ui.button("发现").clicked() {
                                        self.pending_discover = Some(i);
                                    }
                                });
                                Self::advanced_settings(ui, app, i);
                                if let Some((ok, msg)) = &self.status[i] {
                                    ui.colored_label(
                                        if *ok {
                                            egui::Color32::from_rgb(24, 145, 104)
                                        } else {
                                            egui::Color32::from_rgb(203, 65, 65)
                                        },
                                        msg,
                                    );
                                }
                            });
                            if focus {
                                ui.scroll_to_rect(frame.response.rect, Some(egui::Align::Center));
                                clear_focus = true;
                            }
                            ui.add_space(10.0);
                        }
                        if clear_focus {
                            self.focus_app = None;
                        }
                    });
                if let Some(i) = to_remove {
                    self.remove_app(ctx, i);
                }
            });
    }

    fn advanced_settings(ui: &mut egui::Ui, app: &mut AppEntry, index: usize) {
        egui::CollapsingHeader::new(egui::RichText::new("高级设置").size(12.0).color(MUTED))
            .id_salt(("app_advanced", index))
            .default_open(false)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    label(ui, "附加参数");
                    ui.add(
                        egui::TextEdit::singleline(&mut app.args)
                            .desired_width(510.0)
                            .hint_text("可选，如 --remote-debugging-port=9222"),
                    );
                    ui.checkbox(&mut app.chromium_args, "Chromium 代理参数");
                    ui.checkbox(&mut app.webview2_policy, "WebView2 策略（需管理员）");
                    ui.checkbox(&mut app.terminal, "终端窗口运行");
                });
                ui.horizontal(|ui| {
                    label(ui, "独立用户目录");
                    ui.add(
                        egui::TextEdit::singleline(&mut app.profile_dir)
                            .desired_width(420.0)
                            .hint_text("留空则不使用"),
                    );
                    ui.checkbox(&mut app.kill_existing, "启动前结束旧进程");
                });
                ui.horizontal(|ui| {
                    label(ui, "专用绕过列表");
                    ui.add(
                        egui::TextEdit::singleline(&mut app.bypass)
                            .desired_width(500.0)
                            .hint_text("留空则用全局绕过列表"),
                    );
                });
                ui.horizontal(|ui| {
                    label(ui, "选择性 MITM 目录");
                    ui.add(
                        egui::TextEdit::singleline(&mut app.mitm_dir)
                            .desired_width(380.0)
                            .hint_text("留空=自动（Antigravity 用 %LOCALAPPDATA%\\ag-fix）"),
                    );
                    label(ui, "端口");
                    ui.add(egui::DragValue::new(&mut app.mitm_port).range(1..=65535));
                    label(ui, "CDP");
                    ui.add(egui::DragValue::new(&mut app.cdp_port).range(0..=65535));
                    ui.checkbox(&mut app.zh_watch, "中文界面注入");
                });
                ui.horizontal(|ui| {
                    label(ui, "Python 路径");
                    ui.add(
                        egui::TextEdit::singleline(&mut app.python_path)
                            .desired_width(320.0)
                            .hint_text("留空自动探测"),
                    );
                    label(ui, "Node 路径");
                    ui.add(
                        egui::TextEdit::singleline(&mut app.node_path)
                            .desired_width(320.0)
                            .hint_text("留空自动探测"),
                    );
                });
            });
    }
}

impl eframe::App for LauncherApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        configure_style(ctx);
        self.header(ctx);
        match self.page {
            Page::QuickLaunch => self.quick_launch(ctx),
            Page::Settings => self.settings(ctx),
        }
        if let Some(i) = self.pending_discover.take() {
            if i < self.cfg.apps.len() {
                let name = self.cfg.apps[i].name.clone();
                match discover_by_name(&name) {
                    Some(p) => {
                        let path = p.display().to_string();
                        self.cfg.apps[i].path = path.clone();
                        self.push_log(format!("发现 {} → {}", name, path));
                    }
                    None => self.push_log(format!("未找到 {}，请手动选择路径。", name)),
                }
            }
        }
        if let Some(i) = self.pending_launch.take() {
            self.launch(i);
        }
        if self.dirty && self.config_error.is_none() {
            self.persist_changes();
        }
    }
}
