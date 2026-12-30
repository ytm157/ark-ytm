// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

// Arke-ytm fork, added 2026-12-30.

//! Drive the same sidebar, drop targets and focused Delete key as the user.
use super::favorites::{bounds, click, drag_to, drawn, refresh, window};
use super::kit::key;
use super::*;

fn press(cx: &mut VisualTestContext, selector: &str) {
    let center = bounds(cx, selector).center();
    click(cx, center);
}

#[gpui::test]
fn virtual_folders_create_rename_and_confirm_branch_removal(cx: &mut TestAppContext) {
    let (_ws, cx) = window(cx);
    press(cx, "vf-button-+");
    cx.simulate_input("Work");
    key(cx, "enter");
    press(cx, "vf-node-1");
    assert!(drawn(cx, "vf-node-1"));
    press(cx, &format!("vf-button-{}", t!("menu.rename")));
    assert!(drawn(cx, "vf-inline-name"));
    cx.simulate_input("Projects");
    key(cx, "enter");
    press(cx, &format!("vf-button-{}", t!("vf.sub")));
    cx.simulate_input("Specs");
    key(cx, "enter");
    assert!(drawn(cx, "vf-node-2"));
    key(cx, "escape");
    press(cx, "vf-node-1");
    let delete = format!("vf-button-{}", t!("vf.del"));
    press(cx, &delete);
    press(cx, &format!("vf-button-{}", t!("confirm.cancel")));
    assert!(drawn(cx, "vf-node-2"));
    press(cx, &delete);
    press(cx, &delete);
    assert!(!drawn(cx, "vf-node-1"));
    assert!(!drawn(cx, "vf-node-2"));
}

#[gpui::test]
fn virtual_folders_replace_the_active_list_and_navigate_in_place(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx);
    let view = ws.update(cx, |ws, _| ws.active_view().clone());
    let paper = bounds(cx, "paper");
    press(cx, "vf-button-+");
    cx.simulate_input("Media");
    key(cx, "enter");
    press(cx, "vf-node-1");
    let pane = bounds(cx, "vf-pane");
    assert!(pane.left() >= paper.left() && pane.right() <= paper.right());
    assert!(pane.left() >= bounds(cx, "vf-node-1").right());
    assert!(drawn(cx, "vf-col-0") && drawn(cx, "vf-col-4"));
    assert_eq!(
        view.read_with(cx, |v, _| v.tab_title().to_string()),
        "Media"
    );
    press(cx, &format!("vf-button-{}", t!("vf.sub")));
    assert!(bounds(cx, "vf-child-2").contains(&bounds(cx, "vf-inline-name").center()));
    assert!(!drawn(cx, "vf-save") && !drawn(cx, "vf-cancel"));
    cx.simulate_input("Photos");
    key(cx, "enter");
    assert!(drawn(cx, "vf-child-2"));
    assert!(!drawn(cx, "vf-inline-name"));
    assert_eq!(
        view.read_with(cx, |v, _| v.tab_title().to_string()),
        "Media"
    );
    key(cx, "enter");
    assert_eq!(
        view.read_with(cx, |v, _| v.tab_title().to_string()),
        "Photos"
    );
    press(cx, "vf-crumb-1");
    let at = bounds(cx, "vf-child-2").center();
    super::kit::double_click_at(cx, at);
    refresh(cx);
    assert!(drawn(cx, "vf-crumb-2"));
    press(cx, &format!("vf-button-{}", t!("nav.up")));
    assert!(drawn(cx, "vf-child-2"));
    assert!(!drawn(cx, "vf-crumb-2"));
    key(cx, "down");
    key(cx, "enter");
    assert!(drawn(cx, "vf-crumb-2"));
    view.update(cx, |v, cx| {
        v.navigate(std::path::PathBuf::from(r"C:\w"), NavKind::New, cx);
    });
    refresh(cx);
    assert!(!drawn(cx, "vf-pane"));
    assert!(drawn(cx, "name:a"));
}

