// Copyright: Anki Software, LLC and contributors
// License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

#![cfg(test)]

use std::collections::HashSet;
use std::fs::File;
use std::io::Write;

use anki_io::read_file;
use anki_io::write_file;
use anki_proto::import_export::ImportAnkiPackageOptions;

use crate::import_export::package::ExportAnkiPackageOptions;
use crate::import_export::ImportError;
use crate::media::files::sha1_of_data;
use crate::media::MediaManager;
use crate::prelude::*;
use crate::search::SearchNode;
use crate::tests::open_fs_test_collection;
use crate::tests::DeckAdder;
use crate::tests::NoteAdder;

const SAMPLE_JPG: &str = "sample.jpg";
const SAMPLE_MP3: &str = "sample.mp3";
const SAMPLE_JS: &str = "_sample.js";
const JPG_DATA: &[u8] = b"1";
const MP3_DATA: &[u8] = b"2";
const JS_DATA: &[u8] = b"3";
const EXISTING_MP3_DATA: &[u8] = b"4";

#[test]
fn roundtrip() {
    roundtrip_inner(true);
    roundtrip_inner(false);
}

fn roundtrip_inner(legacy: bool) {
    let (mut src_col, src_tempdir) = open_fs_test_collection("src");
    let (mut target_col, _target_tempdir) = open_fs_test_collection("target");
    let apkg_path = src_tempdir.path().join("test.apkg");

    let (main_deck, sibling_deck) = src_col.add_sample_decks();
    let notetype = src_col.add_sample_notetype();
    let note = src_col.add_sample_note(&main_deck, &sibling_deck, &notetype);
    src_col.add_sample_media();
    target_col.add_conflicting_media();

    src_col
        .export_apkg(
            &apkg_path,
            ExportAnkiPackageOptions {
                with_scheduling: true,
                with_deck_configs: true,
                with_media: true,
                legacy,
            },
            SearchNode::from_deck_name("parent::sample"),
            None,
        )
        .unwrap();
    target_col
        .import_apkg(&apkg_path, ImportAnkiPackageOptions::default())
        .unwrap();

    target_col.assert_decks();
    target_col.assert_notetype(&notetype);
    target_col.assert_note_and_media(&note);

    target_col.undo().unwrap();
    target_col.assert_empty();
}

impl Collection {
    fn add_sample_decks(&mut self) -> (Deck, Deck) {
        let sample = self.add_named_deck("parent\x1fsample");
        self.add_named_deck("parent\x1fsample\x1fchild");
        let siblings = self.add_named_deck("siblings");

        (sample, siblings)
    }

    fn add_named_deck(&mut self, name: &str) -> Deck {
        let mut deck = Deck::new_normal();
        deck.name = NativeDeckName::from_native_str(name);
        self.add_deck(&mut deck).unwrap();
        deck
    }

    fn add_sample_notetype(&mut self) -> Notetype {
        let mut nt = Notetype {
            name: "sample".into(),
            ..Default::default()
        };
        nt.add_field("sample");
        nt.add_template("sample1", "{{sample}}", "<script src=_sample.js></script>");
        nt.add_template("sample2", "{{sample}}2", "");
        self.add_notetype(&mut nt, true).unwrap();
        nt
    }

    fn add_sample_note(
        &mut self,
        main_deck: &Deck,
        sibling_decks: &Deck,
        notetype: &Notetype,
    ) -> Note {
        let mut sample = notetype.new_note();
        sample.fields_mut()[0] = format!("<img src='{SAMPLE_JPG}'> [sound:{SAMPLE_MP3}]");
        sample.tags = vec!["sample".into()];
        self.add_note(&mut sample, main_deck.id).unwrap();

        let card = self
            .storage
            .get_card_by_ordinal(sample.id, 1)
            .unwrap()
            .unwrap();
        self.set_deck(&[card.id], sibling_decks.id).unwrap();

        sample
    }

    fn add_sample_media(&self) {
        self.add_media(&[
            (SAMPLE_JPG, JPG_DATA),
            (SAMPLE_MP3, MP3_DATA),
            (SAMPLE_JS, JS_DATA),
        ]);
    }

    fn add_conflicting_media(&mut self) {
        let mut file = File::create(self.media_folder.join(SAMPLE_MP3)).unwrap();
        file.write_all(EXISTING_MP3_DATA).unwrap();
    }

    fn assert_decks(&mut self) {
        let existing_decks: HashSet<_> = self
            .get_all_deck_names(true)
            .unwrap()
            .into_iter()
            .map(|(_, name)| name)
            .collect();
        for deck in ["parent", "parent::sample", "siblings"] {
            assert!(existing_decks.contains(deck));
        }
        assert!(!existing_decks.contains("parent::sample::child"));
    }

