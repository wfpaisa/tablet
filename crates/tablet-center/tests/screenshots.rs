//! Deterministic wgpu captures, using the browser preview fixtures.
use egui_kittest::Harness;
use tablet_center::classic::devices::{PEN_LOWER, PEN_UPPER};
// Some Vulkan drivers cannot initialize several headless devices concurrently.
static SCREENSHOT_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
fn paint_test_backdrop(ui: &egui::Ui) {
    let rect = ui.ctx().content_rect();
    let mut backdrop = egui::Mesh::default();
    for (point, color) in [
        (rect.left_top(), egui::Color32::from_rgb(37, 78, 158)),
        (rect.right_top(), egui::Color32::from_rgb(139, 38, 118)),
        (rect.right_bottom(), egui::Color32::from_rgb(212, 95, 43)),
        (rect.left_bottom(), egui::Color32::from_rgb(21, 125, 122)),
    ] {
        backdrop.colored_vertex(point, color);
    }
    backdrop.add_triangle(0, 1, 2);
    backdrop.add_triangle(0, 2, 3);
    ui.painter().add(egui::Shape::mesh(backdrop));
}
/// RMSE between a reference page and a capture over the page area. The
/// references have the original 116 px tab header; the app now shows only a
/// 44 px title bar with the tabs in the sidebar, so pages sit 72 px higher.
fn page_rmse(reference: &image::RgbImage, actual: &image::RgbImage) -> f64 {
    assert_eq!(reference.dimensions(), actual.dimensions());
    let (w, h) = reference.dimensions();
    let mut sum = 0.;
    let mut n = 0.;
    for y in 116..h {
        for x in 201..w {
            let a = reference.get_pixel(x, y).0;
            let b = actual.get_pixel(x, y - 72).0;
            for c in 0..3 {
                sum += (f64::from(a[c]) - f64::from(b[c])).powi(2);
            }
            n += 3.;
        }
    }
    (sum / n).sqrt() / 255.
}
#[test]
#[ignore = "requires a GPU; run explicitly to update screenshots"]
fn devices_screenshots() {
    let _guard = SCREENSHOT_LOCK.lock().unwrap();
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/screens");
    std::fs::create_dir_all(&out).unwrap();
    for (page, suffix) in [
        (0, "pen"),
        (1, "expresskeys"),
        (2, "mapping"),
        (3, "display-toggle"),
        (4, "info"),
        (5, "touch"),
        (6, ""),
    ] {
        for height in [720., 1600.] {
            let name = format!(
                "classic-dark-devices{}{}{}",
                if suffix.is_empty() { "" } else { "-" },
                suffix,
                if height > 720. { "-tall" } else { "" }
            );
            let mut app = tablet_center::App::simulated();
            app.page = page;
            let mut h = Harness::builder()
                .with_size(egui::vec2(1100., height))
                .wgpu()
                .build_ui_state(|ui, app: &mut tablet_center::App| app.show(ui), app);
            h.run_steps(8);
            h.render()
                .unwrap()
                .save(out.join(format!("{name}.png")))
                .unwrap();
            if suffix == "pen" && height == 720. {
                let pen = &mut h.state_mut().pen;
                pen.strokes.push(Vec::new());
                for i in 0..=240 {
                    let u = i as f32 / 240.;
                    let phase = u * std::f32::consts::TAU;
                    pen.add_sample(
                        egui::pos2(20. + i as f32, 44. + 22. * phase.sin()),
                        (1. - phase.cos()) / 2.,
                    );
                }
                h.run_steps(2);
                h.render()
                    .unwrap()
                    .save(out.join("pen-pressure.png"))
                    .unwrap();
            }
            let reference =
                image::open(out.join("../../docs/reference").join(format!("{name}.png")))
                    .unwrap()
                    .to_rgb8();
            let actual = image::open(out.join(format!("{name}.png")))
                .unwrap()
                .to_rgb8();
            // Compare the responsive pages at the reference sidebar width.
            // Keep the exported PNG at the new default width.
            let actual = if matches!(suffix, "touch" | "") {
                h.state_mut()
                    .set_sidebar_width(tablet_center::theme::SIDEBAR);
                h.run_steps(4);
                image::DynamicImage::ImageRgba8(h.render().unwrap()).to_rgb8()
            } else {
                actual
            };
            let rmse = page_rmse(&reference, &actual);
            println!("{name}: RMSE {rmse:.7}");
            // Replacement icons and restyled sliders differ from the reference on purpose;
            // the pen and ExpressKeys pages use callouts instead, and the overview
            // uses dark glass shortcut pills.
            let limit = if matches!(
                suffix,
                "" | "pen" | "expresskeys" | "display-toggle" | "info" | "mapping"
            ) {
                0.15
            } else {
                // Responsive pages use the height freed by the smaller header.
                0.06
            };
            assert!(rmse <= limit, "{name}: RMSE {rmse} exceeds {limit}");
        }
    }
    for (name, scenario) in [
        ("classic-dark-actions-open", 0),
        ("classic-dark-add-application", 1),
        ("classic-dark-keystroke-capture", 2),
        ("classic-dark-add-application-list", 3),
        ("classic-dark-pen-actions-open", 4),
    ] {
        let mut app = tablet_center::App::simulated();
        app.page = 1;
        match scenario {
            0 => app.devices.selected = Some(0),
            4 => {
                // Upper pen button, with its actions panel on the right.
                app.page = 0;
                app.devices.selected = Some(PEN_UPPER);
            }
            2 => {
                app.devices.selected = Some(0);
                app.devices.capture = true;
            }
            _ => {
                app.devices.add_app = true;
                if scenario == 3 {
                    app.devices.running_apps = vec![
                        tablet_config::AppInfo {
                            id: "org.kde.krita".into(),
                            name: "Krita".into(),
                            icon: None,
                        },
                        tablet_config::AppInfo {
                            id: "org.gimp.GIMP".into(),
                            name: "GNU Image Manipulation Program".into(),
                            icon: None,
                        },
                    ];
                    app.devices.app_choice = Some(0);
                }
            }
        }
        let mut h = Harness::builder()
            .with_size(egui::vec2(1100., 720.))
            .wgpu()
            .build_ui_state(|ui, app: &mut tablet_center::App| app.show(ui), app);
        h.run_steps(8);
        h.render()
            .unwrap()
            .save(out.join(format!("{name}.png")))
            .unwrap();
    }
    // Per-model captures for visual review.
    for (name, product, page, ring_open) in [
        ("classic-dark-devices-mapping-ctl6100", 0x0375, 2, None),
        (
            "classic-dark-devices-mapping-ctl6100-portrait",
            0x0375,
            2,
            None,
        ),
        ("classic-dark-devices-mapping-ctc4110", 0x0100, 2, None),
        (
            "classic-dark-devices-mapping-ctc4110-portrait",
            0x0100,
            2,
            None,
        ),
        ("classic-dark-devices-mapping-dtc121", 0x03ce, 2, None),
        (
            "classic-dark-devices-mapping-dtc121-portrait",
            0x03ce,
            2,
            None,
        ),
        ("classic-dark-devices-mapping-pth660", 0x0357, 2, None),
        (
            "classic-dark-devices-mapping-pth660-portrait",
            0x0357,
            2,
            None,
        ),
        ("classic-dark-devices-overview-ctl6100", 0x0375, 6, None),
        ("classic-dark-devices-pen-ctl6100", 0x0375, 0, None),
        ("classic-dark-devices-expresskeys-ctl6100", 0x0375, 1, None),
        ("classic-dark-devices-overview-ctl472", 0x037a, 6, None),
        ("classic-dark-devices-pen-ctl472", 0x037a, 0, None),
        ("classic-dark-devices-mapping-ctl472", 0x037a, 2, None),
        ("classic-dark-devices-mapping-ctl672", 0x037b, 2, None),
        ("classic-dark-devices-overview-ctc4110", 0x0100, 6, None),
        ("classic-dark-devices-pen-ctc4110", 0x0100, 0, None),
        ("classic-dark-devices-overview-dtc121", 0x03ce, 6, None),
        ("classic-dark-devices-pen-dtc121", 0x03ce, 0, None),
        ("classic-dark-devices-overview-pth660", 0x0357, 6, None),
        ("classic-dark-devices-pen-pth660", 0x0357, 0, None),
        ("classic-dark-devices-expresskeys-pth660", 0x0357, 1, None),
        ("classic-dark-devices-overview-pth451", 0x0314, 6, None),
        ("classic-dark-devices-mapping-pth451", 0x0314, 2, None),
        ("classic-dark-devices-about-pth451", 0x0314, 4, None),
        (
            "classic-dark-devices-mapping-pth451-portrait",
            0x0314,
            2,
            None,
        ),
        ("classic-dark-devices-pen-pth451", 0x0314, 0, None),
        ("classic-dark-devices-expresskeys-pth451", 0x0314, 1, None),
        ("classic-dark-devices-expresskeys-pth651", 0x0315, 1, None),
        ("classic-dark-devices-touchring-pth451", 0x0314, 8, None),
        ("classic-dark-devices-overview-ptk640", 0x00b9, 6, None),
        ("classic-dark-devices-expresskeys-ptk640", 0x00b9, 1, None),
        ("classic-dark-devices-mouse-ptk640", 0x00b9, 9, None),
        ("classic-dark-devices-overview-cth490", 0x033c, 6, None),
        ("classic-dark-devices-expresskeys-cth490", 0x033c, 1, None),
        ("classic-dark-devices-pen-cth490", 0x033c, 0, None),
        ("classic-dark-devices-mapping-cth490", 0x033c, 2, None),
        ("classic-dark-devices-overview-cth690", 0x033e, 6, None),
        ("classic-dark-devices-expresskeys-cth690", 0x033e, 1, None),
        (
            "classic-dark-devices-touchring-pth451-menu",
            0x0314,
            8,
            Some(1),
        ),
    ] {
        let mut app = tablet_center::App::simulated();
        app.page = page;
        if name.ends_with("-portrait") {
            app.config.mapping.orientation = tablet_config::Orientation::Portrait;
        }
        app.devices.ring_open = ring_open;
        if let Some(device) = app.status.device.as_mut() {
            device.product = product;
        }
        let mut h = Harness::builder()
            .with_size(egui::vec2(1100., 720.))
            .wgpu()
            .build_ui_state(|ui, app: &mut tablet_center::App| app.show(ui), app);
        h.run_steps(8);
        h.render()
            .unwrap()
            .save(out.join(format!("{name}.png")))
            .unwrap();
    }
    // Mouse page with relative tracking and a button's actions open.
    let mut app = tablet_center::App::simulated();
    app.page = 9;
    app.config.puck.mode = tablet_config::PuckMode::Relative;
    app.devices.selected = Some(tablet_center::classic::devices::PUCK_FIRST + 2);
    if let Some(device) = app.status.device.as_mut() {
        device.product = 0x00b9;
    }
    let mut h = Harness::builder()
        .with_size(egui::vec2(1100., 720.))
        .wgpu()
        .build_ui_state(|ui, app: &mut tablet_center::App| app.show(ui), app);
    h.run_steps(8);
    h.render()
        .unwrap()
        .save(out.join("classic-dark-devices-mouse-ptk640-actions.png"))
        .unwrap();
    // First-run modal over the pen page: keys and keyless tablets, and Spanish.
    for (name, product, language) in [
        ("classic-dark-first-run", 0x0374, "en"),
        ("classic-dark-first-run-dtc121", 0x03ce, "en"),
        ("classic-dark-first-run-es", 0x0374, "es"),
    ] {
        let mut app = tablet_center::App::simulated();
        app.first_run = Some(Default::default());
        app.locale = tablet_center::i18n::Locale::new(language);
        if let Some(device) = app.status.device.as_mut() {
            device.product = product;
        }
        let mut h = Harness::builder()
            .with_size(egui::vec2(1100., 720.))
            .wgpu()
            .build_ui_state(|ui, app: &mut tablet_center::App| app.show(ui), app);
        h.run_steps(8);
        h.render()
            .unwrap()
            .save(out.join(format!("{name}.png")))
            .unwrap();
    }
}