#[cfg(windows)]
#[gpui::test]
fn virtual_folders_drop_and_delete_only_touch_the_reference(cx: &mut TestAppContext) {
    let (_ws, cx) = window(cx);
    press(cx, "vf-button-+");
    cx.simulate_input("Projects");
    key(cx, "enter");
    press(cx, "vf-node-1");
    assert!(drawn(cx, "vf-pane"));
    assert!(!drawn(cx, "name:a"));
    press(cx, &format!("vf-button-{}", t!("nav.back")));
    press(cx, &format!("vf-button-{}", t!("nav.back")));
    assert!(!drawn(cx, "vf-pane"));
    for _ in 0..2 {
        let dest = bounds(cx, "vf-node-1").center();
        drag_to(cx, "a", dest);
    }
    press(cx, "vf-node-1");
    assert!(!drawn(cx, "vf-link-1"));
    press(cx, "vf-link-0");
    press(cx, &format!("vf-button-{}", t!("vf.alias")));
    cx.simulate_input("Alias");
    key(cx, "enter");
    press(cx, "vf-link-0");
    key(cx, "delete");
    refresh(cx);
    assert!(!drawn(cx, "vf-link-0"));
    assert!(drawn(cx, "vf-pane"));
    press(cx, &format!("vf-button-{}", t!("nav.back")));
    assert!(drawn(cx, "name:a"));
}

fn right_click(cx: &mut VisualTestContext, selector: &str) {
    let at = bounds(cx, selector).center();
    super::kit::right_click_at(cx, at);
    refresh(cx);
}

#[gpui::test]
fn virtual_folders_have_independent_resizable_headers_and_distinct_children(
    cx: &mut TestAppContext,
) {
    use crate::prefs::Col;
    use gpui::{Modifiers, MouseButton, point, px};
    let (_ws, cx) = window(cx);
    press(cx, "vf-button-+");
    cx.simulate_input("Projects");
    key(cx, "enter");
    press(cx, "vf-node-1");
    press(cx, "vf-crumb-0");
    assert!(drawn(cx, "vf-kind"));
    let old = crate::prefs::width(Col::Modified);
    let width = bounds(cx, "vf-col-1").size.width;
    let id = format!("col-resize-{}", Col::Modified as usize);
    let start = bounds(cx, &id).center();
    let end = start + point(px(36.), px(0.));
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::none());
    refresh(cx);
    assert_eq!(bounds(cx, "vf-col-1").size.width, width + px(36.));
    assert_eq!(crate::prefs::width(Col::Modified), old);
    right_click(cx, "vf-child-1");
    assert!(drawn(cx, "vf-rename"));
    assert!(!drawn(cx, "vf-alias"));
    key(cx, "escape");
    right_click(cx, "vf-node-1");
    press(cx, "vf-tree-rename");
    assert!(bounds(cx, "vf-node-1").contains(&bounds(cx, "vf-inline-name").center()));
    cx.simulate_input("Releases");
    key(cx, "enter");
    assert_eq!(bounds(cx, "vf-col-1").size.width, width + px(36.));
}

#[gpui::test]
fn virtual_folders_return_to_the_right_alias_after_visiting_a_real_folder(cx: &mut TestAppContext) {
    use gpui::px;
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let target = root.join("Inbox");
    std::fs::create_dir(&target).unwrap();
    let fs = FakeFs::new();
    fs.insert_dir(root, vec![dir("Inbox")]);
    fs.insert_dir(&target, Vec::new());
    let (ws, cx) = setup_workspace_with(
        cx,
        fs,
        Arc::new(FakeShell::default()),
        root.to_str().unwrap(),
    );
    let view = ws.update(cx, |ws, _| ws.active_view().clone());
    wait_until(cx, &view, "initial folder", loaded(root.to_str().unwrap()));
    cx.simulate_resize(gpui::size(px(1200.), px(900.)));
    refresh(cx);
    press(cx, "vf-button-+");
    cx.simulate_input("Work");
    key(cx, "enter");
    press(cx, "vf-node-1");
    press(cx, &format!("vf-button-{}", t!("nav.back")));
    press(cx, &format!("vf-button-{}", t!("nav.back")));
    let dest = bounds(cx, "vf-node-1").center();
    drag_to(cx, "Inbox", dest);
    press(cx, "vf-node-1");
    right_click(cx, "vf-link-0");
    assert!(!drawn(cx, "vf-delete"));
    press(cx, "vf-alias");
    cx.simulate_input("Waiting");
    key(cx, "enter");
    assert!(target.is_dir() && !root.join("Waiting").exists());
    let at = bounds(cx, "vf-link-0").center();
    super::kit::double_click_at(cx, at);
    wait_until(cx, &view, "real folder", loaded(target.to_str().unwrap()));
    ws.update_in(cx, |ws, w, cx| ws.go_in_history(true, w, cx));
    refresh(cx);
    assert!(drawn(cx, "vf-crumb-1"));
    assert!(drawn(cx, &format!("vf-button-{}", t!("vf.alias"))));
    assert_eq!(view.read_with(cx, |v, _| v.tab_title().to_string()), "Work");
    key(cx, "f2");
    key(cx, "escape");
    press(cx, &format!("vf-button-{}", t!("nav.forward")));
    wait_until(
        cx,
        &view,
        "forward to Inbox",
        loaded(target.to_str().unwrap()),
    );
    ws.update_in(cx, |ws, w, cx| ws.go_in_history(true, w, cx));
    refresh(cx);
    assert!(drawn(cx, "vf-link-0"));
}