    fn assert_notetype(&mut self, notetype: &Notetype) {
        assert!(self.get_notetype(notetype.id).unwrap().is_some());
    }

    fn assert_note_and_media(&mut self, note: &Note) {
        let sha1 = sha1_of_data(MP3_DATA);
        let new_mp3_name = format!("sample-{}.mp3", hex::encode(sha1));
        let csums = MediaManager::new(&self.media_folder, &self.media_db)
            .unwrap()
            .all_checksums_as_is();

        for (fname, orig_data) in [
            (SAMPLE_JPG, JPG_DATA),
            (SAMPLE_MP3, EXISTING_MP3_DATA),
            (new_mp3_name.as_str(), MP3_DATA),
            (SAMPLE_JS, JS_DATA),
        ] {
            // data should have been copied correctly
            assert_eq!(read_file(self.media_folder.join(fname)).unwrap(), orig_data);
            // and checksums in media db should be valid
            assert_eq!(*csums.get(fname).unwrap(), sha1_of_data(orig_data));
        }

        let imported_note = self.storage.get_note(note.id).unwrap().unwrap();
        assert!(imported_note.fields()[0].contains(&new_mp3_name));
    }

    fn assert_empty(&self) {
        assert!(self.get_all_deck_names(true).unwrap().is_empty());
        assert!(self.storage.get_all_note_ids().unwrap().is_empty());
        assert!(self.storage.get_all_card_ids().unwrap().is_empty());
        assert!(self.storage.all_tags().unwrap().is_empty());
    }
}

fn export_and_reimport_with_fsrs_params(with_scheduling: bool) -> DeckConfig {
    let (mut src_col, src_tempdir) = open_fs_test_collection("src");
    let (mut target_col, _target_tempdir) = open_fs_test_collection("target");
    let apkg_path = src_tempdir.path().join("fsrs.apkg");

    let deck = DeckAdder::new("fsrs-deck")
        .with_config(|c| {
            c.name = "fsrs-config".into();
            c.inner.fsrs_params_4 = vec![0.1; 17];
            c.inner.fsrs_params_5 = vec![0.2; 19];
            c.inner.fsrs_params_6 = vec![0.3; 21];
        })
        .add(&mut src_col);
    NoteAdder::basic(&mut src_col)
        .deck(deck.id)
        .add(&mut src_col);

    src_col
        .export_apkg(
            &apkg_path,
            ExportAnkiPackageOptions {
                with_scheduling,
                with_deck_configs: true,
                with_media: false,
                legacy: false,
            },
            SearchNode::WholeCollection,
            None,
        )
        .unwrap();
    target_col
        .import_apkg(
            &apkg_path,
            ImportAnkiPackageOptions {
                with_scheduling: true,
                with_deck_configs: true,
                ..Default::default()
            },
        )
        .unwrap();

    target_col
        .storage
        .all_deck_config()
        .unwrap()
        .into_iter()
        .find(|c| c.name == "fsrs-config")
        .expect("custom config should have been imported")
}

#[test]
fn fsrs_params_preserved_on_export_with_scheduling() {
    let conf = export_and_reimport_with_fsrs_params(true);
    assert_eq!(conf.inner.fsrs_params_4.len(), 17);
    assert_eq!(conf.inner.fsrs_params_5.len(), 19);
    assert_eq!(conf.inner.fsrs_params_6.len(), 21);
}

#[test]
fn fsrs_params_stripped_on_export_without_scheduling() {
    let conf = export_and_reimport_with_fsrs_params(false);
    assert!(conf.inner.fsrs_params_4.is_empty());
    assert!(conf.inner.fsrs_params_5.is_empty());
    assert!(conf.inner.fsrs_params_6.is_empty());
}

