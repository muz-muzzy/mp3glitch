//! Scripted frames use neither a window nor the user's config/clipboard.
use super::*;
use rust_glass::input::Event;

fn editor() -> Editor {
    let tools = Tools {
        ffmpeg: None,
        sox: None,
        path_env: Default::default(),
    };
    Editor::with_inputs(Arc::new(|| {}), Settings::default(), tools, vec![])
}
fn src(id: u64) -> Arc<Source> {
    Arc::new(make_source(id, image::RgbImage::new(40, 20)))
}
#[test]
fn newest_load_wins_even_if_old_load_finishes_last() {
    let mut e = editor();
    e.layers.cur_mut().params.codec = Codec::None;
    e.next_source_id = 3;
    e.msg_tx.send(Msg::Loaded(src(2), "new".into())).unwrap();
    e.msg_tx.send(Msg::Loaded(src(1), "old".into())).unwrap();
    e.msg_tx.send(Msg::LoadFailed(1, "stale error".into())).unwrap();
    e.poll();
    assert_eq!(e.src_name, "new");
    assert!(!e.is_error);
    assert!(!e.history.can_undo());
}
#[test]
fn mask_move_is_one_shot_and_history_detaches_painted_pixels() {
    let mut e = editor();
    e.tool = MaskTool::Brush;
    assert!(e.begin_mask(Point::new(0.5, 0.5), 40, 20, false));
    e.end_mask(40, 20, false, false);
    e.commit_history();
    let mask = e.layers.cur().mask.clone();
    let Shape::Bitmap(start) = mask.shape.clone() else {
        panic!()
    };
    e.move_mask = true;
    e.mdrag = Some(MaskDrag::MoveBitmap {
        start,
        origin: Point::new(0.5, 0.5),
    });
    assert!(e.drag_mask(Point::new(0.9, 0.9), 40, 20, false, false));
    e.end_mask(40, 20, false, false);
    assert!(!e.move_mask && e.mdrag.is_none());
    e.commit_history();
    assert!(e.undo());
    assert!(e.layers.cur().mask == mask);
    assert!(e.redo());
    assert!(e.layers.cur().mask != mask);
}
#[test]
fn narrow_zones_and_preset_roundtrip() {
    let mut rng = Rng(15);
    for shape in [ZoneShape::Crack, ZoneShape::Bars] {
        let cfg = RandCfg {
            zones: true,
            shape,
            zone_count: 4,
            ..Default::default()
        };
        let mut id = 1;
        let layers = Layers {
            list: random_zones(&mut rng, RandMode::Balanced, &cfg, (8192, 2), &mut id, &|i| {
                i.to_string()
            }),
            active: 0,
        };
        let p = Preset::from_layers("narrow", &layers);
        let json = serde_json::to_string(&p).unwrap();
        let restored = serde_json::from_str::<Preset>(&json).unwrap().to_layers(&mut id);
        assert_eq!(layers.list.len(), restored.list.len());
        for (a, b) in layers.list.iter().zip(restored.list) {
            assert!(a.mask == b.mask);
        }
    }
}
#[test]
fn old_settings_and_preset_unknown_keys_survive() {
    let s: Settings =
        serde_json::from_str(r#"{"shortcuts":{"randomize":{"key":"OpenBracket","cmd":true}},"theme":"light"}"#)
            .unwrap();
    assert_eq!(s.shortcut(Action::Randomize).key, "OpenBracket");
    assert!(!s.theme.is_dark(true));
    let mut ps: Vec<Preset> =
        serde_json::from_str(r#"[{"name":"legacy","bitrate":"21k","pix_fmt":"rgb24","rate":17500,"future":42}]"#)
            .unwrap();
    let layers = ps[0].to_layers(&mut 0);
    upsert_preset(&mut ps, "legacy", &layers);
    let obj = serde_json::to_value(&ps[0]).unwrap();
    assert_eq!(obj["future"], 42);
    assert!(obj.get("layers").is_none());
}
#[test]
fn undo_does_not_fork_unchanged_preset_data() {
    let mut e = editor();
    for shift in 1..=128 {
        e.layers.cur_mut().params.shift = shift;
        e.commit_history();
    }
    assert_eq!(e.history.stack.len(), HISTORY_MAX);
    assert!(e.history.stack.iter().all(|sn| Arc::ptr_eq(&sn.presets, &e.presets)));
    assert!(e.undo());
    e.layers.cur_mut().params.shift = 987;
    e.commit_history();
    assert!(!e.history.can_redo());
}
#[test]
fn scheduled_render_never_saves_stale_pixels() {
    let mut e = editor();
    let s = src(1);
    e.src = Some(s.clone());
    e.result = Some((0, s.full.clone()));
    assert!(e.current_full().is_some());
    e.schedule();
    assert!(e.debounce.is_some());
    assert!(e.current_full().is_none());
    e.msg_tx.send(Msg::WorkerFailed("failed".into())).unwrap();
    e.poll();
    assert!(!e.busy);
}
#[test]
fn native_panels_dialogs_and_canvas_input() {
    let mut e = editor();
    let s = src(1);
    e.src = Some(s.clone());
    e.result = Some((0, s.full.clone()));
    e.scope = Some(Arc::new(Scope::compute(&s.full.data, Some(&[2, 4, 8]))));
    e.compare = true;
    let mut shell = Shell {
        editor: Some(e),
        ..Default::default()
    };
    let mut ctx = Context::new();
    ctx.theme.control_height = 29.;
    ctx.theme.spacing = 6.;
    let mut t = 0.;
    let mut frame = |shell: &mut Shell, size: Vec2, events: &[Event]| {
        t += 1. / 60.;
        ctx.begin_frame(size, 1., t, events);
        shell.update(&mut ctx, &FrameInfo::default());
        ctx.end_frame();
    };
    let large = vec2(1360., 860.);
    for _ in 0..4 {
        frame(&mut shell, large, &[]);
    }
    frame(
        &mut shell,
        large,
        &[Event::PointerMoved(vec2(550., 360.)), Event::Scroll(vec2(20., 0.))],
    );
    assert!(!shell.editor.as_ref().unwrap().fit);
    let before = shell.canvas.zoom;
    frame(&mut shell, large, &[Event::Pinch(1.2)]);
    assert!(shell.canvas.zoom > before);
    frame(&mut shell, large, &[Event::MiddleDown]);
    frame(&mut shell, large, &[Event::PointerMoved(vec2(580., 375.))]);
    frame(&mut shell, large, &[Event::MiddleUp]);
    frame(&mut shell, large, &[Event::Key(Key::F(6))]);
    assert!(shell.focus_mode);
    frame(&mut shell, large, &[Event::Key(Key::Escape)]);
    assert!(!shell.focus_mode);
    for k in 0..3 {
        let e = shell.editor.as_mut().unwrap();
        e.settings_open = k == 0;
        e.rand_open = k == 1;
        e.anim_open = k == 2;
        for size in [large, vec2(450., 280.)] {
            for _ in 0..4 {
                frame(&mut shell, size, &[]);
            }
        }
    }
}

/// Exercise the real GPU pipelines without a window, screenshots or pixel dumps.
#[test]
fn native_gpu_frames() {
    let mut host = match rust_glass::headless::Headless::new(900, 560, 1.) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("GPU unavailable, skipping native frames: {e}");
            return;
        }
    };
    let mut e = editor();
    let s = src(1);
    e.src = Some(s.clone());
    e.result = Some((0, s.full.clone()));
    e.layers.cur_mut().mask.shape = Shape::Bitmap(Arc::new(Bitmap::filled(8, 4, 255)));
    e.compare = true;
    let mut app = Shell {
        editor: Some(e),
        ..Default::default()
    };
    host.step(&mut app, 1. / 60., &[]);
    let e = app.editor.as_mut().unwrap();
    e.nearest = true;
    e.result = Some((1, s.full.clone()));
    e.layers.cur_mut().mask.invert = true;
    host.step(
        &mut app,
        1. / 60.,
        &[Event::PointerMoved(vec2(490., 315.)), Event::Pinch(1.5)],
    );
    assert!(app.canvas.zoom.is_finite() && app.canvas.zoom > 0.);
}

