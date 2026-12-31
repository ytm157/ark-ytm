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

#[gpui::test]
fn virtual_folders_up_in_inactive_pane_stays_with_its_document(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let source = root.join("Archive.arkfolder");
    std::fs::write(&source, crate::workspace::virtual_folders::initial_bytes()).unwrap();
    let other = root.join("Other");
    let below = other.join("Below");
    let fs = FakeFs::new();
    fs.insert_dir(root, vec![file("Archive.arkfolder", 1), dir("Other")]);
    fs.insert_dir(&other, vec![dir("Below")]);
    fs.insert_dir(&below, vec![]);
    let (ws, cx) = setup_workspace_with(
        cx,
        fs,
        Arc::new(FakeShell::default()),
        root.to_str().unwrap(),
    );
    let left = ws.update(cx, |ws, _| ws.active_view().clone());
    wait_until(cx, &left, "root", loaded(root.to_str().unwrap()));
    cx.simulate_resize(gpui::size(gpui::px(1500.), gpui::px(850.)));
    left.update(cx, |v, cx| v.open_file_elsewhere(source.clone(), cx));
    wait_until(cx, &left, "document", |v| v.virtual_folder.is_some());
    let right = ws.update_in(cx, |ws, w, cx| {
        ws.split(0, other.clone(), w, cx);
        ws.active_view().clone()
    });
    wait_until(cx, &right, "right", loaded(other.to_str().unwrap()));
    right.update(cx, |v, cx| v.navigate(below.clone(), NavKind::New, cx));
    wait_until(
        cx,
        &right,
        "right has its own history",
        loaded(below.to_str().unwrap()),
    );
    refresh(cx);
    press(cx, &format!("vf-button-{}", t!("nav.up")));
    wait_until(cx, &left, "document parent", loaded(root.to_str().unwrap()));
    refresh(cx);
    assert!(
        right.read_with(cx, |v, _| loaded(below.to_str().unwrap())(v)
            && v.display_path() == Some(below.as_path()))
    );
    assert!(left.read_with(cx, |v, _| v.selection.contains("Archive.arkfolder")));
}

fn drag_virtual(cx: &mut VisualTestContext, selector: &str) {
    use gpui::{Modifiers, MouseButton};
    let source = bounds(cx, selector);
    super::favorites::pick_up(cx, source);
    let to = bounds(cx, "pin-list-label").center();
    cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::none());
    refresh(cx);
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    refresh(cx);
}

#[gpui::test]
fn virtual_folders_heading_toggles_without_replacing_the_open_root(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx);
    let view = ws.update(cx, |ws, _| ws.active_view().clone());
    press(cx, "vf-button-+");
    cx.simulate_input("Projects");
    key(cx, "enter");
    press(cx, "vf-child-1");
    let panel = view.read_with(cx, |v, _| v.virtual_folder.as_ref().unwrap().panel.clone());
    assert!(drawn(cx, "vf-node-1"));
    for _ in 0..2 {
        press(cx, "vf-heading");
        assert!(!drawn(cx, "vf-node-1"));
        assert!(drawn(cx, "vf-child-1"));
        press(cx, "vf-heading");
        assert!(drawn(cx, "vf-node-1"));
        assert!(drawn(cx, "vf-child-1"));
        assert!(view.read_with(cx, |v, _| v.virtual_folder.as_ref().unwrap().panel == panel));
    }
}

