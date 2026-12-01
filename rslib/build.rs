// Copyright: Anki Software, LLC and contributors
// License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

mod rust_interface;

use std::fs;
use std::path::Path;

use anki_proto_gen::descriptors_path;
use anyhow::Result;
use prost_reflect::DescriptorPool;

/// Where the RWKV model files go for the tests (not in the repository).
const RWKV_MODEL_DIR: &str = "../qt/aqt/rwkv_inference";
/// The model output vectors some RWKV tests compare against (not in the
/// repository either).
const RWKV_VECTOR_DIR: &str = "src/rwkv/testdata";

fn main() -> Result<()> {
    println!("cargo:rerun-if-changed=../out/buildhash");
    let buildhash = fs::read_to_string("../out/buildhash").unwrap_or_default();
    println!("cargo:rustc-env=BUILDHASH={buildhash}");

    let descriptors_path = descriptors_path();
    println!("cargo:rerun-if-changed={}", descriptors_path.display());
    let pool = DescriptorPool::decode(std::fs::read(descriptors_path)?.as_ref())?;
    rust_interface::write_rust_interface(&pool)?;

    // The RWKV weights have no public licence and are not committed. Tests
    // that read them run only when the files are placed locally; otherwise
    // they are ignored (rwkv_models) or not compiled (rwkv_vectors).
    println!("cargo::rustc-check-cfg=cfg(rwkv_models)");
    println!("cargo::rustc-check-cfg=cfg(rwkv_vectors)");
    println!("cargo::rustc-check-cfg=cfg(rwkv_session_vectors)");
    println!("cargo::rustc-check-cfg=cfg(rwkv_codec_vectors)");
    println!("cargo:rerun-if-changed={RWKV_MODEL_DIR}");
    println!("cargo:rerun-if-changed={RWKV_VECTOR_DIR}");
    if Path::new(RWKV_VECTOR_DIR)
        .join("session-inputs-vectors.json.gz")
        .is_file()
    {
        println!("cargo:rustc-cfg=rwkv_session_vectors");
    }
    // The model-dependent comparisons span these releases and both engine sizes.
    let models = [
        "sm101", "sm106", "sm113", "sm115", "sm118", "sm130io", "sm130th", "sm36", "sm40v2",
        "sm55", "sm56", "sm57", "sm72", "sm72e20", "sm72e25", "sm92", "sm98", "sm99",
    ]
    .iter()
    .all(|name| {
        Path::new(RWKV_MODEL_DIR)
            .join(name)
            .join("weights.f32.bin")
            .is_file()
    });
    if models {
        println!("cargo:rustc-cfg=rwkv_models");
    }
    if models
        && [
            "compact-state-big-vectors.json.gz",
            "legacy-time-vectors.json.gz",
            "legacy-vectors.json.gz",
            "lowrank-state-big-vectors.json.gz",
            "sm101-vectors.json.gz",
            "sm106-time-vectors.json.gz",
            "sm106-vectors.json.gz",
            "sm113-time-vectors.json.gz",
            "sm113-vectors.json.gz",
            "sm115-time-vectors.json.gz",
            "sm115-vectors.json.gz",
            "sm118-time-vectors.json.gz",
            "sm118-vectors.json.gz",
            "sm130io-time-vectors.json.gz",
            "sm130io-vectors.json.gz",
            "sm130th-time-vectors.json.gz",
            "sm130th-vectors.json.gz",
            "sm36-vectors.json.gz",
            "sm40-vectors.json.gz",
            "sm55-vectors.json.gz",
            "sm56-vectors.json.gz",
            "sm57-vectors.json.gz",
            "sm72-vectors.json.gz",
            "sm72e20-vectors.json.gz",
            "sm72e25-time-vectors.json.gz",
            "sm72e25-vectors.json.gz",
            "sm92-time-vectors.json.gz",
            "sm92-vectors.json.gz",
            "sm98-vectors.json.gz",
            "sm99-time-vectors.json.gz",
            "sm99-vectors.json.gz",
        ]
        .iter()
        .all(|name| Path::new(RWKV_VECTOR_DIR).join(name).is_file())
    {
        println!("cargo:rustc-cfg=rwkv_vectors");
    }
    if [
        "compact-state-codec.json.gz",
        "lowrank-state-codec-int6.json.gz",
        "lowrank-state-codec.json.gz",
        "time-recal-vectors.json.gz",
    ]
    .iter()
    .all(|name| Path::new(RWKV_VECTOR_DIR).join(name).is_file())
    {
        println!("cargo:rustc-cfg=rwkv_codec_vectors");
    }
    Ok(())
}
