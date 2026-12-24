// Copyright: Anki Software, LLC and contributors
// License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

use std::sync::Mutex;

use super::*;
use crate::collection::CollectionBuilder;
use crate::services::SchedulerService;
use crate::tests::open_fs_test_collection;
use crate::tests::CardAdder;

/// The background build is process-wide. These tests take turns.
pub(super) static SERIAL: Mutex<()> = Mutex::new(());

/// A registered model that is never loaded (no model file in CI).
fn register_model(col: &Collection) {
    col.register_model(
        OfflineModel {
            path: PathBuf::from("missing-rwkv-model.bin"),
            precision: StatePrecision::Int8,
        }
        .into(),
        BuildState::Building,
    );
}

fn building_for(col: &Collection) -> bool {
    col.state.rwkv_offline_build.is_some()
}

/// Hold a replay open so both profiles can poll before it finishes.
fn paused_replay(col: &mut Collection) -> std::sync::mpsc::Sender<()> {
    let (release, wait) = std::sync::mpsc::channel();
    let handle = std::thread::spawn(move || -> Result<Box<RwkvOfflineRuntime>> {
        let _ = wait.recv();
        invalid_input!("simulated replay stopped")
    });
    col.state.rwkv_offline_build = Some(OfflineBuild {
        calibration: true,
        progress: Arc::new(Mutex::new(ReplayProgress { done: 7, total: 13 })),
        handle,
    });
    release
}

#[test]
fn replay_progress_is_visible_only_to_the_collection_being_built() -> Result<()> {
    let _serial = SERIAL.lock().unwrap_or_else(|err| err.into_inner());
    let (mut owner, _dir1) = open_fs_test_collection("rwkv-progress-owner");
    let (mut other, _dir2) = open_fs_test_collection("rwkv-progress-other");
    register_model(&owner);
    register_model(&other);
    let release = paused_replay(&mut owner);

    for _ in 0..3 {
        owner.rwkv_offline_ensure_build();
        assert!(building_for(&owner));
    }
    let owner_status = owner.offline_build_progress();
    let owner_calibration = owner.rwkv_offline_calibration(vec![], false, true)?;
    let other_status = other.offline_build_progress();
    let other_calibration = other.rwkv_offline_calibration(vec![], false, true)?;
    other.rwkv_unload_offline();
    let after_unload = owner.rwkv_offline_calibration(vec![], false, true)?;
    owner.rwkv_unload_offline();
    release.send(()).unwrap();

    assert_eq!(
        (owner_status.replay_done, owner_status.replay_total),
        (7, 13)
    );
    assert_eq!(
        (
            owner_calibration.replay_done,
            owner_calibration.replay_total
        ),
        (7, 13)
    );
    assert_eq!(
        (other_status.replay_done, other_status.replay_total),
        (0, 0)
    );
    assert_eq!(
        (
            other_calibration.replay_done,
            other_calibration.replay_total
        ),
        (0, 0)
    );
    assert_eq!(
        (after_unload.replay_done, after_unload.replay_total),
        (7, 13)
    );
    Ok(())
}

#[test]
fn a_detached_replay_cannot_overwrite_its_replacement() -> Result<()> {
    let _serial = SERIAL.lock().unwrap_or_else(|err| err.into_inner());
    let (mut col, _dir) = open_fs_test_collection("rwkv-detached-progress");
    register_model(&col);
    let release_old = paused_replay(&mut col);
    let old_progress = Arc::clone(&col.state.rwkv_offline_build.as_ref().unwrap().progress);
    col.rwkv_unload_offline();

    register_model(&col);
    let release_new = paused_replay(&mut col);
    // The old worker finishes its last chunk after the replacement starts.
    *old_progress.lock().unwrap() = ReplayProgress::default();
    let calibration = col.rwkv_offline_calibration(vec![], false, true)?;
    col.rwkv_unload_offline();
    release_old.send(()).unwrap();
    release_new.send(()).unwrap();
    assert_eq!((calibration.replay_done, calibration.replay_total), (7, 13));
    Ok(())
}