#[gpui::test]
fn virtual_folders_tree_and_favorites_distinguish_identical_node_ids(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let fs = FakeFs::new();
    for title in ["Alpha", "Beta"] {
        let data = serde_json::json!({"version":1,"data":{"next":3,"folders":{
            "1":{"name":"root","parent":null,"links":[]},
            "2":{"name":"Branch","parent":1,"links":[]},
            "3":{"name":format!("{title} leaf"),"parent":2,"links":[]}
        }}});
        std::fs::write(root.join(format!("{title}.arkfolder")), data.to_string()).unwrap();
    }
    fs.insert_dir(
        root,
        vec![
            file("Alpha.arkfolder", 1),
            file("Beta.arkfolder", 1),
            dir("Other"),
        ],
    );
    let (ws, cx) = setup_workspace_with(
        cx,
        fs,
        Arc::new(FakeShell::default()),
        root.to_str().unwrap(),
    );
    let view = ws.update(cx, |ws, _| ws.active_view().clone());
    wait_until(cx, &view, "listed", loaded(root.to_str().unwrap()));
    cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(950.)));
    super::kit::change(cx, |st| st.pinned = vec![root.join("Other")]);
    refresh(cx);
    press(cx, "vf-heading");
    assert!(drawn(cx, "vf-link-0") && drawn(cx, "vf-link-1"));
    press(cx, "vf-link-0");
    key(cx, "ctrl-shift-c");
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(
        copied,
        Some(root.join("Alpha.arkfolder").display().to_string())
    );
    for ix in 0..2 {
        press(cx, &format!("vf-file-fold-{ix}-1"));
        let leaf = format!("vf-file-{ix}-3");
        super::kit::draw_until(cx, "portable children", |cx| drawn(cx, &leaf));
        drag_virtual(cx, &leaf);
        assert!(drawn(cx, &format!("vf-favorite-{ix}")));
    }
    press(cx, "vf-file-fold-0-2");
    assert!(!drawn(cx, "vf-file-0-3") && drawn(cx, "vf-file-1-3"));
    press(cx, "vf-favorite-0");
    wait_until(cx, &view, "beta", |v| v.tab_title() == "Beta leaf");
    refresh(cx);
    press(cx, "vf-favorite-1");
    wait_until(cx, &view, "alpha", |v| v.tab_title() == "Alpha leaf");
    refresh(cx);
    press(cx, "vf-unpin-0");
    assert!(!drawn(cx, "vf-favorite-1"));
    assert!(drawn(cx, "vf-file-1-3"));
}

#[gpui::test]
fn virtual_folders_only_walk_visible_rows_until_scrolled_or_sorted(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let source = root.join("Media.arkfolder");
    let fs = FakeFs::new();
    // Only the virtual list sees these directories, so physical list reads cannot
    // populate the shared size cache before we check the viewport.
    fs.insert_dir(root, vec![file("Media.arkfolder", 1)]);
    let links: Vec<_> = (0..100)
        .map(|i| {
            let name = format!("Album{i:02}");
            std::fs::create_dir(root.join(&name)).unwrap();
            fs.insert_dir(root.join(&name), vec![file("photo.jpg", 1024)]);
            serde_json::json!({"path":name})
        })
        .collect();
    let data = serde_json::json!({"version":1,"data":{"next":1,"folders":{
        "1":{"name":"root","parent":null,"links":links}
    }}});
    std::fs::write(&source, data.to_string()).unwrap();
    let (ws, cx) = setup_workspace_with(
        cx,
        Arc::clone(&fs),
        Arc::new(FakeShell::default()),
        root.to_str().unwrap(),
    );
    let view = ws.update(cx, |ws, _| ws.active_view().clone());
    wait_until(cx, &view, "listed", loaded(root.to_str().unwrap()));
    cx.simulate_resize(gpui::size(gpui::px(1500.), gpui::px(750.)));
    super::kit::change(cx, |st| st.folder_sizes = true);
    view.update(cx, |v, cx| v.open_file_elsewhere(source.clone(), cx));
    wait_until(cx, &view, "media", |v| v.virtual_folder.is_some());
    let reads = |i| fs.listings_of(&root.join(format!("Album{i:02}")));
    super::kit::draw_until(cx, "first visible folder", |_| reads(0) > 0);
    refresh(cx);
    assert_eq!(reads(50), 0);
    assert_eq!(reads(99), 0);

    let position = bounds(cx, "vf-link-0").center();
    cx.simulate_event(gpui::ScrollEvent {
        position,
        delta: gpui::ScrollDelta::Lines(gpui::point(0., -10000.)),
        ..gpui::ScrollEvent::default()
    });
    super::kit::draw_until(cx, "last visible folder", |_| reads(99) > 0);
    assert_eq!(reads(50), 0);
    press(cx, "vf-col-3");
    super::kit::draw_until(cx, "size sort", |_| (0..100).all(|i| reads(i) > 0));
    assert!((0..100).all(|i| reads(i) == 1));
}

