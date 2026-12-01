// Copyright: Anki Software, LLC and contributors
// License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

//! Both verified RWKV architectures, with one specialized engine selected per
//! profile.

// Both engines intentionally compile the same sources with different dimensions.
#![allow(clippy::duplicate_mod)]
// Rust 1.99 suggests `as_chunks` for constant-size `chunks_exact`. The RWKV
// kernels keep their verified, bit-exact loops until they are migrated and
// re-benchmarked separately.
#![allow(clippy::chunks_exact_to_as_chunks)]

// The feature controls only the primary engine used by the offline benchmark
// API.
const SMALL_MODEL: bool = cfg!(feature = "rwkv-sm40");
// kuma3's offline runtime runs the small model through this one
// (scheduler/rwkv/offline_engine.rs)
pub(crate) mod alternate;
mod answer_time;
mod answer_time_recal;
mod api;
pub mod paired;
mod runtime;
mod session_inputs;
#[cfg(test)]
mod session_inputs_tests;
pub use answer_time::AnswerTimeHistory;
pub use answer_time::AnswerTimePrediction;
pub use answer_time::ANSWER_TIME_BINS;
pub use answer_time::ANSWER_TIME_FEATURES;
pub use answer_time_recal::AnswerTimeRecalibration;
pub use answer_time_recal::TimedEvents;
pub use answer_time_recal::ANSWER_TIME_RECAL_SECONDS;
pub(crate) use runtime::ensemble_instant;
pub use runtime::AnswerTimeRecalibrator;
pub use runtime::ModelKind;
pub use runtime::RwkvRuntime;
pub use runtime::RwkvRuntimeState;
pub(crate) use runtime::TINY_INSTANT_ENSEMBLE_WEIGHT;
include!("engine.rs");
#[cfg(test)]
mod app_speed_bench;
#[cfg(test)]
mod checkpoint_compression_bench;
#[cfg(all(test, rwkv_vectors, not(feature = "rwkv-sm40")))]
#[path = "legacy_tests.rs"]
mod legacy_tests;
#[cfg(test)]
mod long_card_tests;
#[cfg(test)]
mod model_size_bench;
#[cfg(all(test, rwkv_vectors, feature = "rwkv-sm40"))]
#[path = "sm40_tests.rs"]
mod sm40_tests;

#[cfg(all(test, feature = "rwkv-sm40"))]
mod curve_reference_probe;

#[cfg(test)]
fn reference_vector(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/rwkv/testdata")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display()))
}