#[test]
<<<<<<< HEAD
fn import_recognizes_an_exported_untouched_default_preset() -> Result<()> {
    let (mut source, directory) = open_fs_test_collection("default-preset-source");
    let config = source.storage.get_deck_config(DeckConfigId(1))?.unwrap();
    assert_eq!(config.mtime_secs, TimestampSecs(0));
    NoteAdder::basic(&mut source).add(&mut source);
    let id = source.get_first_card().id;
    // Both stability traces are present. Reconstructing from S90 alone loses them.
    source.storage.db.execute(
        r#"update cards set data = '{"s":20,"s_int":15,"s_fast":5,"d":6}' where id = ?"#,
        [id],
    )?;
    let stored = source.storage.get_card(id)?.unwrap().memory_state.unwrap();

    let import = |path: &std::path::Path, with_deck_configs, fsrs_version| -> Result<_> {
        let (mut target, _target_directory) = open_fs_test_collection("default-preset-target");
        target.set_config_bool(BoolKey::Fsrs, true, false)?;
        if let Some(version) = fsrs_version {
            let mut config = target.storage.get_deck_config(DeckConfigId(1))?.unwrap();
            config.inner.fsrs_version = version as i32;
            target.add_or_update_deck_config(&mut config)?;
        }
        target.import_apkg(
            path,
            ImportAnkiPackageOptions {
                with_scheduling: true,
                with_deck_configs,
                ..Default::default()
            },
        )?;
        Ok(target.storage.get_card(id)?.unwrap().memory_state.unwrap())
    };
    let path = directory.path().join("default.apkg");
    for legacy in [false, true] {
        for export_configs in [false, true] {
            source.export_apkg(
                &path,
                ExportAnkiPackageOptions {
                    legacy,
                    with_scheduling: true,
                    with_deck_configs: export_configs,
                    ..Default::default()
                },
                SearchNode::WholeCollection,
                None,
            )?;
            let imported = import(&path, true, None)?;
            assert_eq!(imported.stability, stored.stability);
            assert_ne!(import(&path, false, None)?, stored);
            if export_configs {
                assert_eq!(imported, stored);
                let fsrs6 = import(&path, true, Some(crate::deckconfig::FsrsVersion::Six))?;
                assert!(fsrs6.stability_fast.is_none());
            } else {
                assert_ne!(imported, stored);
            }
        }
    }
    // An unmarked archive can contain a user's saved import-dialog preference.
    // It provides no evidence the untouched preset was exported.
    source.set_config_bool(BoolKey::WithDeckConfigs, true, false)?;
    source.export_colpkg(&path, false, false)?;
    assert_ne!(import(&path, true, None)?, stored);
    Ok(())
}

fn export_card_with_memory_state(source: &mut Collection, path: &std::path::Path) -> Result<Card> {
    NoteAdder::basic(source).add(source);
    let card = source.get_first_card();
    source.storage.db.execute(
        r#"update cards set data = '{"s":20.0,"d":6.0}' where id = ?"#,
        [card.id],
    )?;
    source.export_apkg(
        path,
        ExportAnkiPackageOptions {
            with_scheduling: true,
            ..Default::default()
        },
        SearchNode::WholeCollection,
        None,
    )?;
    Ok(source.storage.get_card(card.id)?.unwrap())
}

#[test]
fn import_without_fsrs_preserves_the_packages_memory_state() -> Result<()> {
    let (mut source, directory) = open_fs_test_collection("sm2-source");
    let (mut target, _target_dir) = open_fs_test_collection("sm2-target");
    assert!(!target.get_config_bool(BoolKey::Fsrs));
    let path = directory.path().join("foreign.apkg");
    let original = export_card_with_memory_state(&mut source, &path)?;
    target.import_apkg(
        &path,
        ImportAnkiPackageOptions {
            with_scheduling: true,
            ..Default::default()
        },
    )?;
    let imported = target.storage.get_card(original.id)?.unwrap();
    assert_eq!(imported.memory_state, original.memory_state);
    assert_eq!(imported.desired_retention, original.desired_retention);
    assert_eq!(imported.decay, original.decay);
    Ok(())
}

#[test]
fn import_keeps_cards_when_fsrs_repair_fails() -> Result<()> {
    let (mut source, directory) = open_fs_test_collection("fsrs-repair-source");
    let (mut target, _target_dir) = open_fs_test_collection("fsrs-repair-target");
    target.set_config_bool(BoolKey::Fsrs, true, false)?;
    let path = directory.path().join("foreign.apkg");
    let card = export_card_with_memory_state(&mut source, &path)?;
    // The card insert succeeds; only the subsequent local repair fails.
    target.storage.db.execute_batch(
        "create temp trigger reject_repair before update of data on cards
         begin select raise(abort, 'fixture FSRS repair failure'); end",
    )?;
    target.import_apkg(
        &path,
        ImportAnkiPackageOptions {
            with_scheduling: true,
            ..Default::default()
        },
    )?;
    let imported = target.storage.get_card(card.id)?.unwrap();
    assert_eq!(imported.memory_state.unwrap().stability, 20.0);
    assert!(target.storage.get_note(imported.note_id)?.is_some());
    Ok(())
}

#[test]
=======
>>>>>>> 90581f54fce86ecf869154df404fcfe4fda46e4c
fn invalid_package_returns_import_error() {
    let (mut col, tempdir) = open_fs_test_collection("target");
    let apkg_path = tempdir.path().join("invalid.apkg");
    write_file(&apkg_path, b"not a zip archive").unwrap();

    let error = col
        .import_apkg(&apkg_path, ImportAnkiPackageOptions::default())
        .unwrap_err();

    assert_eq!(
        error,
        AnkiError::ImportError {
            source: ImportError::Corrupt
        }
    );
}
