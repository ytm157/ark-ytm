// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

// Arke-ytm fork, added 2026-12-30.

//! The panel uses absolute paths. Only this boundary converts to and from
//! paths relative to the current parent of an .arkfolder file.
use super::{Catalog, Id};
use crate::workspace::Renames;
use arke_core::path::{is_within, same};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::{Component, Path, PathBuf},
};

pub(super) const ROOT: Id = 1;

#[derive(Serialize, Deserialize)]
struct File {
    version: u32,
    data: Catalog,
}

#[expect(
    clippy::expect_used,
    reason = "the empty template contains only literal text and integer keys"
)]
pub(crate) fn initial_bytes() -> Vec<u8> {
    let mut data = Catalog::default();
    data.create(None, "root");
    serde_json::to_vec_pretty(&File { version: 1, data }).expect("empty virtual folder")
}

pub(crate) fn is_file(path: &Path) -> bool {
    path.is_absolute()
        && path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("arkfolder"))
        && !arke_core::archive_path::in_archive(path)
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, t!("vf.bad").into_owned())
}

fn valid(path: &Path) -> bool {
    !path.as_os_str().is_empty()
        && path
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
        && path.to_str().is_some_and(|s| {
            !s.contains([':', '\0']) && s.split(['/', '\\']).all(|s| !matches!(s, "" | "." | ".."))
        })
}

fn relative(root: &Path, path: &Path) -> Option<PathBuf> {
    if !is_within(path, root) || same(path, root) {
        return None;
    }
    let rel: PathBuf = path.components().skip(root.components().count()).collect();
    (valid(&rel) && same(&root.join(&rel), path)).then_some(rel)
}

// Check the resolved target, including junctions. Repeat on access because a
// previously ordinary directory can have become a link since the last scan.
pub(super) fn allowed(file: &Path, path: &Path) -> bool {
    let Some(root) = file.parent() else {
        return false;
    };
    if relative(root, path).is_none() || same(file, path) {
        return false;
    }
    let (Ok(root), Ok(target)) = (fs::canonicalize(root), fs::canonicalize(path)) else {
        return false;
    };
    target.starts_with(&root) && target != root && fs::canonicalize(file).is_ok_and(|p| p != target)
}

pub(super) fn title(file: &Path) -> String {
    file.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

pub(super) fn decode(file: &Path, bytes: &[u8]) -> io::Result<Catalog> {
    let File { version, mut data } = serde_json::from_slice(bytes)?;
    let root = file.parent().ok_or_else(invalid)?;
    if version != 1
        || !data.registered.is_empty()
        || !data.pins.is_empty()
        || !data.folders.contains_key(&ROOT)
        || data.folders.iter().any(|(&id, f)| {
            id == 0
                || id > data.next
                || (id == ROOT) != f.parent.is_none()
                || !data.allowed_parent(id, f.parent)
        })
    {
        return Err(invalid());
    }
    for (&id, folder) in &mut data.folders {
        if id == ROOT {
            folder.name = title(file);
        }
        for link in &mut folder.links {
            if !valid(&link.path) || !super::attributes::valid(&link.attributes.video_ranges) {
                return Err(invalid());
            }
            link.path = root.join(&link.path);
            if !link.detached && same(&link.path, file) {
                return Err(invalid());
            }
        }
    }
    Ok(data)
}

pub(super) fn encode(file: &Path, mut data: Catalog) -> io::Result<Vec<u8>> {
    let root = file.parent().ok_or_else(invalid)?;
    for (&id, folder) in &mut data.folders {
        if id == ROOT {
            "root".clone_into(&mut folder.name);
        }
        for link in &mut folder.links {
            link.path = relative(root, &link.path).ok_or_else(invalid)?;
        }
    }
    Ok(serde_json::to_vec_pretty(&File { version: 1, data })?)
}

// Resolve both ends against the pre-operation snapshot. Never cascade A→B→C.
pub(super) fn follow(data: &mut Catalog, old: &Path, new: &Path, moves: &Renames) -> bool {
    let (Some(before), Some(after)) = (old.parent(), new.parent()) else {
        return false;
    };
    let mut changed = false;
    for (&id, folder) in &mut data.folders {
        if id == ROOT {
            folder.name = title(new);
        }
        for link in &mut folder.links {
            let Some(prior) = relative(before, &link.path) else {
                continue;
            };
            let target = moves
                .rebased(&link.path)
                .unwrap_or_else(|| link.path.clone());
            if !link.detached
                && !same(&target, new)
                && let Some(next) = relative(after, &target)
            {
                changed |= next != prior;
                link.path = after.join(next);
            } else {
                changed |= !link.detached;
                link.detached = true;
                link.path = after.join(prior);
            }
        }
    }
    changed
}

pub(super) fn read(path: &Path) -> io::Result<Vec<u8>> {
    if !is_file(path) || !fs::symlink_metadata(path)?.is_file() {
        return Err(invalid());
    }
    fs::read(path)
}

pub(super) fn save(path: &Path, original: &mut Vec<u8>, data: Catalog) -> io::Result<()> {
    let bytes = encode(path, data)?;
    if &bytes == original {
        return Ok(());
    }
    // On Windows a short-lived reader without delete sharing prevents atomic
    // replacement. Retry on this document's worker, keeping the queue ordered.
    // Always compare with the original again after waiting for the lock.
    #[cfg(windows)]
    for delay in [10, 25, 50, 100, 200, 400] {
        match replace(path, original, &bytes) {
            Ok(()) => {
                *original = bytes;
                return Ok(());
            }
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32 | 33)) => {
                std::thread::sleep(std::time::Duration::from_millis(delay));
            }
            Err(e) => return Err(e),
        }
    }
    replace(path, original, &bytes)?;
    *original = bytes;
    Ok(())
}

