// Copyright: Anki Software, LLC and contributors
// License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

use std::sync::Mutex;

use super::*;
use crate::services::SchedulerService;
use crate::tests::open_fs_test_collection;
use crate::tests::CardAdder;

/// The background build is process-wide. These tests take turns.
static SERIAL: Mutex<()> = Mutex::new(());

/// A registered model that is never loaded (no model file in CI).
fn register_model(col: &Collection) {
    col.register_model(
        OfflineModel {
            path: PathBuf::from("missing-rwkv-model.bin"),
            precision: StatePrecision::Int8,
        }
        .into(),
    );
}

fn building_for(col: &Collection) -> bool {
    BUILDING
        .lock()
        .unwrap()
        .as_ref()
        .is_some_and(|(path, _, _)| *path == col.col_path)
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
    let handle = std::thread::spawn(|| -> Result<Box<RwkvOfflineRuntime>> {
        invalid_input!("never installed")
    });
    *BUILDING.lock().unwrap() = Some((col.col_path.clone(), false, handle));

    SchedulerService::rwkv_unload_offline(&mut col)?;

    assert!(!building_for(&col));
    assert!(col.rwkv_offline_take_built().is_none());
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
    first.rwkv_unload_offline();
    second.rwkv_unload_offline();
    Ok(())
}

#[test]
fn forecast_polls_again_when_scoring_discards_the_runtime() -> Result<()> {
    use anki_proto::scheduler::rwkv_offline_model::State;

    let _serial = SERIAL.lock().unwrap_or_else(|err| err.into_inner());
    let (mut col, _dir) = open_fs_test_collection("rwkv-forecast-rebuild");
    register_model(&col);
    // History changed during scoring: the registered model remains, but
    // the scoring closure failed and discarded its old runtime.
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