#[cfg(windows)]
#[gpui::test]
fn virtual_folders_edit_in_place_and_only_tip_clipped_locations(cx: &mut TestAppContext) {
    use gpui::{Modifiers, px};
    let long = "Quarterly reports of the regional branches and the board.txt";
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\w", vec![file("draft.txt", 2), file(long, 7)]);
    let shell = Arc::new(FakeShell::default());
    let (ws, cx) = setup_workspace_with(cx, fs, Arc::clone(&shell), r"C:\w");
    let view = ws.update(cx, |ws, _| ws.active_view().clone());
    wait_until(cx, &view, "load", loaded(r"C:\w"));
    cx.simulate_resize(gpui::size(px(1600.), px(900.)));
    refresh(cx);
    press(cx, "vf-button-+");
    cx.simulate_input("Reports");
    key(cx, "enter");
    press(cx, "vf-node-1");
    press(cx, &format!("vf-button-{}", t!("nav.back")));
    press(cx, &format!("vf-button-{}", t!("nav.back")));
    for name in ["draft.txt", long] {
        let dest = bounds(cx, "vf-node-1").center();
        drag_to(cx, name, dest);
    }
    press(cx, "vf-node-1");
    let name = bounds(cx, "vf-col-0");
    // Use the column's x coordinate: on a wide pane the row center can be in Location.
    let short_path = bounds(cx, "vf-location-0").center();
    let long_path = bounds(cx, "vf-location-1").center();
    let long_name = gpui::point(name.center().x, long_path.y);
    for (cell, at, clipped) in [
        ("short path", short_path, false),
        ("long name", long_name, false),
        ("long path", long_path, true),
    ] {
        cx.simulate_mouse_move(at, None, Modifiers::none());
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(800));
        refresh(cx);
        assert_eq!(drawn(cx, "tooltip-card"), clipped, "{cell}");
    }
    right_click(cx, "vf-link-0");
    press(cx, "vf-alias");
    let field = bounds(cx, "vf-inline-name");
    assert!(field.left() >= name.left() && field.right() <= name.right() + px(1.));
    assert!(bounds(cx, "vf-link-0").contains(&field.center()));
    key(cx, "ctrl-c");
    let copied = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()))
    };
    assert_eq!(copied(cx).as_deref(), Some("draft"));
    cx.simulate_input("Board");
    key(cx, "enter");
    assert!(!drawn(cx, "vf-inline-name"));
    key(cx, "f2 ctrl-a ctrl-c");
    assert_eq!(copied(cx).as_deref(), Some("Board.txt"));
    cx.simulate_input("Ignore");
    key(cx, "escape f2 ctrl-a ctrl-c");
    assert_eq!(copied(cx).as_deref(), Some("Board.txt"));
    key(cx, "backspace enter f2 ctrl-a ctrl-c");
    assert_eq!(copied(cx).as_deref(), Some("draft.txt"));
    key(cx, "escape");
    key(cx, "f2 ctrl-a");
    cx.simulate_input("Saved on click");
    key(cx, "ctrl-a ctrl-c");
    assert_eq!(copied(cx).as_deref(), Some("Saved on click"));
    key(cx, "end");
    press(cx, "vf-link-1");
    press(cx, "vf-link-0");
    key(cx, "f2 ctrl-a ctrl-c escape");
    assert_eq!(copied(cx).as_deref(), Some("Saved on click"));
    assert!(shell.ops().is_empty());
}

