use crate::{
    config::{Config, Theme, Trigger, parse_rgb},
    win,
};
use eframe::egui::{self, *};
use std::{
    ops::RangeInclusive,
    time::{Duration, Instant},
};

pub fn run() -> std::io::Result<()> {
    let icon = IconData {
        rgba: include_bytes!(concat!(env!("OUT_DIR"), "/icon.rgba")).to_vec(),
        width: 32,
        height: 32,
    };
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([480., 584.])
            .with_resizable(false)
            .with_maximize_button(false)
            .with_icon(icon),
        centered: true,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        win::TITLE,
        options,
        Box::new(|cc| {
            let ctx = &cc.egui_ctx;
            let dir = std::path::PathBuf::from(
                std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into()),
            )
            .join("Fonts");
            let mut fonts = FontDefinitions::empty();
            for choices in [
                &["segoeui.ttf", "arial.ttf"][..],
                &[
                    "msyh.ttc",
                    "msyh.ttf",
                    "Deng.ttf",
                    "simhei.ttf",
                    "simsun.ttc",
                    "msjh.ttc",
                ][..],
            ] {
                for &file in choices {
                    if let Ok(bytes) = std::fs::read(dir.join(file)) {
                        fonts
                            .font_data
                            .insert(file.into(), FontData::from_owned(bytes).into());
                        for family in fonts.families.values_mut() {
                            family.push(file.into());
                        }
                        break;
                    }
                }
            }
            if fonts.font_data.is_empty() {
                return Err("找不到 Windows 系统字体".into());
            }
            ctx.set_fonts(fonts);
            ctx.options_mut(|o| o.zoom_with_keyboard = false);
            let cfg = Config::load();
            let notice = if cfg.is_err() { "已用默认值" } else { "" };
            let startup = win::startup::enabled();
            Ok(Box::new(Panel {
                c: cfg.unwrap_or_default(),
                startup,
                initial: startup,
                notice,
                last: Instant::now(),
                theme: None,
                reset_until: None,
                github: ctx.load_texture(
                    "github",
                    ColorImage {
                        size: [64, 64],
                        pixels: include_bytes!("github.alpha")
                            .iter()
                            .copied()
                            .map(Color32::from_white_alpha)
                            .collect(),
                    },
                    TextureOptions::LINEAR,
                ),
                focused: true,
            }))
        }),
    )
    .map_err(|e| std::io::Error::other(e.to_string()))
}

struct Panel {
    c: Config,
    startup: bool,
    initial: bool,
    notice: &'static str,
    last: Instant,
    theme: Option<Theme>,
    reset_until: Option<Instant>,
    github: TextureHandle,
    focused: bool,
}
const BLUE: Color32 = Color32::from_rgb(0, 111, 219);
fn area(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y - h / 2.), vec2(w, h))
}
fn label(ui: &Ui, x: f32, y: f32, text: &str) {
    ui.painter().text(
        pos2(x, y),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(14.),
        ui.visuals().text_color(),
    );
}
fn toggle(ui: &mut Ui, x: f32, y: f32, value: &mut bool, id: &str) {
    let r = area(x, y, 34., 19.);
    let res = ui
        .interact(r, ui.id().with(id), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    if res.clicked() {
        *value = !*value;
    }
    let k = ui.ctx().animate_bool(res.id, *value);
    let col = if *value {
        BLUE
    } else {
        Color32::from_gray(143)
    };
    ui.painter().rect_filled(r, 10, col);
    ui.painter().circle_filled(
        pos2(x + 9.5 + 15. * k, y),
        if res.hovered() { 7.5 } else { 6.5 },
        Color32::WHITE,
    );
}
fn field(
    ui: &mut Ui,
    y: f32,
    title: &str,
    v: &mut i32,
    range: RangeInclusive<i32>,
    unit: &str,
    on: bool,
) {
    label(ui, 24., y, title);
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(area(125., y, 331., 26.))
            .id_salt(title),
        |ui| {
            if !on {
                ui.disable()
            }
            ui.spacing_mut().slider_width = 244.;
            let dark = ui.visuals().dark_mode;
            let rail = if dark {
                Color32::from_rgb(69, 80, 97)
            } else {
                Color32::from_rgb(219, 227, 237)
            };
            ui.visuals_mut().widgets.inactive.bg_fill = rail;
            ui.visuals_mut().widgets.inactive.fg_stroke = Stroke::new(
                2.,
                if dark {
                    Color32::from_rgb(115, 193, 255)
                } else {
                    BLUE
                },
            );
            let slider = ui.put(
                area(125., y, 244., 20.),
                Slider::new(v, range.clone())
                    .show_value(false)
                    .trailing_fill(true),
            );
            let t = (*v - *range.start()) as f32 / (*range.end() - *range.start()) as f32;
            let r = slider.rect;
            let x = egui::lerp(r.x_range().shrink(r.height() / 2.5), t);
            ui.painter().circle_filled(
                pos2(x, r.center().y),
                5.5,
                if dark {
                    Color32::from_rgb(34, 47, 66)
                } else {
                    Color32::WHITE
                },
            );
            ui.visuals_mut().widgets.inactive.fg_stroke =
                Stroke::new(1., ui.visuals().text_color());
            ui.put(
                area(384., y, 72., 25.),
                DragValue::new(v).range(range).suffix(unit).speed(1.),
            );
        },
    );
}
fn segment(ui: &mut Ui, y: f32, items: &[&str], choice: &mut usize, x: f32, end: f32) {
    let n = items.len();
    let w = (end - x) / n as f32;
    let bg = ui.visuals().faint_bg_color;
    ui.painter().rect_filled(area(x, y, end - x, 31.), 7, bg);
    for (i, s) in items.iter().enumerate() {
        let r = area(x + i as f32 * w, y, w, 31.).shrink(2.);
        let response = ui
            .interact(r, ui.id().with(s), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if response.clicked() {
            *choice = i
        }
        let selected = *choice == i;
        if selected || response.hovered() {
            ui.painter().rect_filled(
                r,
                5,
                if selected {
                    ui.visuals().extreme_bg_color
                } else {
                    ui.visuals().widgets.hovered.weak_bg_fill
                },
            );
        }
        let color = if selected {
            ui.visuals().hyperlink_color
        } else {
            ui.visuals().text_color()
        };
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            *s,
            FontId::proportional(13.5),
            color,
        );
    }
}