fn replace(path: &Path, original: &[u8], bytes: &[u8]) -> io::Result<()> {
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().ok_or_else(invalid)?)?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    if fs::metadata(path)?.permissions().readonly() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    if read(path)? != original {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            t!("vf.conflict").into_owned(),
        ));
    }
    temp.persist(path).map_err(|e| e.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::virtual_folders::Edit;

    fn single(path: &Path, item: &Path) -> Catalog {
        let mut data = decode(path, &initial_bytes()).unwrap();
        data.add(ROOT, vec![item.to_owned()]);
        assert!(data.update_link(ROOT, item, Edit::Alias("海景".into())));
        data
    }

    #[cfg(windows)]
    #[test]
    fn portable_save_rechecks_contents_after_a_transient_lock() {
        use std::os::windows::fs::OpenOptionsExt as _;
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("locked.arkfolder");
        let mut original = initial_bytes();
        fs::write(&file, &original).unwrap();
        let data = single(&file, &dir.path().join("a.jpg"));
        for conflict in [false, true] {
            let mut changed = data.clone();
            if conflict {
                changed.create(Some(ROOT), "other");
            }
            // Keep the original readable but prevent replacing it.
            let mut reader = fs::OpenOptions::new()
                .read(true)
                .write(true)
                .share_mode(1)
                .open(&file)
                .unwrap();
            let release = std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(50));
                if conflict {
                    reader.write_all(b"external").unwrap();
                }
                drop(reader);
            });
            let result = save(&file, &mut original, changed);
            release.join().unwrap();
            if conflict {
                assert_eq!(result.unwrap_err().kind(), io::ErrorKind::AlreadyExists);
                assert!(read(&file).unwrap().starts_with(b"external"));
            } else {
                result.unwrap();
                assert_eq!(read(&file).unwrap(), original);
                assert_eq!(
                    decode(&file, &original).unwrap().folders[&ROOT].links.len(),
                    1
                );
            }
        }
    }

    #[test]
    fn portable_nested_tree_roundtrips_under_a_different_root() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let src = root.join("照片/精选.arkfolder");
        let dest = root.join("归档/精选.arkfolder");
        let item = root.join("照片/旅行/海边.jpg");
        let mut data = single(&src, &item);
        let child = data.create(Some(ROOT), "风景").unwrap();
        data.add(child, vec![item]);
        let bytes = encode(&src, data).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("照片"));
        let copy = decode(&dest, &bytes).unwrap();
        assert_eq!(copy.folders[&ROOT].name, "精选");
        assert_eq!(copy.folders[&ROOT].links[0].alias, "海景");
        assert_eq!(
            copy.folders[&child].links[0].path,
            root.join("归档/旅行/海边.jpg")
        );
    }

    #[test]
    fn portable_rejects_escapes_versions_cycles_and_outside_links() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("a");
        fs::create_dir(&root).unwrap();
        let file = root.join("test.arkfolder");
        fs::write(&file, initial_bytes()).unwrap();
        let outside = dir.path().join("ab");
        fs::write(&outside, b"outside").unwrap();
        let inside = root.join("inside");
        fs::write(&inside, b"ok").unwrap();
        assert!(allowed(&file, &inside));
        assert!(!allowed(&file, &file));
        assert!(!allowed(&file, &root));
        assert!(!allowed(&file, &outside));
        assert!(!allowed(&file, &root.join("../ab")));
        let mut json: serde_json::Value =
            serde_json::from_slice(&encode(&file, single(&file, &inside)).unwrap()).unwrap();
        for bad in [
            "../ab",
            "x/../../ab",
            r"..\ab",
            "/etc/test",
            r"C:\outside",
            "",
            "test.arkfolder",
        ] {
            json["data"]["folders"]["1"]["links"][0]["path"] = bad.into();
            assert!(
                decode(&file, &serde_json::to_vec(&json).unwrap()).is_err(),
                "{bad}"
            );
        }
        json["data"]["folders"]["1"]["links"][0]["path"] = "inside".into();
        json["version"] = 2.into();
        assert!(decode(&file, &serde_json::to_vec(&json).unwrap()).is_err());
        json["version"] = 1.into();
        json["data"]["folders"]["1"]["parent"] = 1.into();
        assert!(decode(&file, &serde_json::to_vec(&json).unwrap()).is_err());
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, root.join("link")).unwrap();
        #[cfg(windows)]
        if std::os::windows::fs::symlink_file(&outside, root.join("link")).is_err() {
            return;
        }
        assert!(!allowed(&file, &root.join("link")));
    }

    #[test]
    fn portable_moves_rebase_from_original_once_and_never_retarget_a_detached_link() {
        let d = tempfile::tempdir().unwrap();
        let p = |s: &str| d.path().join(s);
        let src = p("travel/picks.arkfolder");
        let dst = p("picks.arkfolder");
        let mut data = single(&src, &p("travel/a.jpg"));
        let changes = [
            (src.clone(), dst.clone()),
            (p("travel/a.jpg"), p("travel/b.jpg")),
            (p("travel/b.jpg"), p("travel/a.jpg")),
        ];
        let moves = Renames::new(changes.iter().map(|(a, b)| (a.as_path(), b.as_path())));
        assert!(follow(&mut data, &src, &dst, &moves));
        assert_eq!(data.folders[&ROOT].links[0].path, p("travel/b.jpg"));
        let other = p("other/picks.arkfolder");
        assert!(follow(&mut data, &dst, &other, &Renames::new([])));
        let mut copy = decode(&other, &encode(&other, data).unwrap()).unwrap();
        let link = &copy.folders[&ROOT].links[0];
        assert!(link.detached);
        assert_eq!(link.alias, "海景");
        assert_eq!(link.path, p("other/travel/b.jpg"));
        assert!(copy.update_link(
            ROOT,
            &p("other/travel/b.jpg"),
            Edit::Relink(p("other/fixed.jpg"))
        ));
        assert!(!copy.folders[&ROOT].links[0].detached);
    }

    #[test]
    fn portable_conflicting_edit_never_overwrites_other_writer() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("a.arkfolder");
        let mut bytes = initial_bytes();
        fs::write(&path, b"external").unwrap();
        assert!(save(&path, &mut bytes, single(&path, &d.path().join("x"))).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"external");
    }
}