#[gpui::test]
fn virtual_folders_size_and_tag_use_the_real_directory_not_the_alias(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let folder = root.join("Original");
    std::fs::create_dir(&folder).unwrap();
    let source = root.join("Media.arkfolder");
    let data = serde_json::json!({"version":1,"data":{"next":1,"folders":{
        "1":{"name":"root","parent":null,"links":[{"path":"Original","alias":"Alias"}]}
    }}});
    std::fs::write(&source, data.to_string()).unwrap();
    let fs = FakeFs::new();
    fs.insert_dir(root, vec![file("Media.arkfolder", 1), dir("Original")]);
    fs.insert_dir(&folder, vec![file("photo.jpg", 1024), dir("Nested")]);
    fs.insert_dir(folder.join("Nested"), vec![file("other.png", 2048)]);
    let (ws, cx) = setup_workspace_with(
        cx,
        fs,
        Arc::new(FakeShell::default()),
        root.to_str().unwrap(),
    );
    let view = ws.update(cx, |ws, _| ws.active_view().clone());
    wait_until(cx, &view, "listed", loaded(root.to_str().unwrap()));
    cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(900.)));
    super::kit::change(cx, |st| {
        st.tags_on = true;
        st.folder_sizes = true;
        st.status_chip = true;
    });
    view.update(cx, |v, cx| v.open_file_elsewhere(source.clone(), cx));
    wait_until(cx, &view, "media", |v| v.virtual_folder.is_some());
    let size = format!(
        "size:{}:{}",
        folder.display(),
        arke_core::format::format_size_column(3072)
    );
    super::kit::draw_until(cx, "recursive folder size", |cx| drawn(cx, &size));
    press(cx, "vf-link-0");
    assert!(drawn(cx, "status-row-selection") && drawn(cx, "tag-pile"));
    right_click(cx, "vf-link-0");
    press(cx, "vf-tags");
    cx.simulate_input("Reviewed");
    key(cx, "enter");
    refresh(cx);
    cx.update(|_, cx| {
        let store = crate::tags::TagStore::global(cx).read(cx);
        let tags = store.items();
        assert_eq!(tags.of(&arke_core::path::key(&folder)).len(), 1);
        assert!(tags.of(&arke_core::path::key(&source)).is_empty());
        assert!(
            tags.of(&arke_core::path::key(&root.join("Alias")))
                .is_empty()
        );
    });
    assert!(drawn(cx, "tag-mark-0"));
    assert_eq!(std::fs::read_to_string(&source).unwrap(), data.to_string());
}

#[gpui::test]
fn virtual_folders_global_favorites_follow_renames_and_removal(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx);
    let view = ws.update(cx, |ws, _| ws.active_view().clone());
    super::kit::change(cx, |s| s.pinned = vec![std::path::PathBuf::from(r"C:\w\a")]);
    refresh(cx);
    press(cx, "vf-button-+");
    cx.simulate_input("Work");
    key(cx, "enter");
    drag_virtual(cx, "vf-child-1");
    assert!(drawn(cx, "vf-favorite-0"));
    drag_virtual(cx, "vf-node-1");
    assert!(!drawn(cx, "vf-favorite-1"));
    press(cx, "vf-node-1");
    press(cx, &format!("vf-button-{}", t!("menu.rename")));
    cx.simulate_input("Projects");
    key(cx, "enter");
    press(cx, "vf-heading");
    press(cx, "vf-favorite-0");
    assert!(view.read_with(cx, |v, _| v.tab_title() == "Projects"));
    let delete = format!("vf-button-{}", t!("vf.del"));
    press(cx, &delete);
    press(cx, &delete);
    assert!(!drawn(cx, "vf-favorite-0"));
}

#[gpui::test]
fn virtual_folders_can_pin_a_document_from_the_disk_list(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    let root = temp.path();
    let source = root.join("Project.arkfolder");
    let bytes = crate::workspace::virtual_folders::initial_bytes();
    std::fs::write(&source, &bytes).unwrap();
    let fs = FakeFs::new();
    fs.insert_dir(root, vec![file("Project.arkfolder", 1), dir("Other")]);
    let (ws, cx) = setup_workspace_with(
        cx,
        fs,
        Arc::new(FakeShell::default()),
        root.to_str().unwrap(),
    );
    let view = ws.update(cx, |ws, _| ws.active_view().clone());
    wait_until(cx, &view, "listed", loaded(root.to_str().unwrap()));
    super::kit::change(cx, |s| s.pinned = vec![root.join("Other")]);
    refresh(cx);
    let to = bounds(cx, "pin-list-label").center();
    assert!(drag_to(cx, "Project.arkfolder", to));
    press(cx, "vf-favorite-0");
    wait_until(cx, &view, "pinned document", |v| v.tab_title() == "Project");
    assert_eq!(std::fs::read(&source).unwrap(), bytes);
}