// 缩略图只在设置进程中绘制，真实预览通过 IPC 交给原生覆盖层。
fn demo(ui: &mut Ui, c: &Config, last: &mut Instant) {
    let r = area(20., 68., 440., 100.);
    if ui
        .interact(r, ui.id().with("demo"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
        .clicked()
    {
        *last = Instant::now();
    }
    let ms = last.elapsed().as_secs_f32() * 1000.;
    if ms < c.duration() as f32 {
        ui.ctx().request_repaint_after(Duration::from_millis(15))
    }
    let dark = ui.visuals().dark_mode;
    let p = ui.painter();
    let tone = |light: [u8; 3], night: [u8; 3]| {
        let [r, g, b] = if dark { night } else { light };
        Color32::from_rgb(r, g, b)
    };
    p.rect_filled(r, 10, tone([231, 239, 250], [34, 47, 66]));
    p.text(
        pos2(40., 54.),
        Align2::LEFT_CENTER,
        "焦点高亮",
        FontId::proportional(20.),
        ui.visuals().strong_text_color(),
    );
    p.text(
        pos2(41., 84.),
        Align2::LEFT_CENTER,
        "点击预览",
        FontId::proportional(13.),
        tone([77, 101, 135], [163, 188, 217]),
    );
    let back = area(222., 61., 152., 59.);
    let front = area(275., 75., 148., 62.);
    let line = tone([206, 218, 234], [75, 90, 112]);
    p.rect(
        back,
        6,
        tone([242, 247, 254], [40, 56, 78]),
        Stroke::new(1., line),
        StrokeKind::Inside,
    );
    p.rect_filled(area(235., 45., 62., 4.), 2, line);
    p.rect_filled(area(235., 61., 25., 3.), 2, line);
    p.rect_filled(area(235., 71., 19., 3.), 2, line);
    let col = c.rgb();
    let alpha = c.alpha(ms);
    let rad = (c.corner as f32 * 0.6).min(26.) as u8;
    if c.glow {
        for i in (1..=c.radius.min(20)).rev() {
            let a = (alpha as f32 * 0.12 * (1. - i as f32 / (c.radius + 1) as f32)) as u8;
            p.rect_filled(
                front.expand(i as f32 * 0.55),
                rad + (i / 2) as u8,
                Color32::from_rgba_unmultiplied(col[0], col[1], col[2], a),
            );
        }
    }
    p.rect_filled(front, rad, tone([255, 255, 255], [53, 69, 92]));
    for i in 0..3 {
        p.circle_filled(pos2(291. + i as f32 * 8., 58.), 2., line);
    }
    for (y, w) in [(73., 78.), (84., 110.), (93., 62.)] {
        p.rect_filled(area(289., y, w, 3.5), 2, line);
    }
    p.rect_stroke(
        front,
        rad,
        Stroke::new(
            (c.width as f32 * 0.6).max(1.),
            Color32::from_rgba_unmultiplied(col[0], col[1], col[2], alpha),
        ),
        StrokeKind::Inside,
    );
}

impl eframe::App for Panel {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.show(ctx);
    }
}
impl Panel {
    fn show(&mut self, ctx: &Context) {
        let focused = ctx.input(|i| i.focused);
        if focused && !self.focused && self.initial == self.startup {
            self.initial = win::startup::enabled();
            self.startup = self.initial;
        }
        self.focused = focused;
        if self.theme != Some(self.c.theme) {
            ctx.set_theme(match self.c.theme {
                Theme::System => ThemePreference::System,
                Theme::Dark => ThemePreference::Dark,
                Theme::Light => ThemePreference::Light,
            });
            self.theme = Some(self.c.theme);
        }
        let old = self.c.clone();
        let dark = ctx.style().visuals.dark_mode;
        let bg = if dark {
            Color32::from_rgb(26, 29, 35)
        } else {
            Color32::WHITE
        };
        let soft = if dark {
            Color32::from_rgb(42, 47, 56)
        } else {
            Color32::from_rgb(239, 243, 248)
        };
        let text = if dark {
            Color32::from_gray(227)
        } else {
            Color32::from_rgb(37, 50, 69)
        };
        CentralPanel::default()
            .frame(egui::Frame::NONE.fill(bg))
            .show(ctx, |ui| {
                ui.spacing_mut().slider_rail_height = 4.;
                ui.spacing_mut().interact_size.y = 19.;
                let vs = ui.visuals_mut();
                vs.override_text_color = Some(text);
                vs.hyperlink_color = if dark {
                    Color32::from_rgb(115, 193, 255)
                } else {
                    BLUE
                };
                vs.faint_bg_color = soft;
                vs.extreme_bg_color = bg;
                vs.widgets.inactive.weak_bg_fill = soft;
                vs.widgets.inactive.bg_fill = Color32::from_rgb(131, 149, 172);
                vs.widgets.inactive.corner_radius = 5.into();
                vs.selection.bg_fill = BLUE;
                demo(ui, &self.c, &mut self.last);
                let c = &mut self.c;
                label(ui, 24., 145., "高亮颜色");
                let mut rgb = c.rgb();
                ui.scope_builder(
                    UiBuilder::new().max_rect(area(125., 145., 36., 26.)),
                    |ui| {
                        ui.spacing_mut().interact_size = vec2(36., 26.);
                        if ui.color_edit_button_srgb(&mut rgb).changed() {
                            c.color = format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
                        }
                    },
                );
                ui.put(
                    area(171., 145., 104., 26.),
                    TextEdit::singleline(&mut c.color)
                        .char_limit(7)
                        .horizontal_align(Align::Center)
                        .font(FontId::proportional(14.)),
                );
                ui.painter().rect_stroke(
                    area(171., 145., 104., 27.),
                    5,
                    Stroke::new(
                        1.,
                        if dark {
                            Color32::from_gray(76)
                        } else {
                            Color32::from_rgb(214, 223, 234)
                        },
                    ),
                    StrokeKind::Outside,
                );
                label(ui, 350., 145., "启用发光");
                toggle(ui, 422., 145., &mut c.glow, "glow");
                field(ui, 181., "边框宽度", &mut c.width, 1..=20, " px", true);
                field(ui, 214., "发光半径", &mut c.radius, 0..=40, " px", c.glow);
                field(ui, 247., "不透明度", &mut c.opacity, 10..=100, " %", true);
                field(ui, 280., "圆角半径", &mut c.corner, 0..=64, " px", true);
                for y in [307., 458., 518.] {
                    ui.painter().hline(24.0..=456., y, Stroke::new(1., soft));
                }
                label(ui, 24., 333., "触发场景");
                let mut trigger = c.trigger as usize;
                segment(
                    ui,
                    333.,
                    &["仅 Alt+Tab", "总是触发"],
                    &mut trigger,
                    125.,
                    456.,
                );
                c.trigger = [Trigger::AltTab, Trigger::Always][trigger];
                field(ui, 369., "渐入时间", &mut c.fade_in, 0..=500, " ms", true);
                field(ui, 402., "保持时间", &mut c.hold, 0..=1000, " ms", true);
                field(
                    ui,
                    435.,
                    "渐出时间",
                    &mut c.fade_out,
                    50..=2000,
                    " ms",
                    true,
                );
                label(ui, 24., 488., "界面主题");
                let mut theme = c.theme as usize;
                segment(
                    ui,
                    488.,
                    &["跟随系统", "浅色", "深色"],
                    &mut theme,
                    102.,
                    325.,
                );
                c.theme = [Theme::System, Theme::Light, Theme::Dark][theme];
                label(ui, 350., 488., "开机自启");
                toggle(ui, 422., 488., &mut self.startup, "startup");
                let icon = Image::new((self.github.id(), vec2(22., 22.))).tint(text);
                if ui
                    .put(area(24., 550., 34., 34.), Button::image(icon).frame(false))
                    .on_hover_text("在 GitHub 查看 FocusHighlight")
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    ctx.open_url(OpenUrl::new_tab(
                        "https://github.com/3plus10i/focushighlight",
                    ));
                }
                let now = Instant::now();
                let confirming = self.reset_until.is_some_and(|end| end > now);
                let reset = ui.put(
                    area(66., 550., 92., 34.),
                    Button::new(if confirming {
                        "确认恢复？"
                    } else {
                        "恢复默认"
                    })
                    .fill(soft)
                    .corner_radius(6),
                );
                if reset.clicked() {
                    if confirming {
                        *c = Config::default();
                        self.startup = false;
                        self.notice = "待保存";
                        self.reset_until = None;
                    } else {
                        self.reset_until = Some(now + Duration::from_secs(4));
                        ctx.request_repaint_after(Duration::from_secs(4));
                    }
                    ctx.request_repaint();
                } else if reset.clicked_elsewhere()
                    || !focused
                    || ctx.input(|i| i.key_pressed(Key::Escape))
                {
                    self.reset_until = None;
                    if confirming {
                        ctx.request_repaint();
                    }
                }
                if self.initial != self.startup && self.notice == "已保存" {
                    self.notice = "";
                }
                if old != *c {
                    self.last = Instant::now();
                    self.notice = if reset.clicked() { "待保存" } else { "" };
                    ctx.request_repaint();
                }
                let valid = parse_rgb(&c.color).is_some();
                if ui
                    .put(
                        area(270., 550., 82., 34.),
                        Button::new("预览").fill(soft).corner_radius(6),
                    )
                    .clicked()
                    && valid
                {
                    self.last = Instant::now();
                    ctx.request_repaint();
                    if !win::preview(c) {
                        self.notice = "仅面板预览";
                    }
                }
                if ui
                    .put(
                        area(362., 550., 94., 34.),
                        Button::new(RichText::new("保存").color(Color32::WHITE))
                            .fill(BLUE)
                            .corner_radius(6),
                    )
                    .clicked()
                    && valid
                {
                    self.notice = if c.save().is_err() {
                        "配置文件写入失败"
                    } else if self.startup != self.initial
                        && win::startup::set(self.startup).is_err()
                    {
                        "自启项写入失败"
                    } else {
                        self.initial = self.startup;
                        "已保存"
                    };
                }
                let msg = if valid { self.notice } else { "需六位 HEX" };
                ui.painter().text(
                    pos2(214., 550.),
                    Align2::CENTER_CENTER,
                    msg,
                    FontId::proportional(12.),
                    if matches!(msg, "已保存" | "待保存") {
                        ui.visuals().hyperlink_color
                    } else {
                        Color32::from_rgb(218, 92, 54)
                    },
                );
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(p: &mut Panel, ctx: &Context, events: Vec<Event>) -> FullOutput {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(480., 584.))),
            events,
            focused: true,
            ..Default::default()
        };
        ctx.run(input, |ctx| p.show(ctx))
    }
    fn click(p: &mut Panel, ctx: &Context, x: f32, y: f32) -> FullOutput {
        let pos = pos2(x, y);
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(p, ctx, vec![Event::PointerMoved(pos), button(true)]);
        frame(p, ctx, vec![button(false)])
    }
    #[test]
    fn panel_actions() {
        let ctx = Context::default();
        let mut p = Panel {
            c: Config::default(),
            startup: false,
            initial: false,
            notice: "",
            last: Instant::now(),
            theme: None,
            reset_until: None,
            github: ctx.load_texture(
                "icon",
                ColorImage::new([2, 2], Color32::WHITE),
                TextureOptions::LINEAR,
            ),
            focused: true,
        };
        frame(&mut p, &ctx, vec![]);
        frame(&mut p, &ctx, vec![]);
        click(&mut p, &ctx, 380., 333.);
        assert_eq!(p.c.trigger, Trigger::Always);
        click(&mut p, &ctx, 110., 550.);
        assert_eq!(p.c.trigger, Trigger::Always);
        assert!(p.reset_until.is_some());
        click(&mut p, &ctx, 220., 68.);
        assert!(p.reset_until.is_none());
        click(&mut p, &ctx, 110., 550.);
        p.reset_until = Some(Instant::now() - Duration::from_secs(1));
        click(&mut p, &ctx, 110., 550.);
        assert_eq!(p.c.trigger, Trigger::Always);
        click(&mut p, &ctx, 110., 550.);
        assert_eq!(p.c, Config::default());
        let out = click(&mut p, &ctx, 40., 550.);
        assert!(out.platform_output.commands.iter().any(|cmd|matches!(cmd,OutputCommand::OpenUrl(url) if url.url=="https://github.com/3plus10i/focushighlight")));
    }
}