#[cfg(windows)]
#[gpui::test]
fn virtual_folders_follow_arke_rename_then_cut_and_paste(cx: &mut TestAppContext) {
    use gpui::px;
    cx.update(|cx| crate::tags::TagStore::init(None, None, cx));
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\w", vec![file("old.txt", 2), dir("new")]);
    fs.insert_dir(r"C:\w\new", Vec::new());
    let shell = Arc::new(FakeShell::default());
    apply_to_fake_fs(&fs, &shell);
    let (ws, cx) = setup_workspace_with(cx, fs, Arc::clone(&shell), r"C:\w");
    let view = ws.update(cx, |ws, _| ws.active_view().clone());
    wait_until(cx, &view, "load", loaded(r"C:\w"));
    cx.simulate_resize(gpui::size(px(1500.), px(900.)));
    refresh(cx);
    press(cx, "vf-button-+");
    cx.simulate_input("Work");
    key(cx, "enter");
    press(cx, "vf-node-1");
    let back = format!("vf-button-{}", t!("nav.back"));
    press(cx, &back);
    press(cx, &back);
    let to = bounds(cx, "vf-node-1").center();
    drag_to(cx, "old.txt", to);
    press(cx, "vf-node-1");
    press(cx, "vf-link-0");
    key(cx, "f2 ctrl-a");
    cx.simulate_input("Keep this name");
    key(cx, "enter");
    press(cx, &back);
    press(cx, "name:old.txt");
    key(cx, "f2 ctrl-a");
    cx.simulate_input("renamed.txt");
    key(cx, "enter");
    wait_until(cx, &view, "renamed", |v| {
        view_names(v).contains(&"renamed.txt".to_owned())
    });
    refresh(cx);
    let check = |cx: &mut VisualTestContext, expected: &str| {
        press(cx, "vf-node-1");
        press(cx, "vf-link-0");
        press(cx, &format!("vf-button-{}", t!("menu.copy_path")));
        let copied = |cx: &mut VisualTestContext| {
            cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()))
        };
        assert_eq!(copied(cx).as_deref(), Some(expected));
        key(cx, "f2 ctrl-a ctrl-c escape");
        assert_eq!(copied(cx).as_deref(), Some("Keep this name"));
        press(cx, &back);
    };
    check(cx, r"C:\w\renamed.txt");
    press(cx, "name:renamed.txt");
    key(cx, "ctrl-x");
    wait_shell_in(cx, "cut", || shell.clipboard().is_some());
    view.update(cx, |v, cx| v.navigate(r"C:\w\new".into(), NavKind::New, cx));
    wait_until(cx, &view, "target", loaded(r"C:\w\new"));
    key(cx, "ctrl-v");
    wait_shell_in(cx, "moved", || {
        shell
            .ops()
            .iter()
            .any(|op| matches!(op, FileOp::Move { .. }))
    });
    refresh(cx);
    check(cx, r"C:\w\new\renamed.txt");
}

#[gpui::test]
fn virtual_folders_new_rows_keep_unique_default_names_on_escape(cx: &mut TestAppContext) {
    let (_ws, cx) = window(cx);
    press(cx, "vf-button-+");
    assert!(bounds(cx, "vf-child-1").contains(&bounds(cx, "vf-inline-name").center()));
    key(cx, "escape");
    assert!(drawn(cx, "vf-child-1"));
    key(cx, "ctrl-shift-n");
    assert!(bounds(cx, "vf-child-2").contains(&bounds(cx, "vf-inline-name").center()));
    key(cx, "ctrl-c");
    let name = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(name, Some(format!("{} (2)", t!("ops.new_folder_name"))));
    key(cx, "escape");
    assert!(drawn(cx, "vf-child-2"));
}