#[gpui::test]
fn virtual_folders_discover_unvisited_indexed_directories(cx: &mut TestAppContext) {
    use crate::global_search::{GlobalSearch, Roots};
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\start", vec![]);
    fs.insert_dir(
        r"C:\project\src",
        vec![file("Src.arkfolder", 1), file("ignored.txt", 1)],
    );
    fs.insert_dir(r"C:\project\docs", vec![file("Docs.ARKFOLDER", 1)]);
    fs.insert_dir(r"\\nas\share\team", vec![file("Shared.arkfolder", 1)]);
    let shell = Arc::new(FakeShell::default());
    let (ws, cx) = setup_workspace_with(cx, Arc::clone(&fs), Arc::clone(&shell), r"C:\start");
    let view = ws.update(cx, |ws, _| ws.active_view().clone());
    wait_until(cx, &view, "start", loaded(r"C:\start"));
    cx.update(|_, cx| {
        GlobalSearch::init(
            fs,
            shell,
            Roots::Fixed(vec![std::path::PathBuf::from(r"C:\")]),
            None,
            cx,
        );
        crate::workspace::virtual_folders::watch_index(cx);
    });
    super::kit::change(cx, |s| {
        s.global_search = true;
        s.search_network = vec![std::path::PathBuf::from(r"\\nas\share")];
    });
    press(cx, "vf-heading");
    super::kit::draw_until(cx, "two local catalogs and an indexed share", |cx| {
        drawn(cx, "vf-link-2")
    });
    assert!(!drawn(cx, "vf-link-3"));
    assert!(drawn(cx, "vf-file-2-1"));
}

#[gpui::test]
fn virtual_folders_find_nested_documents_without_global_search(cx: &mut TestAppContext) {
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\project", vec![dir("src"), dir("docs")]);
    fs.insert_dir(r"C:\project\src", vec![file("Code.arkfolder", 1)]);
    fs.insert_dir(r"C:\project\docs", vec![file("Notes.arkfolder", 1)]);
    fs.insert_dir(r"C:\elsewhere", vec![file("Other.arkfolder", 1)]);
    let (ws, cx) = setup_workspace_with(cx, fs, Arc::new(FakeShell::default()), r"C:\project");
    let view = ws.update(cx, |ws, _| ws.active_view().clone());
    wait_until(cx, &view, "project", loaded(r"C:\project"));
    refresh(cx);
    press(cx, "vf-heading");
    super::kit::draw_until(cx, "two catalogs below project", |cx| {
        drawn(cx, "vf-link-1")
    });
    assert!(!drawn(cx, "vf-link-2"));
    press(cx, "vf-button-+");
    cx.simulate_input("Global");
    key(cx, "enter");
    assert_eq!(
        bounds(cx, "vf-kind").size,
        bounds(cx, "vf-kind-file-0").size
    );
    assert_eq!(
        bounds(cx, "vf-kind").left(),
        bounds(cx, "vf-kind-file-1").left()
    );
}

#[gpui::test]
fn virtual_folders_follow_this_pc_without_collapsing_with_it(cx: &mut TestAppContext) {
    use crate::settings::SidebarSection;
    let (_ws, cx) = window(cx);
    let check_order = |cx: &mut VisualTestContext| {
        let heading = bounds(cx, "vf-heading");
        let icon = bounds(cx, "vf-icon");
        for neighbor in ["this-pc-header-icon", "network-header-icon"] {
            let other = bounds(cx, neighbor);
            assert_eq!(icon.left(), other.left(), "align with {neighbor}");
            assert_eq!(icon.size, other.size);
        }
        assert!(bounds(cx, "this-pc-header").bottom() <= heading.top());
        assert!(heading.bottom() <= bounds(cx, "network-header").top());
    };
    check_order(cx);
    press(cx, "this-pc-header");
    check_order(cx);
    super::kit::change(cx, |s| {
        s.sidebar_order = ["home", "favorites", "network", "this_pc", "tabs"]
            .map(str::to_owned)
            .to_vec();
        s.hidden_sections = vec![SidebarSection::ThisPc];
    });
    refresh(cx);
    assert!(!drawn(cx, "this-pc-header"));
    assert!(bounds(cx, "network-header").bottom() <= bounds(cx, "vf-heading").top());
    press(cx, "vf-heading");
    assert!(drawn(cx, "vf-pane"));
}