#[test]
fn unload_forgets_the_model_and_its_scores() -> Result<()> {
    let _serial = SERIAL.lock().unwrap_or_else(|err| err.into_inner());
    let (mut col, _dir) = open_fs_test_collection("rwkv-unload");
    col.update_default_deck_config(|config| {
        config.rwkv_review_instant_order_enabled = true;
    });
    let card = CardAdder::new().add(&mut col)[0].id;
    col.set_due_date(&[card], "0", None)?;
    register_model(&col);
    col.set_rwkv_review_queue_scores(DeckId(1), [(card, 0.5)].into())?;
    assert!(col.rwkv_offline_enabled());

    SchedulerService::rwkv_unload_offline(&mut col)?;

    assert!(!col.rwkv_offline_enabled());
    assert!(col.state.rwkv_offline.is_none());
    assert!(col.state.rwkv_retrievability_scores.is_none());
    // the next queue build uses the standard order and starts no build
    col.rwkv_offline_before_queue_build(DeckId(1));
    assert!(!building_for(&col));
    assert!(col.state.rwkv_retrievability_scores.is_none());
    Ok(())
}

#[test]
fn unload_detaches_a_build_under_way() -> Result<()> {
    let _serial = SERIAL.lock().unwrap_or_else(|err| err.into_inner());
    let (mut col, _dir) = open_fs_test_collection("rwkv-unload-build");
    register_model(&col);
    let release = paused_replay(&mut col);

    SchedulerService::rwkv_unload_offline(&mut col)?;

    assert!(!building_for(&col));
    assert!(col.rwkv_offline_take_built().is_none());
    release.send(()).unwrap();
    Ok(())
}

#[test]
fn unload_is_idempotent() -> Result<()> {
    let _serial = SERIAL.lock().unwrap_or_else(|err| err.into_inner());
    let (mut col, _dir) = open_fs_test_collection("rwkv-unload-twice");
    SchedulerService::rwkv_unload_offline(&mut col)?;
    SchedulerService::rwkv_unload_offline(&mut col)?;
    assert!(!col.rwkv_offline_enabled());
    Ok(())
}

#[test]
fn forecast_and_status_identify_a_missing_model() -> Result<()> {
    use anki_proto::scheduler::rwkv_offline_model::State;

    let _serial = SERIAL.lock().unwrap_or_else(|err| err.into_inner());
    let (mut col, _dir) = open_fs_test_collection("rwkv-no-model");
    col.rwkv_unload_offline();
    let forecast = col.rwkv_offline_forecast(Default::default())?;
    assert!(!forecast.available);
    assert_eq!(forecast.model_state(), State::NoModel);
    let progress = col.rwkv_offline_instant_pass_step(Default::default())?;
    assert_eq!(progress.model_state(), State::NoModel);
    assert!(!building_for(&col));
    Ok(())
}

#[test]
fn a_failed_build_belongs_to_its_collection() -> Result<()> {
    use anki_proto::scheduler::rwkv_offline_model::State;

    let _serial = SERIAL.lock().unwrap_or_else(|err| err.into_inner());
    let (mut first, _dir1) = open_fs_test_collection("rwkv-build-first");
    let (mut second, _dir2) = open_fs_test_collection("rwkv-build-second");
    register_model(&first);
    first.rwkv_offline_build_failed("first attempt".into(), false);
    first.rwkv_offline_build_failed("model failed".into(), false);
    let other = second.rwkv_offline_forecast(Default::default())?;
    assert!(other.build_error.is_empty());
    assert_eq!(other.model_state(), State::NoModel);
    let failed = first.rwkv_offline_forecast(Default::default())?;
    assert_eq!(failed.model_state(), State::Failed);
    assert_eq!(failed.build_error, "model failed");
    first.rwkv_unload_offline();
    second.rwkv_unload_offline();
    Ok(())
}