#[gpui::test]
fn portable_virtual_folders_open_edit_and_restore_from_history(cx: &mut TestAppContext) {
    use crate::workspace::virtual_folders::initial_bytes;
    use gpui::px;
    // External drops from the system temp folder are intentionally refused
    // by the drop policy. Use two ordinary, automatically removed directories.
    let temp = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    let root = temp.path();
    let first = root.join("First.arkfolder");
    let second = root.join("Second.arkfolder");
    for path in [&first, &second] {
        std::fs::write(path, initial_bytes()).unwrap();
    }
    let fs = FakeFs::new();
    fs.insert_dir(
        root,
        vec![file("First.arkfolder", 1), file("Second.arkfolder", 1)],
    );
    let (ws, cx) = setup_workspace_with(
        cx,
        fs,
        Arc::new(FakeShell::default()),
        root.to_str().unwrap(),
    );
    let view = ws.update(cx, |ws, _| ws.active_view().clone());
    wait_until(cx, &view, "initial", loaded(root.to_str().unwrap()));
    cx.simulate_resize(gpui::size(px(1400.), px(800.)));
    refresh(cx);
    let at = bounds(cx, "name:First.arkfolder").center();
    super::kit::double_click_at(cx, at);
    wait_until(cx, &view, "portable root", |v| v.virtual_folder.is_some());
    refresh(cx);
    assert_eq!(
        view.read_with(cx, |v, _| v.tab_title().to_string()),
        "First"
    );
    assert!(!drawn(cx, &format!("vf-button-{}", t!("vf.del"))));
    let outside = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    let photo = root.join("inside.jpg");
    let other = outside.path().join("outside.jpg");
    let album = root.join("Album");
    std::fs::create_dir(&album).unwrap();
    std::fs::write(&photo, b"original").unwrap();
    std::fs::write(&other, b"outside").unwrap();
    let position = bounds(cx, "vf-pane").center();
    cx.simulate_event(gpui::FileDropEvent::Entered {
        position,
        paths: gpui::ExternalPaths(vec![photo.clone(), album, other, first.clone()].into()),
    });
    cx.simulate_event(gpui::FileDropEvent::Pending { position });
    cx.run_until_parked();
    cx.simulate_event(gpui::FileDropEvent::Submit { position });
    wait(cx, "only the two in-root references are saved", |_| {
        std::fs::read_to_string(&first)
            .is_ok_and(|s| s.contains("inside.jpg") && s.contains("Album"))
    });
    refresh(cx);
    assert!(drawn(cx, "vf-link-1"));
    assert!(!drawn(cx, "vf-link-2"));
    let saved = std::fs::read_to_string(&first).unwrap();
    assert!(!saved.contains("outside.jpg") && !saved.contains("First.arkfolder"));
    assert_eq!(std::fs::read(photo).unwrap(), b"original");
    press(cx, &format!("vf-button-{}", t!("vf.sub")));
    cx.simulate_input("Travel");
    key(cx, "enter");
    assert!(drawn(cx, "vf-child-2"));
    view.update(cx, |v, cx| v.open_file_elsewhere(second.clone(), cx));
    wait_until(cx, &view, "second catalog", |v| v.tab_title() == "Second");
    refresh(cx);
    assert!(!drawn(cx, "vf-child-2"));
    ws.update_in(cx, |ws, w, cx| ws.go_in_history(true, w, cx));
    wait_until(cx, &view, "first catalog", |v| v.tab_title() == "First");
    // Check durable state separately from the frame that presents it.
    let saved = std::fs::read_to_string(first).unwrap();
    assert!(saved.contains("Travel"), "catalog read after Back: {saved}");
    super::kit::draw_until(cx, "restored virtual subfolder", |cx| {
        drawn(cx, "vf-child-2")
    });
    assert!(drawn(cx, "vf-child-2"));
    assert_eq!(std::fs::read(second).unwrap(), initial_bytes());
}

#[gpui::test]
fn portable_virtual_folders_create_with_a_unique_name_and_valid_template(cx: &mut TestAppContext) {
    use crate::workspace::virtual_folders::initial_bytes;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let stem = t!("vf.file");
    let first = format!("{stem}.arkfolder");
    let second = format!("{stem} (2).arkfolder");
    let fs = FakeFs::new();
    fs.insert_dir(root, vec![file(&first, 1)]);
    let shell = Arc::new(FakeShell::default());
    apply_to_fake_fs(&fs, &shell);
    let (view, cx) = setup(
        cx,
        Arc::clone(&fs),
        Arc::clone(&shell),
        root.to_str().unwrap(),
    );
    wait_until(cx, &view, "initial", loaded(root.to_str().unwrap()));
    wait_watcher(&fs, root);
    super::right_click(&view, cx, None);
    run_command(&view, cx, MenuCommand::NewVirtualFolder);
    wait_until(cx, &view, "rename portable file", |v| {
        v.renaming.as_ref().is_some_and(|r| *r.name == second)
    });
    assert_eq!(
        *shell.filled.lock(),
        [(
            root.join(&second),
            crate::shell::NewFill::Data(initial_bytes())
        )]
    );
}