#[test]
#[ignore = "requires a GPU; run explicitly to update screenshots"]
fn shortcuts_screenshots() {
    let _guard = SCREENSHOT_LOCK.lock().unwrap();
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/screens");
    std::fs::create_dir_all(&out).unwrap();
    let mut failures = Vec::new();
    for (page, (suffix, _)) in tablet_center::classic::shortcuts::PAGES.iter().enumerate() {
        for height in [720., 1600.] {
            let name = format!(
                "classic-dark-shortcuts{}{}{}",
                if suffix.is_empty() { "" } else { "-" },
                suffix,
                if height > 720. { "-tall" } else { "" }
            );
            let mut app = tablet_center::App::simulated();
            app.tab = 1;
            app.shortcuts.page = page;
            let mut h = Harness::builder()
                .with_size(egui::vec2(1100., height))
                .wgpu()
                .build_ui_state(|ui, app: &mut tablet_center::App| app.show(ui), app);
            h.run_steps(8);
            h.render()
                .unwrap()
                .save(out.join(format!("{name}.png")))
                .unwrap();
            let reference =
                image::open(out.join("../../docs/reference").join(format!("{name}.png")))
                    .unwrap()
                    .to_rgb8();
            let actual = image::open(out.join(format!("{name}.png")))
                .unwrap()
                .to_rgb8();
            let rmse = page_rmse(&reference, &actual);
            println!("{name}: RMSE {rmse:.7}");
            // The two-column editor replaces the stacked HTML controls. Verify
            // both cards as well as bounding the overall change from the mock.
            if page > 0 {
                let panel = tablet_center::theme::PANEL.r();
                for x in [310, 1030] {
                    assert!(
                        actual.get_pixel(x, 135).0[0].abs_diff(panel) <= 4,
                        "{name} missing card at {x}"
                    );
                }
                assert!(
                    (550..790)
                        .any(|x| actual.get_pixel(x, 135).0
                            == tablet_center::theme::BG.to_array()[..3]),
                    "{name} missing column gap"
                );
            }
            if rmse > 0.15 && tablet_center::classic::shortcuts::key(page).is_none() {
                failures.push((name, rmse));
            }
        }
    }
    for (width, height, page) in [(800., 600., 5), (1440., 940., 5), (1440., 940., 1)] {
        let mut app = tablet_center::App::simulated();
        app.tab = 1;
        app.shortcuts.page = page;
        app.locale = tablet_center::i18n::Locale::new("es");
        let mut h = Harness::builder()
            .with_size(egui::vec2(width, height))
            .wgpu()
            .build_ui_state(|ui, app: &mut tablet_center::App| app.show(ui), app);
        h.run_steps(8);
        let suffix = tablet_center::classic::shortcuts::PAGES[page].0;
        h.render()
            .unwrap()
            .save(out.join(format!("classic-dark-es-{suffix}-{width}.png")))
            .unwrap();
    }
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
#[ignore = "requires a GPU; run explicitly to update screenshots"]
fn overlay_screenshots() {
    let _guard = SCREENSHOT_LOCK.lock().unwrap();
    use tablet_center::classic::shortcuts;
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/screens");
    std::fs::create_dir_all(&out).unwrap();
    for key in [
        tablet_config::Shortcut::ExpressMenu,
        tablet_config::Shortcut::RadialMenu,
        tablet_config::Shortcut::Keypad,
        tablet_config::Shortcut::AppShortcuts,
    ] {
        let radial = matches!(
            key,
            tablet_config::Shortcut::ExpressMenu | tablet_config::Shortcut::RadialMenu
        );
        let config = tablet_config::Config::default();
        let locale = tablet_center::i18n::Locale::new("en");
        let size = shortcuts::menu_size(shortcuts::menu(&config.shortcuts, key), key);
        let mut installed = false;
        let mut h = Harness::builder()
            .with_size(egui::vec2(1100., 720.))
            .wgpu()
            .build_ui(move |ui| {
                if radial {
                    ui.painter().rect_filled(
                        ui.ctx().content_rect(),
                        0.,
                        tablet_center::theme::VIEW,
                    );
                }
                if !installed {
                    tablet_center::assets::install(ui.ctx());
                    installed = true;
                    ui.ctx().request_repaint();
                    return;
                }
                let request = tablet_center::overlay::ShowRequest {
                    name: key,
                    at: None,
                    centered: false,
                };
                let origin = tablet_center::overlay::place(
                    &request,
                    true,
                    None,
                    &[],
                    ui.ctx().content_rect().size(),
                    size,
                );
                shortcuts::draw_menu(ui, &locale, &config.shortcuts, key, origin, None, false);
            });
        h.run_steps(8);
        if radial {
            let viewport_center = h.ctx.content_rect().center();
            use tablet_center::theme::radial;
            let scale = size.x / radial::DIAMETER;
            // Hover the bottom entry (Save in Express, Copy in Radial).
            h.event(egui::Event::PointerMoved(
                viewport_center + egui::vec2(radial::ICON, radial::ORBIT) * scale,
            ));
            h.run_steps(12);
        }
        let name = format!("overlay-{}", key.name().replace('_', "-"));
        h.render()
            .unwrap()
            .save(out.join(format!("{name}.png")))
            .unwrap();
    }
    let locale = tablet_center::i18n::Locale::new("en");
    let modes =
        tablet_center::overlay::ModeOsd::parse(r#"{"name":"mode_osd","from":"pen","to":"mouse"}"#)
            .unwrap();
    use tablet_center::theme::mode_osd as motion;
    for (name, phase) in [("overlay-mode-osd-start", 0.), ("overlay-mode-osd", 1.)] {
        let locale = locale.clone();
        let mut installed = false;
        let mut h = Harness::builder()
            .with_size(egui::vec2(1100., 720.))
            .wgpu()
            .build_ui(move |ui| {
                paint_test_backdrop(ui);
                if !installed {
                    tablet_center::assets::install(ui.ctx());
                    installed = true;
                    ui.ctx().request_repaint();
                    return;
                }
                tablet_center::overlay::draw_mode_osd(
                    ui,
                    &locale,
                    modes,
                    motion::SHOW_TIME + phase * motion::POP_TIME,
                );
            });
        h.run_steps(8);
        h.render()
            .unwrap()
            .save(out.join(format!("{name}.png")))
            .unwrap();
    }
    // Entry actions in the right panel, on a grid and on a radial page.
    for (page, height, name) in [
        (3, 1600., "classic-dark-shortcuts-actions-open"),
        (1, 720., "classic-dark-shortcuts-express-menu-actions-open"),
    ] {
        let mut app = tablet_center::App::simulated();
        app.tab = 1;
        app.shortcuts.page = page;
        app.shortcuts.actions.selected = Some(0);
        let mut h = Harness::builder()
            .with_size(egui::vec2(1100., height))
            .wgpu()
            .build_ui_state(|ui, app: &mut tablet_center::App| app.show(ui), app);
        h.run_steps(30);
        h.render()
            .unwrap()
            .save(out.join(format!("{name}.png")))
            .unwrap();
    }
}

#[test]
#[ignore = "requires a GPU; run explicitly to update screenshots"]
fn settings_screenshots() {
    let _guard = SCREENSHOT_LOCK.lock().unwrap();
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/screens");
    std::fs::create_dir_all(&out).unwrap();
    // One sectioned page: the tabbed HTML references no longer apply, so
    // these captures are reviewed by eye.
    for height in [720., 1600.] {
        let mut app = tablet_center::App::simulated();
        app.tab = 2;
        let mut h = Harness::builder()
            .with_size(egui::vec2(1100., height))
            .wgpu()
            .build_ui_state(|ui, app: &mut tablet_center::App| app.show(ui), app);
        h.run_steps(8);
        h.render()
            .unwrap()
            .save(out.join(format!(
                "classic-dark-settings{}.png",
                if height > 720. { "-tall" } else { "" }
            )))
            .unwrap();
    }
    let mut app = tablet_center::App::simulated();
    app.tab = 2;
    app.settings.blur_supported = Some(true);
    app.settings.blur = true;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1100., 720.))
        .wgpu()
        .build_ui_state(
            |ui, app: &mut tablet_center::App| {
                paint_test_backdrop(ui);
                app.show(ui);
            },
            app,
        );
    h.run_steps(8);
    h.render()
        .unwrap()
        .save(out.join("classic-dark-settings-blur-on.png"))
        .unwrap();
    // A newer release found at startup: sidebar dot and install button.
    let mut app = tablet_center::App::simulated();
    app.tab = 2;
    app.settings.update = Some(tablet_center::update::Release::simulated("9.9.9"));
    let mut h = Harness::builder()
        .with_size(egui::vec2(1100., 1600.))
        .wgpu()
        .build_ui_state(|ui, app: &mut tablet_center::App| app.show(ui), app);
    h.run_steps(8);
    h.render()
        .unwrap()
        .save(out.join("classic-dark-settings-update.png"))
        .unwrap();
    for suffix in [
        "language-open",
        "toast",
        "reset-confirmation",
        "delete-confirmation",
        "create-dialog",
        "general-es",
        "general-ja",
    ] {
        for height in if suffix.starts_with("general-") {
            vec![720., 1600.]
        } else {
            vec![720.]
        } {
            let mut app = tablet_center::App::simulated();
            app.tab = 2;
            match suffix {
                "language-open" => {}
                "create-dialog" => {
                    app.settings.dialog = Some(tablet_center::classic::settings::Dialog::Create);
                }
                "toast" => app.settings.notify("Driver restarted".into()),
                "reset-confirmation" => {
                    app.settings.dialog = Some(tablet_center::classic::settings::Dialog::Reset);
                }
                "delete-confirmation" => {
                    app.settings.dialog = Some(tablet_center::classic::settings::Dialog::Delete(
                        "test.json".into(),
                    ));
                }
                _ => {
                    let language = if suffix.ends_with("es") { "es" } else { "ja" };
                    app.locale = tablet_center::i18n::Locale::new(language);
                    app.settings.language = language.into();
                    // A row checks that longer action labels stay in the card.
                    app.settings.backups = vec![tablet_center::system::BackupInfo {
                        filename: "test.json".into(),
                        title: "Before the update".into(),
                        created: 1_790_000_000,
                    }];
                }
            }
            let mut h = Harness::builder()
                .with_size(egui::vec2(1100., height))
                .wgpu()
                .build_ui_state(|ui, app: &mut tablet_center::App| app.show(ui), app);
            h.run_steps(8);
            if suffix == "language-open" {
                h.event(egui::Event::PointerMoved(egui::pos2(650., 580.)));
                h.event(egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0., -150.),
                    modifiers: egui::Modifiers::NONE,
                    phase: egui::TouchPhase::Move,
                });
                h.run_steps(12);
                h.state_mut().settings.select = Some(0);
                h.run_steps(4);
            }
            h.render()
                .unwrap()
                .save(out.join(format!(
                    "classic-dark-settings-{suffix}{}.png",
                    if height > 720. { "-tall" } else { "" }
                )))
                .unwrap();
        }
    }
}