#[test]
fn finish_forecast_discards_partial_rows_and_requests_another_poll() -> Result<()> {
    use anki_proto::scheduler::rwkv_offline_model::State;

    let _serial = SERIAL.lock().unwrap_or_else(|err| err.into_inner());
    let (mut col, _dir) = open_fs_test_collection("rwkv-forecast-rebuild");
    register_model(&col);
    // Exercise the completion step directly with the state left behind when
    // undo or sync discards the runtime during scoring.
    let partial = RwkvOfflineForecastResponse {
        cards: vec![Default::default()],
        ..Default::default()
    };
    let forecast = col.finish_forecast(&Default::default(), partial, false)?;
    assert_eq!(forecast.model_state(), State::Building);
    assert!(!forecast.available);
    assert!(forecast.cards.is_empty());
    col.rwkv_unload_offline();
    Ok(())
}

#[test]
fn a_reopened_model_starts_building_before_any_status_read() -> Result<()> {
    let _serial = SERIAL.lock().unwrap_or_else(|err| err.into_inner());
    let (col, _dir) = open_fs_test_collection("rwkv-rebuild-before-poll");
    register_model(&col);
    REGISTERED_MODELS
        .lock()
        .unwrap()
        .get_mut(&col.col_path)
        .unwrap()
        .ready();
    let path = col.col_path.clone();
    col.close(None)?;
    let mut col = CollectionBuilder::new(path)
        .with_desktop_media_paths()
        .build()?;
    let model = col.registered_model().unwrap();
    col.rwkv_offline_start_build(model, None)?;

    // Read the registration directly, before a diagnostic can touch it.
    let building = REGISTERED_MODELS.lock().unwrap()[&col.col_path].state == BuildState::Building;
    col.rwkv_unload_offline();
    assert!(building);
    Ok(())
}

#[test]
fn build_transitions_preserve_calibration_failure_until_a_new_registration() -> Result<()> {
    let _serial = SERIAL.lock().unwrap_or_else(|err| err.into_inner());
    let (col, _dir) = open_fs_test_collection("rwkv-build-transitions");
    register_model(&col);
    {
        let mut registrations = REGISTERED_MODELS.lock().unwrap();
        let model = registrations.get_mut(&col.col_path).unwrap();
        assert_eq!(model.state, BuildState::Building);
        assert!(model.failed("calibration failed".into(), true));
        assert_eq!(model.state, BuildState::Retrying);
        assert_eq!(model.state.status(), (ModelState::Building, String::new()));
        model.ready();
        assert_eq!(model.state.status(), (ModelState::Ready, String::new()));
    }
    let path = col.col_path.clone();
    col.close(None)?;
    let mut col = CollectionBuilder::new(path)
        .with_desktop_media_paths()
        .build()?;
    assert_eq!(col.build_status(), (ModelState::Building, String::new()));
    assert_eq!(
        col.calibration_error().as_deref(),
        Some("calibration failed")
    );
    {
        let mut registrations = REGISTERED_MODELS.lock().unwrap();
        let model = registrations.get_mut(&col.col_path).unwrap();
        assert_eq!(model.state, BuildState::Ready);
        assert!(model.failed("first failure".into(), false));
    }
    assert_eq!(col.build_status(), (ModelState::Building, String::new()));
    {
        let mut registrations = REGISTERED_MODELS.lock().unwrap();
        let model = registrations.get_mut(&col.col_path).unwrap();
        assert_eq!(model.state, BuildState::Retrying);
        assert!(!model.failed("retry failed".into(), false));
    }
    assert_eq!(
        col.build_status(),
        (ModelState::Failed, "retry failed".into())
    );
    assert_eq!(
        col.calibration_error().as_deref(),
        Some("calibration failed")
    );

    register_model(&col);
    assert_eq!(col.build_status(), (ModelState::Building, String::new()));
    assert_eq!(col.calibration_error(), None);
    col.rwkv_unload_offline();
    assert_eq!(col.build_status(), (ModelState::NoModel, String::new()));
    Ok(())
}