/// Optional integration check for developer machines with the system codecs installed.
#[test]
fn external_codecs_and_animation_exports() {
    let path_env = std::env::var_os("PATH").unwrap_or_default();
    let dirs: Vec<_> = std::env::split_paths(&path_env).collect();
    let tools = Tools {
        ffmpeg: find_tool(&dirs, "ffmpeg"),
        sox: find_tool(&dirs, "sox"),
        path_env,
    };
    if !tools.missing().is_empty() {
        eprintln!("System ffmpeg/sox not installed; skipping codec integration");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let src = Arc::new(make_source(
        7,
        image::RgbImage::from_fn(96, 64, |x, y| image::Rgb([x as u8, y as u8, (x + y) as u8])),
    ));
    let mut ls = Layers::single(1, Params::default());
    for codec in [Codec::Mp3, Codec::Opus, Codec::Aac] {
        let p = &mut ls.cur_mut().params;
        p.codec = codec;
        let fmt = PixFmt::parse(&p.pix_fmt).unwrap();
        let dec = decode_stage(
            &src.full,
            Some(fmt),
            p,
            &["gain".to_owned(), "-1".to_owned()],
            &tools,
            dir.path(),
            &|| Ok(()),
            false,
        )
        .unwrap();
        assert_eq!(dec.len(), fmt.frame_len(96, 64));
    }
    ls.cur_mut().params.codec = Codec::None;
    for format in [AnimFormat::Gif, AnimFormat::Mp4] {
        let cfg = AnimCfg {
            format,
            frames: 16,
            open_when_done: false,
            ..Default::default()
        };
        let job = spawn(
            tools.clone(),
            src.clone(),
            ls.list.clone(),
            cfg,
            dir.path().to_owned(),
            Arc::new(|| {}),
        );
        match job.rx.recv_timeout(std::time::Duration::from_secs(30)).unwrap() {
            AnimMsg::Done(path) => {
                assert_eq!(job.progress.load(Ordering::Relaxed), 16);
                let decoded = load_source(8, &path, &tools).unwrap();
                assert_eq!((decoded.full.w, decoded.full.h), (96, 64));
            }
            AnimMsg::Failed(err) => panic!("{err}"),
            AnimMsg::Cancelled => panic!("unexpected cancellation"),
        }
    }
}

#[test]
fn output_queue_writes_both_formats_without_clobbering() {
    let tmp = tempfile::tempdir().unwrap();
    let mut e = editor();
    e.settings.save_dir = tmp.path().to_string_lossy().into_owned();
    e.result = Some((0, src(1).full.clone()));
    for png in [false, true, true] {
        e.settings.export_png = png;
        e.save_result();
    }
    let until = Instant::now() + std::time::Duration::from_secs(5);
    while e.writes.pending > 0 && Instant::now() < until {
        e.poll();
        std::thread::yield_now();
    }
    assert_eq!(e.writes.pending, 0);
    assert!(!e.is_error, "{}", e.status);
    let mut ext = Vec::new();
    for file in fs::read_dir(tmp.path()).unwrap() {
        let path = file.unwrap().path();
        assert_eq!(image::image_dimensions(&path).unwrap(), (40, 20));
        ext.push(path.extension().unwrap().to_string_lossy().into_owned());
    }
    ext.sort();
    assert_eq!(ext, ["jpg", "png", "png"]);
}

#[test]
fn canvas_right_click_does_not_pan_and_drag_does_not_open_menu() {
    let mut e = editor();
    e.src = Some(src(9));
    let mut canvas = canvas::Canvas::default();
    let mut ctx = Context::new();
    let mut t = 0.;
    let mut frame = |e: &mut Editor, ev: &[Event]| {
        t += 1. / 60.;
        ctx.begin_frame(vec2(800., 600.), 1., t, ev);
        let screen = ctx.screen;
        canvas.show(&mut ctx, e, screen, false);
        ctx.end_frame();
    };
    frame(&mut e, &[]);
    frame(&mut e, &[Event::PointerMoved(vec2(300., 200.)), Event::SecondaryDown]);
    frame(&mut e, &[Event::PointerMoved(vec2(335., 200.)), Event::SecondaryUp]);
    assert!(!e.fit);
    e.fit = true;
    frame(&mut e, &[Event::SecondaryDown]);
    frame(&mut e, &[Event::PointerMoved(vec2(336., 201.))]);
    frame(&mut e, &[Event::SecondaryUp]);
    assert!(e.fit);
}
