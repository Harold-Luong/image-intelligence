use super::*;
use tempfile::TempDir;

fn fixture() -> (TempDir, DuplicateSnapshot) {
    let temp = tempfile::tempdir().unwrap();
    for name in ["a.png", "b.png", "c.png"] {
        fs::write(temp.path().join(name), b"same image content").unwrap();
    }
    fs::write(temp.path().join("different.png"), b"diff image content").unwrap();
    fs::write(temp.path().join("ignored.txt"), b"same image content").unwrap();
    let snapshot = scan_duplicates(temp.path(), 7, |_| {}).unwrap();
    (temp, snapshot)
}

#[test]
fn groups_identical_content_only_and_reports_progress() {
    let (temp, _) = fixture();
    let mut updates = Vec::new();
    let snapshot = scan_duplicates(temp.path(), 8, |p| updates.push(p)).unwrap();
    assert_eq!(snapshot.report.scanned, 4);
    assert_eq!(snapshot.report.groups.len(), 1);
    assert_eq!(snapshot.report.groups[0].files.len(), 3);
    assert_eq!(snapshot.report.scan_id, 8);
    assert_eq!(updates.last().unwrap().processed, 4);
    assert_eq!(updates.last().unwrap().total, 4);
}

#[test]
fn retains_selected_copy_and_removes_resolved_group() {
    let (temp, mut snapshot) = fixture();
    let hash = snapshot.report.groups[0].hash.clone();
    let keeper = temp.path().join("b.png");
    let bin = temp.path().join("fixture-bin");
    fs::create_dir(&bin).unwrap();
    let outcome = snapshot
        .recycle_group(&hash, keeper.to_str().unwrap(), |path| {
            fs::rename(path, bin.join(path.file_name().unwrap()))?;
            Ok(())
        })
        .unwrap();
    assert_eq!(outcome.removed.len(), 2);
    assert!(outcome.failures.is_empty());
    assert_eq!(fs::read(&keeper).unwrap(), b"same image content");
    assert!(outcome.report.groups.is_empty());
    assert!(temp.path().join("different.png").is_file());
}

#[test]
fn rejects_changed_candidate_before_any_mutation() {
    let (temp, mut snapshot) = fixture();
    let hash = snapshot.report.groups[0].hash.clone();
    fs::write(temp.path().join("c.png"), b"different contents").unwrap();
    let mut calls = 0;
    assert!(
        snapshot
            .recycle_group(&hash, temp.path().join("a.png").to_str().unwrap(), |_| {
                calls += 1;
                Ok(())
            })
            .is_err()
    );
    assert_eq!(calls, 0);
    assert!(temp.path().join("b.png").exists());
}

#[test]
fn rejects_missing_or_changed_keeper() {
    let (temp, mut snapshot) = fixture();
    let hash = snapshot.report.groups[0].hash.clone();
    let keep = temp.path().join("a.png");
    fs::write(&keep, b"changed keeper").unwrap();
    assert!(
        snapshot
            .recycle_group(&hash, keep.to_str().unwrap(), |_| panic!(
                "must not recycle"
            ))
            .is_err()
    );
    fs::rename(&keep, temp.path().join("moved.png")).unwrap();
    assert!(
        snapshot
            .recycle_group(&hash, keep.to_str().unwrap(), |_| panic!(
                "must not recycle"
            ))
            .is_err()
    );
}

#[test]
fn rejects_unscanned_keeper_or_unknown_group() {
    let (temp, mut snapshot) = fixture();
    let hash = snapshot.report.groups[0].hash.clone();
    assert!(
        snapshot
            .recycle_group(
                &hash,
                temp.path().join("different.png").to_str().unwrap(),
                |_| panic!()
            )
            .is_err()
    );
    assert!(
        snapshot
            .recycle_group(
                "unknown",
                temp.path().join("a.png").to_str().unwrap(),
                |_| panic!()
            )
            .is_err()
    );
}

