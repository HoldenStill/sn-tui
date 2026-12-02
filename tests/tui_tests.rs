use std::fs;
use std::time::Duration;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui_image::picker::Picker;
use sn_tui::config::AppConfig;
use sn_tui::note::fixture::{
    DEFAULT_SIGNATURE, FixtureLayer, FixtureLayerData, FixtureNotebook, FixturePage,
    build_sample_pdf, build_supernote_bytes,
};
use sn_tui::tui::app::{App, Modal, ViewLayout};
use sn_tui::tui::tree::EntryKind;
use sn_tui::tui::ui;

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

#[test]
fn tui_renders_three_panes_groups_pdf_mark_and_handles_navigation() {
    let dir = tempfile::tempdir().expect("tempdir");
    let ws = dir.path().join("Supernote");
    let cache = dir.path().join("cache");
    fs::create_dir_all(&ws).expect("mkdir ws");

    // 1. Add a 2-page .note file with OCR text
    let w = 1404u32;
    let h = 1872u32;
    let pixels = vec![0x62u8; (w * h) as usize];
    let note_bytes = build_supernote_bytes(&FixtureNotebook {
        is_mark: false,
        equipment: "A5X".to_string(),
        signature: DEFAULT_SIGNATURE.to_string(),
        pages: vec![
            FixturePage {
                page_number: 1,
                landscape: false,
                layers: vec![FixtureLayer {
                    name: "MAINLAYER".to_string(),
                    data: FixtureLayerData::RattaRle(pixels.clone()),
                    visible: true,
                }],
                recognition_lines: Some(vec![(50, "Quantum Architecture".to_string())]),
            },
            FixturePage {
                page_number: 2,
                landscape: false,
                layers: vec![FixtureLayer {
                    name: "MAINLAYER".to_string(),
                    data: FixtureLayerData::RattaRle(pixels.clone()),
                    visible: true,
                }],
                recognition_lines: None,
            },
        ],
    });
    fs::write(ws.join("alpha.note"), note_bytes).expect("write note");

    // 2. Add a PDF + companion .pdf.mark (sidecar should group onto the PDF row)
    fs::write(ws.join("beta.pdf"), build_sample_pdf(&["PDF Page 1"])).expect("write pdf");
    let mark_bytes = build_supernote_bytes(&FixtureNotebook {
        is_mark: true,
        equipment: "A5X".to_string(),
        signature: DEFAULT_SIGNATURE.to_string(),
        pages: vec![FixturePage {
            page_number: 1,
            landscape: false,
            layers: vec![FixtureLayer {
                name: "MAINLAYER".to_string(),
                data: FixtureLayerData::RattaRle(pixels),
                visible: true,
            }],
            recognition_lines: None,
        }],
    });
    fs::write(ws.join("beta.pdf.mark"), mark_bytes).expect("write mark");

    let cfg = AppConfig {
        workspace_dir: ws.clone(),
        export_dir: dir.path().join("Exports"),
        ..AppConfig::default()
    };

    let mut app = App::new(cfg, cache, Picker::halfblocks(), vec![]);

    // Only 2 rows: alpha.note and beta.pdf (beta.pdf.mark grouped onto beta.pdf!)
    assert_eq!(app.tree.rows.len(), 2);
    assert_eq!(app.tree.rows[0].kind, EntryKind::Note);
    assert_eq!(app.tree.rows[1].kind, EntryKind::Pdf);
    assert!(app.tree.rows[1].has_mark);

    // Wait briefly for background worker to render page 1 of alpha.note
    for _ in 0..40 {
        app.drain_worker_events();
        if app.raw_image.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(app.raw_image.is_some(), "expected background render of alpha.note");
    assert_eq!(app.total_pages, 2);

    // Page turn next/prev
    app.handle_key(key(KeyCode::Char('n')));
    assert_eq!(app.current_page, 2);
    app.handle_key(key(KeyCode::Char('p')));
    assert_eq!(app.current_page, 1);

    // Render full TUI frame into an in-memory TestBackend (normal + modals)
    let backend = TestBackend::new(120, 36);
    let mut terminal = Terminal::new(backend).expect("test terminal");
    terminal.draw(|f| ui::draw(f, &mut app)).expect("draw normal");

    // Open & render Export modal
    app.handle_key(key(KeyCode::Char('e')));
    assert!(matches!(app.modal, Modal::Export(_)));
    terminal.draw(|f| ui::draw(f, &mut app)).expect("draw export modal");
    app.handle_key(key(KeyCode::Esc));
    assert!(matches!(app.modal, Modal::None));

    // Open & render Help overlay
    app.handle_key(key(KeyCode::Char('?')));
    assert!(matches!(app.modal, Modal::Help));
    terminal.draw(|f| ui::draw(f, &mut app)).expect("draw help modal");
    app.handle_key(key(KeyCode::Esc));

    // Fuzzy search by OCR text ("quantum" matches alpha.note)
    app.handle_key(key(KeyCode::Char('/')));
    for ch in "quantum".chars() {
        app.handle_key(key(KeyCode::Char(ch)));
    }
    app.handle_key(key(KeyCode::Enter));
    assert_eq!(app.tree.rows.len(), 1);
    assert_eq!(app.tree.rows[0].name, "alpha.note");

    // Quit cleanly
    app.handle_key(key(KeyCode::Char('q')));
    assert!(app.should_quit);
}

#[test]
fn tui_layout_zoom_and_caps_lock_controls() {
    let dir = tempfile::tempdir().expect("tempdir");
    let ws = dir.path().join("Supernote");
    let cache = dir.path().join("cache");
    fs::create_dir_all(&ws).expect("mkdir ws");

    let w = 1404u32;
    let h = 1872u32;
    let pixels = vec![0x62u8; (w * h) as usize];
    let note_bytes = build_supernote_bytes(&FixtureNotebook {
        is_mark: false,
        equipment: "A5X".to_string(),
        signature: DEFAULT_SIGNATURE.to_string(),
        pages: vec![
            FixturePage {
                page_number: 1,
                landscape: false,
                layers: vec![FixtureLayer {
                    name: "MAINLAYER".to_string(),
                    data: FixtureLayerData::RattaRle(pixels.clone()),
                    visible: true,
                }],
                recognition_lines: None,
            },
            FixturePage {
                page_number: 2,
                landscape: false,
                layers: vec![FixtureLayer {
                    name: "MAINLAYER".to_string(),
                    data: FixtureLayerData::RattaRle(pixels),
                    visible: true,
                }],
                recognition_lines: None,
            },
        ],
    });
    fs::write(ws.join("file1.note"), &note_bytes).expect("write file1");
    fs::write(ws.join("file2.note"), &note_bytes).expect("write file2");

    let cfg = AppConfig {
        workspace_dir: ws.clone(),
        export_dir: dir.path().join("Exports"),
        ..AppConfig::default()
    };

    let mut app = App::new(cfg, cache, Picker::halfblocks(), vec![]);
    assert_eq!(app.view_layout, ViewLayout::Standard3Pane);

    // 1. Layout cycling: Standard3Pane -> WideReader -> BottomInspector -> FullFocus -> Standard3Pane
    app.handle_key(key(KeyCode::Char('v')));
    assert_eq!(app.view_layout, ViewLayout::WideReader);
    app.handle_key(key(KeyCode::Char('v')));
    assert_eq!(app.view_layout, ViewLayout::BottomInspector);
    app.handle_key(key(KeyCode::Char('v')));
    assert_eq!(app.view_layout, ViewLayout::FullFocus);
    app.handle_key(key(KeyCode::Char('v')));
    assert_eq!(app.view_layout, ViewLayout::Standard3Pane);

    // 2. Fullscreen toggle with 'f' and restore with 'f' or 'Esc'
    app.handle_key(key(KeyCode::Char('f')));
    assert_eq!(app.view_layout, ViewLayout::FullFocus);
    app.handle_key(key(KeyCode::Char('f')));
    assert_eq!(app.view_layout, ViewLayout::Standard3Pane);
    app.handle_key(key(KeyCode::Char('F'))); // Caps Lock 'F'
    assert_eq!(app.view_layout, ViewLayout::FullFocus);
    app.handle_key(key(KeyCode::Esc)); // Esc exits FullFocus
    assert_eq!(app.view_layout, ViewLayout::Standard3Pane);

    // 3. Dark/Invert mode toggle with 'i' / 'I'
    assert!(!app.invert_colors);
    app.handle_key(key(KeyCode::Char('i')));
    assert!(app.invert_colors);
    app.handle_key(key(KeyCode::Char('I'))); // Caps Lock 'I'
    assert!(!app.invert_colors);

    // 4. Zoom in and Pan Controls
    assert_eq!(app.zoom, 1.0);
    app.handle_key(key(KeyCode::Char('+')));
    assert!(app.zoom > 1.05);

    let initial_pan_x = app.pan_x;
    let initial_pan_y = app.pan_y;

    // Arrow keys pan when zoomed:
    app.handle_key(key(KeyCode::Right));
    assert!(app.pan_x > initial_pan_x);
    app.handle_key(key(KeyCode::Down));
    assert!(app.pan_y > initial_pan_y);

    // Vim j/k moves file selection even while zoomed!
    assert_eq!(app.selected_idx, 0);
    app.handle_key(key(KeyCode::Char('j')));
    assert_eq!(app.selected_idx, 1);
    app.handle_key(key(KeyCode::Char('k')));
    assert_eq!(app.selected_idx, 0);

    // Reset zoom with '0'
    app.handle_key(key(KeyCode::Char('0')));
    assert_eq!(app.zoom, 1.0);
    assert_eq!(app.pan_x, 0.5);
    assert_eq!(app.pan_y, 0.5);

    // 5. Caps Lock Case-Insensitive Action Commands:
    // 'E' opens Export modal, 'Q' closes it
    app.handle_key(key(KeyCode::Char('E')));
    assert!(matches!(app.modal, Modal::Export(_)));
    app.handle_key(key(KeyCode::Char('Q')));
    assert!(matches!(app.modal, Modal::None));

    // 'Q' quits cleanly
    app.handle_key(key(KeyCode::Char('Q')));
    assert!(app.should_quit);
}

#[test]
fn portrait_zoom_fills_wide_pane_and_mouse_pan_is_1_to_1() {
    use ratatui::layout::Rect;
    use sn_tui::tui::app::{mouse_pan_delta, zoom_crop_dimensions};

    // Portrait 1920x2560 note inside a wide 120x45 cell pane with 10x20 font (1200x900 px)
    let pane = Rect::new(0, 0, 120, 45);
    let font = (10, 20);

    // At 1.5x zoom: crop should expand horizontally to use the full 1920 width
    // instead of shrinking to 1920 / 1.5 = 1280.
    let (cw15, ch15) = zoom_crop_dimensions(1920, 2560, 1.5, pane, font);
    assert_eq!(cw15, 1920);
    assert_eq!(ch15, 1707);

    // At 2.5x zoom: crop aspect ratio matches the 4:3 wide pane (1200:900)
    let (cw25, ch25) = zoom_crop_dimensions(1920, 2560, 2.5, pane, font);
    assert_eq!(cw25, 1365);
    assert_eq!(ch25, 1024);

    // Verify 1:1 cursor tracking: dragging 120 columns (full pane width) should shift
    // the crop window by exactly crop_w image pixels!
    let (d_pan_x, _) = mouse_pan_delta(120, 0, 1920, 2560, 2.5, pane, font);
    let max_x = (1920 - cw25) as f32;
    let shifted_px = (-d_pan_x * max_x).round() as u32;
    assert!((shifted_px as i32 - cw25 as i32).abs() <= 2);
}