#[test]
#[ignore = "requires a GPU; run explicitly to update screenshots"]
fn spanish_screenshots() {
    let _guard = SCREENSHOT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/screens");
    std::fs::create_dir_all(&out).unwrap();
    let mut pages = vec![
        (0, 0, 0, "devices-pen"),
        (0, 1, 0, "devices-expresskeys"),
        (0, 2, 0, "devices-mapping"),
        (0, 3, 0, "devices-display-toggle"),
        (0, 4, 0, "devices-info"),
        (0, 6, 0, "devices"),
        (2, 0, 0, "settings"),
    ];
    for (page, (suffix, _)) in tablet_center::classic::shortcuts::PAGES.iter().enumerate() {
        pages.push((
            1,
            0,
            page,
            if suffix.is_empty() {
                "shortcuts"
            } else {
                suffix
            },
        ));
    }
    for (tab, page, shortcut, suffix) in pages {
        let mut app = tablet_center::App::simulated();
        app.locale = tablet_center::i18n::Locale::new("es");
        app.settings.language = "es".into();
        app.tab = tab;
        app.page = page;
        app.shortcuts.page = shortcut;
        let mut h = Harness::builder()
            .with_size(egui::vec2(1100., 720.))
            .wgpu()
            .build_ui_state(|ui, app: &mut tablet_center::App| app.show(ui), app);
        h.run_steps(8);
        h.render()
            .unwrap()
            .save(out.join(format!("classic-dark-es-{suffix}.png")))
            .unwrap();
    }
    // Mouse mode hint uses a translated key, including below the fold.
    let mut app = tablet_center::App::simulated();
    app.locale = tablet_center::i18n::Locale::new("es");
    app.settings.language = "es".into();
    app.config.pen.mode = tablet_config::PenMode::Mouse;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1100., 1600.))
        .wgpu()
        .build_ui_state(|ui, app: &mut tablet_center::App| app.show(ui), app);
    h.run_steps(8);
    h.render()
        .unwrap()
        .save(out.join("classic-dark-es-devices-pen-mouse-tall.png"))
        .unwrap();
    // Pen actions panel with names long enough to wrap to two lines.
    let mut app = tablet_center::App::simulated();
    app.locale = tablet_center::i18n::Locale::new("es");
    app.settings.language = "es".into();
    app.config.pen.lower_button = tablet_config::ButtonAction::RightOrHoldMiddle;
    app.devices.selected = Some(PEN_LOWER);
    let mut h = Harness::builder()
        .with_size(egui::vec2(1100., 720.))
        .wgpu()
        .build_ui_state(|ui, app: &mut tablet_center::App| app.show(ui), app);
    h.run_steps(30);
    h.render()
        .unwrap()
        .save(out.join("classic-dark-es-pen-actions-open.png"))
        .unwrap();
    // Open/Run dialog with an installed app chosen.
    let mut app = tablet_center::App::simulated();
    app.locale = tablet_center::i18n::Locale::new("es");
    app.settings.language = "es".into();
    app.devices.action_dialog = Some("run".into());
    app.devices.installed_apps = [
        "Blender",
        "Calculadora",
        "GIMP",
        "Inkscape",
        "Krita",
        "Xournal++",
    ]
    .iter()
    .map(|name| tablet_config::AppInfo {
        id: format!("org.example.{name}"),
        name: (*name).into(),
        icon: None,
    })
    .collect();
    app.devices.command = "desktop:org.example.GIMP".into();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1100., 720.))
        .wgpu()
        .build_ui_state(|ui, app: &mut tablet_center::App| app.show(ui), app);
    h.run_steps(8);
    h.render()
        .unwrap()
        .save(out.join("classic-dark-es-run-dialog.png"))
        .unwrap();
    // Display toggle help, over the pen page with its actions panel open.
    let mut app = tablet_center::App::simulated();
    app.locale = tablet_center::i18n::Locale::new("es");
    app.settings.language = "es".into();
    app.devices.selected = Some(PEN_LOWER);
    app.devices.toggle_help = true;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1100., 720.))
        .wgpu()
        .build_ui_state(|ui, app: &mut tablet_center::App| app.show(ui), app);
    h.run_steps(30);
    h.render()
        .unwrap()
        .save(out.join("classic-dark-es-toggle-help.png"))
        .unwrap();
    // App strip that overflows: arrows, the active badge and a hovered remove button.
    let mut app = tablet_center::App::simulated();
    app.locale = tablet_center::i18n::Locale::new("es");
    for name in [
        "Calculator",
        "Krita",
        "GIMP",
        "Inkscape",
        "Blender",
        "Xournal++",
    ] {
        app.config.apps.push(tablet_config::AppProfile {
            id: format!("org.example.{name}"),
            name: name.into(),
            icon: None,
            pen: Default::default(),
            express_keys: Default::default(),
        });
    }
    app.devices.app = Some(1);
    app.status.focused_app = Some("org.example.Calculator".into());
    let mut h = Harness::builder()
        .with_size(egui::vec2(1100., 720.))
        .wgpu()
        .build_ui_state(|ui, app: &mut tablet_center::App| app.show(ui), app);
    h.run_steps(4);
    h.event(egui::Event::PointerMoved(egui::pos2(720., 165.)));
    h.run_steps(8);
    h.render()
        .unwrap()
        .save(out.join("classic-dark-es-app-strip.png"))
        .unwrap();
}