#[test]
fn partial_failure_keeps_failed_candidate_and_can_retry() {
    let (temp, mut snapshot) = fixture();
    let hash = snapshot.report.groups[0].hash.clone();
    let keep = temp.path().join("a.png");
    let bin = temp.path().join("fixture-bin");
    fs::create_dir(&bin).unwrap();
    let outcome = snapshot
        .recycle_group(&hash, keep.to_str().unwrap(), |path| {
            ensure!(
                path.file_name().unwrap() != "b.png",
                "simulated permission failure"
            );
            fs::rename(path, bin.join(path.file_name().unwrap()))?;
            Ok(())
        })
        .unwrap();
    assert_eq!(outcome.removed.len(), 1);
    assert_eq!(outcome.failures.len(), 1);
    assert_eq!(outcome.report.groups[0].files.len(), 2);
    let retry = snapshot
        .recycle_group(&hash, keep.to_str().unwrap(), |path| {
            fs::rename(path, bin.join(path.file_name().unwrap()))?;
            Ok(())
        })
        .unwrap();
    assert_eq!(retry.removed.len(), 1);
    assert!(retry.report.groups.is_empty());
    assert!(keep.exists());
}

#[test]
fn canceled_recycle_is_not_counted_as_removed() {
    let (temp, mut snapshot) = fixture();
    let hash = snapshot.report.groups[0].hash.clone();
    let outcome = snapshot
        .recycle_group(&hash, temp.path().join("a.png").to_str().unwrap(), |_| {
            Ok(())
        })
        .unwrap();
    assert!(outcome.removed.is_empty());
    assert_eq!(outcome.failures.len(), 2);
    assert_eq!(outcome.report.groups[0].files.len(), 3);
}

#[test]
fn move_followed_by_error_still_removes_stale_paths() {
    let (temp, mut snapshot) = fixture();
    let hash = snapshot.report.groups[0].hash.clone();
    let bin = temp.path().join("fixture-bin");
    fs::create_dir(&bin).unwrap();
    let outcome = snapshot
        .recycle_group(&hash, temp.path().join("a.png").to_str().unwrap(), |path| {
            fs::rename(path, bin.join(path.file_name().unwrap()))?;
            anyhow::bail!("simulated shell error after move")
        })
        .unwrap();
    assert_eq!(outcome.removed.len(), 2);
    assert_eq!(outcome.failures.len(), 2);
    assert!(outcome.report.groups.is_empty());
}

#[test]
fn refuses_paths_outside_snapshot_root() {
    let (temp, mut snapshot) = fixture();
    let outside = tempfile::tempdir().unwrap();
    let outside_file = outside.path().join("outside.png");
    fs::write(&outside_file, b"same image content").unwrap();
    // Even a corrupt snapshot cannot authorize a path outside its root.
    snapshot.report.groups[0].files[1].path = outside_file.to_str().unwrap().into();
    let hash = snapshot.report.groups[0].hash.clone();
    assert!(
        snapshot
            .recycle_group(
                &hash,
                temp.path().join("a.png").to_str().unwrap(),
                |_| panic!()
            )
            .is_err()
    );
    assert!(outside_file.is_file());
}

#[test]
fn empty_folder_returns_empty_report() {
    let temp = tempfile::tempdir().unwrap();
    let report = scan_duplicates(temp.path(), 1, |_| {}).unwrap().report;
    assert_eq!(report.scanned, 0);
    assert!(report.groups.is_empty());
}

#[test]
fn scan_includes_subfolders_and_rejects_more_than_500_files() {
    let (temp, _) = fixture();
    let nested = temp.path().join("nested");
    fs::create_dir(&nested).unwrap();
    fs::write(nested.join("copy.PNG"), b"same image content").unwrap();
    assert_eq!(
        scan_duplicates(temp.path(), 1, |_| {})
            .unwrap()
            .report
            .groups[0]
            .files
            .len(),
        4
    );
    for index in 0..496 {
        fs::write(nested.join(format!("{index}.png")), b"x").unwrap();
    }
    assert!(scan_duplicates(temp.path(), 2, |_| {}).is_err());
}

#[test]
#[cfg(windows)]
fn keeper_is_locked_during_recycling() {
    let (temp, mut snapshot) = fixture();
    let keep = temp.path().join("a.png");
    let hash = snapshot.report.groups[0].hash.clone();
    snapshot
        .recycle_group(&hash, keep.to_str().unwrap(), |_| {
            assert!(fs::write(&keep, b"cannot overwrite keeper").is_err());
            assert!(fs::rename(&keep, temp.path().join("moved.png")).is_err());
            Ok(())
        })
        .unwrap();
    assert_eq!(fs::read(&keep).unwrap(), b"same image content");
}