#[gpui::test]
fn virtual_folders_clipboard_layout_and_video_ranges(cx: &mut TestAppContext) {
    use crate::workspace::virtual_folders::initial_bytes;
    use gpui::px;
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let video = root.join("Clip.mp4");
    let a = root.join("A.arkfolder");
    let b = root.join("B.arkfolder");
    for path in [&a, &b] {
        std::fs::write(path, initial_bytes()).unwrap();
    }
    std::fs::write(&video, b"original").unwrap();
    let fs = FakeFs::new();
    fs.insert_dir(
        root,
        vec![
            file("A.arkfolder", 1),
            file("B.arkfolder", 1),
            file("Clip.mp4", 8),
        ],
    );
    let shell = Arc::new(FakeShell::default());
    let (ws, cx) = setup_workspace_with(cx, fs, Arc::clone(&shell), root.to_str().unwrap());
    let view = ws.update(cx, |ws, _| ws.active_view().clone());
    wait_until(cx, &view, "initial", loaded(root.to_str().unwrap()));
    cx.simulate_resize(gpui::size(px(1450.), px(880.)));
    refresh(cx);
    press(cx, "name:Clip.mp4");
    key(cx, "ctrl-x");
    wait(cx, "real cut", |_| {
        shell.clipboard.lock().as_ref().is_some_and(|(v, _)| v.cut)
    });
    view.update(cx, |v, c| v.open_file_elsewhere(a.clone(), c));
    wait_until(cx, &view, "first", |v| v.tab_title() == "A");
    refresh(cx);
    key(cx, "ctrl-v");
    wait(cx, "paste reference", |_| {
        std::fs::read_to_string(&a).is_ok_and(|s| s.contains("Clip.mp4"))
    });
    refresh(cx);
    assert!(drawn(cx, "vf-link-0"));
    press(cx, &format!("vf-button-{}", t!("ctx.view_list")));
    assert!(!drawn(cx, "vf-col-0"));
    assert!(drawn(cx, "vf-link-0"));
    press(cx, &format!("vf-button-{}", t!("ctx.view_icons")));
    assert!(drawn(cx, "vf-link-0"));
    press(cx, &format!("vf-button-{}", t!("ctx.view_details")));
    assert!(drawn(cx, "vf-col-0"));
    press(cx, &format!("vf-button-{}", t!("settings.sort_by")));
    press(cx, "vf-sort-2");
    press(cx, "vf-link-0");
    key(cx, "f2 ctrl-a");
    cx.simulate_input("Excerpt");
    key(cx, "enter");
    right_click(cx, "vf-link-0");
    assert!(drawn(cx, "vf-properties") && drawn(cx, "vf-copy-ref"));
    press(cx, "vf-ranges");
    cx.simulate_input("1-3,5-7.25");
    key(cx, "enter");
    wait(cx, "save ranges", |_| {
        std::fs::read_to_string(&a).is_ok_and(|s| s.contains("7250"))
    });
    refresh(cx);
    check_segments(cx, &view, &shell);
    key(cx, "ctrl-c");
    wait(cx, "copy, never move originals", |_| {
        shell
            .clipboard
            .lock()
            .as_ref()
            .is_some_and(|(v, _)| !v.cut && v.paths.as_slice() == std::slice::from_ref(&video))
    });
    view.update(cx, |v, c| v.open_file_elsewhere(b.clone(), c));
    wait_until(cx, &view, "second", |v| v.tab_title() == "B");
    refresh(cx);
    press(cx, &format!("vf-button-{}", t!("ctx.paste")));
    wait(cx, "copy reference with properties", |_| {
        std::fs::read_to_string(&b).is_ok_and(|s| s.contains("7250") && s.contains("Excerpt"))
    });
    assert_eq!(std::fs::read(&video).unwrap(), b"original");
    assert!(std::fs::read_to_string(a).unwrap().contains("Excerpt"));
    press(cx, &format!("vf-button-{}", t!("ctx.split_on")));
    assert_eq!(ws.read_with(cx, |s, _| s.pane_views().len()), 2);
}

fn check_segments(cx: &mut VisualTestContext, view: &Entity<Explorer>, shell: &FakeShell) {
    use crate::video_host::{Command, Report};
    key(cx, "enter");
    let sent = |cmd: Command| shell.videos.commands().contains(&(1, cmd));
    wait_until(cx, view, "first seek", |_| {
        sent(Command::Seek { seconds: 1. }) && sent(Command::Play)
    });
    shell.videos.report(
        1,
        Report::Position {
            session: 1,
            position: 3.,
        },
    );
    wait_until(cx, view, "skip gap", |_| {
        sent(Command::Seek { seconds: 5. })
    });
    shell.videos.report(
        1,
        Report::Position {
            session: 1,
            position: 7.25,
        },
    );
    wait_until(cx, view, "stop at end", |_| sent(Command::Pause));
    key(cx, "escape");
    assert!(!view.read_with(cx, |v, _| v.quick_look.open));
}
