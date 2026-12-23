// Copyright: Anki Software, LLC and contributors
// License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

use std::collections::HashMap;
use std::collections::HashSet;
use std::path::Path;

use anki_proto::import_export::campaign_review_counts::Group;
use anki_proto::import_export::CampaignNotetypeSelection;
use anki_proto::import_export::CampaignReviewCounts;
use anki_proto::import_export::ExportCampaignPackageRequest;
use serde_json::Map;
use serde_json::Value;
use unicase::UniCase;

use super::gather::ExchangeData;
use crate::deckconfig::DeckConfigInner;
use crate::notes::field_checksum;
use crate::notetype::SPECIAL_FIELDS;
use crate::prelude::*;
use crate::template::ParsedTemplate;
use crate::text::strip_html_preserving_media_filenames;

fn sharing_key(id: Option<i64>, name: &str) -> String {
    match id {
        Some(id) => format!("id:{id}:{name}"),
        None => format!("name:{name}"),
    }
}

/// Match Anki's case-insensitive uniqueness rule. Reserve selected real
/// names before creating replacements, so a collision never changes a name
/// the player explicitly selected or reuses another field's name.
fn reserve_campaign_name(reserved: &mut HashSet<UniCase<String>>, mut name: String) -> String {
    while !reserved.insert(UniCase::new(name.clone())) {
        name.push('+');
    }
    name
}

/// Rename structural field references in a selected layout, including filtered
/// and conditional references. Never send an unparseable layout or an unknown
/// field reference. Only separately selected names survive the mapping.
/// Free-form literal layout text is selected content.
fn campaign_layout(layout: &mut String, fields: &HashMap<String, Option<String>>) -> Result<()> {
    let Ok(mut parsed) = ParsedTemplate::from_text(layout) else {
        crate::invalid_input!("cannot anonymize a selected layout with invalid template syntax");
    };
    if parsed.all_referenced_field_names().into_iter().any(|name| {
        !name.is_empty() && !fields.contains_key(name) && !SPECIAL_FIELDS.contains(&name)
    }) {
        crate::invalid_input!("cannot anonymize a selected layout with an unknown field");
    }
    parsed.rename_and_remove_fields(fields);
    *layout = parsed.template_to_string();
    Ok(())
}

/// Replace user-written deck text. Each name component becomes `Deck <id>` of
/// the deck at that level, so the hierarchy survives without the names.
fn anonymize_decks(decks: &mut [Deck]) -> Result<()> {
    let ids: HashMap<String, DeckId> = decks
        .iter()
        .map(|d| (d.name.as_native_str().to_owned(), d.id))
        .collect();
    for deck in decks {
        let mut prefix = String::new();
        let mut components = Vec::new();
        for (level, component) in deck.name.components().enumerate() {
            if level > 0 {
                prefix.push('\x1f');
            }
            prefix.push_str(component);
            components.push(match ids.get(&prefix) {
                Some(id) => format!("Deck {}", id.0),
                None => format!("Deck {}-{level}", deck.id.0),
            });
        }
        deck.name = NativeDeckName::from_native_str(components.join("\x1f"));
        let respect_subdeck_minimums = deck.rwkv_respect_subdeck_minimums();
        deck.common.other.clear();
        deck.set_rwkv_respect_subdeck_minimums(respect_subdeck_minimums)?;
        match &mut deck.kind {
            DeckKind::Normal(normal) => normal.description.clear(),
            DeckKind::Filtered(filtered) => {
                for term in &mut filtered.search_terms {
                    term.search.clear();
                }
            }
        }
    }
    Ok(())
}

/// Keep only the scheduling flags read straight from a preset's `other` JSON.
/// The fork fields also stored there are restored into `inner` on load and
/// written back on save, so they need no copy here.
fn preset_scheduling_other(other: &[u8]) -> Vec<u8> {
    let Ok(Value::Object(source)) = serde_json::from_slice(other) else {
        return vec![];
    };
    let mut kept: Map<String, Value> = [
        "fsrs7IncludeSameDayOptimize",
        "fsrs7IncludeSameDayEvaluate",
        "fsrs7EnableSchedulingPenalties",
    ]
    .into_iter()
    .filter_map(|key| {
        Some((
            key.into(),
            source.get(key).filter(|v| v.is_boolean())?.clone(),
        ))
    })
    .collect();
    let options: Map<String, Value> = ["intraday_learning_mix", "intraday_learning_before_reviews"]
        .into_iter()
        .filter_map(|key| {
            let value = source.get("jschoreels.deckoptions")?.get(key)?;
            (value.is_number() || value.is_boolean()).then(|| (key.into(), value.clone()))
        })
        .collect();
    if !options.is_empty() {
        kept.insert("jschoreels.deckoptions".into(), options.into());
    }
    if kept.is_empty() {
        vec![]
    } else {
        serde_json::to_vec(&kept).unwrap_or_default()
    }
}

/// Copy reviewed scheduling options. Free-form text and future preset fields
/// stay at their default until their disclosure is reviewed.
fn campaign_preset(source: DeckConfigInner) -> DeckConfigInner {
    DeckConfigInner {
        learn_steps: source.learn_steps,
        relearn_steps: source.relearn_steps,
        fsrs_params_4: source.fsrs_params_4,
        fsrs_params_5: source.fsrs_params_5,
        fsrs_params_6: source.fsrs_params_6,
        fsrs_params_7: source.fsrs_params_7,
        fsrs_minimum_interval_secs: source.fsrs_minimum_interval_secs,
        fsrs_dynamic_desired_retention_enabled: source.fsrs_dynamic_desired_retention_enabled,
        fsrs_dynamic_desired_retention_params: source.fsrs_dynamic_desired_retention_params,
        fsrs_dynamic_desired_retention_weights: source.fsrs_dynamic_desired_retention_weights,
        fsrs_dynamic_desired_retention_avg_drs: source.fsrs_dynamic_desired_retention_avg_drs,
        fsrs_dynamic_desired_retention_min: source.fsrs_dynamic_desired_retention_min,
        fsrs_dynamic_desired_retention_max: source.fsrs_dynamic_desired_retention_max,
        fsrs_dynamic_desired_retention_fsrs_eq_weights: source
            .fsrs_dynamic_desired_retention_fsrs_eq_weights,
        fsrs_dynamic_desired_retention_fsrs_eq_drs: source
            .fsrs_dynamic_desired_retention_fsrs_eq_drs,
        fsrs_dynamic_desired_retention_clamp: source.fsrs_dynamic_desired_retention_clamp,
        fsrs_dynamic_desired_retention_fixed_target_weights: source
            .fsrs_dynamic_desired_retention_fixed_target_weights,
        fsrs_dynamic_desired_retention_fixed_target_drs: source
            .fsrs_dynamic_desired_retention_fixed_target_drs,
        new_per_day: source.new_per_day,
        reviews_per_day: source.reviews_per_day,
        include_suspended_cards_in_learnable_pool: source.include_suspended_cards_in_learnable_pool,
        suspended_card_order: source.suspended_card_order,
        new_per_day_minimum: source.new_per_day_minimum,
        initial_ease: source.initial_ease,
        easy_multiplier: source.easy_multiplier,
        hard_multiplier: source.hard_multiplier,
        lapse_multiplier: source.lapse_multiplier,
        interval_multiplier: source.interval_multiplier,
        maximum_review_interval: source.maximum_review_interval,
        minimum_lapse_interval: source.minimum_lapse_interval,
        graduating_interval_good: source.graduating_interval_good,
        graduating_interval_easy: source.graduating_interval_easy,
        new_card_insert_order: source.new_card_insert_order,
        new_card_gather_priority: source.new_card_gather_priority,
        new_card_sort_order: source.new_card_sort_order,
        new_mix: source.new_mix,
        review_order: source.review_order,
        interday_learning_mix: source.interday_learning_mix,
        leech_action: source.leech_action,
        leech_threshold: source.leech_threshold,
        leech_only_if_young: source.leech_only_if_young,
        rwkv_review_enabled: source.rwkv_review_enabled,
        rwkv_review_batch_size: source.rwkv_review_batch_size,
        rwkv_review_refresh_interval: source.rwkv_review_refresh_interval,
        rwkv_review_refresh_on_exit: source.rwkv_review_refresh_on_exit,
        rwkv_review_allow_same_day_review: source.rwkv_review_allow_same_day_review,
        rwkv_review_instant_order_enabled: source.rwkv_review_instant_order_enabled,
        rwkv_review_dynamic_preset_replay: source.rwkv_review_dynamic_preset_replay,
        rwkv_review_candidate_refresh_enabled: source.rwkv_review_candidate_refresh_enabled,
        rwkv_review_min_intervening_reviews: source.rwkv_review_min_intervening_reviews,
        rwkv_review_min_elapsed_secs: source.rwkv_review_min_elapsed_secs,
        rwkv_review_first_review_elapsed_from_card_creation: source
            .rwkv_review_first_review_elapsed_from_card_creation,
        rwkv_review_enforce_grade_order: source.rwkv_review_enforce_grade_order,
        rwkv_review_minimum_reviews_per_day: source.rwkv_review_minimum_reviews_per_day,
        rwkv_review_new_cards_ignore_minimum_reviews: source
            .rwkv_review_new_cards_ignore_minimum_reviews,
        same_day_reviews_ignore_review_limit: source.same_day_reviews_ignore_review_limit,
        rwkv_review_precompute_next_card: source.rwkv_review_precompute_next_card,
        disable_autoplay: source.disable_autoplay,
        cap_answer_time_to_secs: source.cap_answer_time_to_secs,
        show_timer: source.show_timer,
        stop_timer_on_answer: source.stop_timer_on_answer,
        seconds_to_show_question: source.seconds_to_show_question,
        seconds_to_show_answer: source.seconds_to_show_answer,
        question_action: source.question_action,
        answer_action: source.answer_action,
        wait_for_audio: source.wait_for_audio,
        skip_question_when_replaying_answer: source.skip_question_when_replaying_answer,
        bury_new: source.bury_new,
        bury_reviews: source.bury_reviews,
        bury_interday_learning: source.bury_interday_learning,
        desired_retention: source.desired_retention,
        easy_days_percentages: source.easy_days_percentages,
        review_fuzz_base: source.review_fuzz_base,
        review_fuzz_factor_short: source.review_fuzz_factor_short,
        review_fuzz_factor_mid: source.review_fuzz_factor_mid,
        review_fuzz_factor_long: source.review_fuzz_factor_long,
        review_fuzz_enabled: source.review_fuzz_enabled,
        fsrs_version: source.fsrs_version,
        historical_retention: source.historical_retention,
        other: preset_scheduling_other(&source.other),
        ..Default::default()
    }
}

// Filtered study does not change a card's home deck.
const CAMPAIGN_CARDS: &str = "select c.id as cid, c.nid, n.mid,
    case when c.odid != 0 then c.odid else c.did end as home_deck_id
    from cards c join notes n on n.id = c.nid";

impl Collection {
    pub(super) fn campaign_review_counts(&self) -> Result<CampaignReviewCounts> {
        // The campaign counts graded answers. Scheduling-only entries travel
        // with the matching card's history but do not count as reviews.
        let groups = self
            .storage
            .db
            .prepare(&format!(
                "select home_deck_id, mid, count(*) from ({CAMPAIGN_CARDS}) c
             join revlog r on r.cid = c.cid
             where r.ease between 1 and 4 and r.type in (0,1,2,3)
             group by home_deck_id, mid"
            ))?
            .query_map([], |row| {
                Ok(Group {
                    home_deck_id: row.get(0)?,
                    notetype_id: row.get(1)?,
                    reviews: row.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(CampaignReviewCounts { groups })
    }

    /// Build a fresh database so excluded text cannot survive in sort caches,
    /// unused SQLite pages, or unrelated profile/add-on configuration.
    pub(super) fn write_campaign_package(
        &mut self,
        request: ExportCampaignPackageRequest,
    ) -> Result<()> {
        // Standalone exports can precede registration. Once the collection has
        // an ID, sync may have replaced the one the caller saw.
        const ID_KEY: &str = "donationCampaignCollectionId";
        if self
            .storage
            .get_config_value::<String>(ID_KEY)?
            .is_some_and(|id| id != request.collection_id)
        {
            crate::invalid_input!("the campaign collection ID changed before export");
        }

        // Keep the uncompressed snapshot next to the package so the desktop
        // can remove both on profile open after an interrupted export.
        let parent = Path::new(&request.out_path)
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let directory = tempfile::tempdir_in(parent)?;
        let mut snapshot = Self::new_minimal(directory.path().join("collection.anki2"))?;
        // The snapshot is discarded if the export fails, so it needs no
        // crash safety. Skipping it roughly halves the time the export holds
        // the user's collection.
        snapshot
            .storage
            .db
            .pragma_update(None, "journal_mode", "memory")?;
        snapshot
            .storage
            .db
            .pragma_update(None, "synchronous", "off")?;
        let choices: HashMap<_, _> = request
            .selections
            .into_iter()
            .map(|s| (NotetypeId(s.notetype_id), s))
            .collect();
        self.storage.with_searched_cards_table(false, || {
            self.storage.db.execute(
                &format!("insert into search_cids select cid from ({CAMPAIGN_CARDS})
                    where home_deck_id in (select value from json_each(?1))
                    and mid in (select value from json_each(?2))"),
                [
                    serde_json::to_string(&request.home_deck_ids)?,
                    serde_json::to_string(&choices.keys().map(|id| id.0).collect::<Vec<_>>())?,
                ],
            )?;
            // The search_nids table is built by hand: master's search writer
            // fills it from a search string, and this export has search_cids instead.
            self.storage.setup_searched_notes_table()?;
            let copied = (|| {
                self.storage.db.execute(
                    "insert into search_nids select distinct nid from cards where id in search_cids",
                    [],
                )?;
                self.copy_campaign_selection(&mut snapshot, &choices)
            })();
            self.storage.clear_searched_notes_table()?;
            copied
        })?;
        snapshot.set_creation_stamp(self.storage.creation_stamp()?)?;
        snapshot.set_creation_utc_offset(self.get_creation_utc_offset())?;
        snapshot.set_config(ID_KEY, &request.collection_id)?;
        snapshot.export_colpkg(request.out_path, false, false)
    }

    fn copy_campaign_selection(
        &self,
        snapshot: &mut Collection,
        choices: &HashMap<NotetypeId, CampaignNotetypeSelection>,
    ) -> Result<()> {
        let mut fields_by_type = HashMap::new();
        let mut notetypes = self.storage.get_notetypes_for_search_notes()?;
        // Reserve explicitly selected existing note type names before assigning
        // any synthetic names. Old selections cannot match a renamed type.
        let mut reserved_types: HashSet<_> = notetypes
            .iter()
            .filter(|nt| {
                choices
                    .get(&nt.id)
                    .is_some_and(|choice| choice.notetype_name.as_deref() == Some(nt.name.as_str()))
            })
            .map(|nt| UniCase::new(nt.name.clone()))
            .collect();
        for nt in &mut notetypes {
            let choice = choices.get(&nt.id).or_not_found(nt.id)?;
            let fields: Vec<bool> = nt
                .fields
                .iter()
                .map(|f| choice.fields.contains(&sharing_key(f.config.id, &f.name)))
                .collect();
            // Sharing field text and sharing its name are independent. Match
            // the exact source key before renaming; reserve every selected
            // name so anonymized ordinals cannot collide with them.
            let shared_names: Vec<_> = nt
                .fields
                .iter()
                .map(|field| {
                    choice
                        .field_names
                        .contains(&sharing_key(field.config.id, &field.name))
                })
                .collect();
            let mut reserved_fields: HashSet<_> = nt
                .fields
                .iter()
                .zip(&shared_names)
                .filter(|(_, shared)| **shared)
                .map(|(field, _)| UniCase::new(field.name.clone()))
                .collect();
            let mut field_renames = HashMap::new();
            for (index, field) in nt.fields.iter_mut().enumerate() {
                // Editor preferences and arbitrary extension data are never
                // selected, even when the name or field text is shared.
                field.config.description.clear();
                field.config.font_name.clear();
                field.config.other.clear();
                let name = if shared_names[index] {
                    field.name.clone()
                } else {
                    reserve_campaign_name(&mut reserved_fields, format!("Field {index}"))
                };
                field_renames.insert(field.name.clone(), Some(name.clone()));
                field.name = name;
            }
            if choice.notetype_name.as_deref() != Some(nt.name.as_str()) {
                nt.name =
                    reserve_campaign_name(&mut reserved_types, format!("Note type {}", nt.id.0));
            }
            fields_by_type.insert(nt.id, (nt.config.sort_field_idx as usize, fields));
            let mut has_template = false;
            for (index, template) in nt.templates.iter_mut().enumerate() {
                if choice
                    .templates
                    .contains(&sharing_key(template.config.id, &template.name))
                {
                    has_template = true;
                    campaign_layout(&mut template.config.q_format, &field_renames)?;
                    campaign_layout(&mut template.config.a_format, &field_renames)?;
                    campaign_layout(&mut template.config.q_format_browser, &field_renames)?;
                    campaign_layout(&mut template.config.a_format_browser, &field_renames)?;
                    template.config.other.clear();
                    template.config.browser_font_name.clear();
                } else {
                    template.config = Default::default();
                }
                // The original template name is user text, even when its layout is selected.
                // Match the source choice first, then retain only its ordinal.
                template.name = format!("Template {index}");
            }
            if !has_template {
                nt.config.css.clear();
                nt.config.latex_pre.clear();
                nt.config.latex_post.clear();
            }
            nt.config.other.clear();
        }
        let mut decks = self.gather_decks(true, false)?;
        anonymize_decks(&mut decks)?;
        let mut deck_configs = self.gather_deck_configs(&decks, true)?;
        for config in &mut deck_configs {
            config.name = format!("Preset {}", config.id.0);
            config.inner = campaign_preset(std::mem::take(&mut config.inner));
        }
        let data = ExchangeData {
            notetypes,
            decks,
            deck_configs,
            revlog: self
                .storage
                .get_revlog_entries_for_searched_cards_in_card_order()?,
            ..Default::default()
        };
        snapshot.insert_data(&data)?;
        drop(data);
        snapshot.transact_no_undo(|copy| {
            self.storage.for_each_note_in_search(|mut note| {
                let (sort_idx, selected) = fields_by_type
                    .get(&note.notetype_id)
                    .or_not_found(note.notetype_id)?;
                // A GUID can be any text a CSV import supplied. The note ID is
                // already exported, unique, and stable across donations.
                note.guid = note.id.0.to_string();
                for (index, value) in note.fields_mut().iter_mut().enumerate() {
                    if selected.get(index) != Some(&true) {
                        value.clear();
                    }
                }
                // Stored values were validated when written, so skip the costly
                // prepare_for_update(), but recompute the sort field and
                // checksum as it does: a stale stored cache could still hold
                // the text of a field that is not shared.
                let first = strip_html_preserving_media_filenames(&note.fields()[0]);
                note.checksum = Some(field_checksum(&first));
                note.sort_field = Some(
                    strip_html_preserving_media_filenames(
                        note.fields()
                            .get(*sort_idx)
                            .map(AsRef::as_ref)
                            .unwrap_or(""),
                    )
                    .into(),
                );
                note.tags.clear();
                copy.storage.add_or_update_note(&note)
            })?;
            self.storage.for_each_card_in_search(|mut card| {
                self.storage.populate_rwkv_history_reset(&mut card)?;
                card.custom_data.clear();
                copy.storage.add_or_update_card(&card)
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use std::fs::File;

    use anki_proto::import_export::CampaignNotetypeSelection;
    use zip::ZipArchive;

    use super::*;
    use crate::collection::CollectionBuilder;
    use crate::revlog::RevlogEntry;

    #[test]
    fn campaign_refuses_stale_collection_id() -> Result<()> {
        let mut source = Collection::new();
        let nt = source.basic_notetype();
        let note = NoteAdder::new(&nt)
            .fields(&["front", "back"])
            .add(&mut source);
        let card = source.storage.all_cards_of_note(note.id)?.remove(0);
        let dir = tempfile::tempdir()?;
        let current = "3a3b97bd-5dc9-4da9-bea1-1531d0f29000";
        let old = "3a3b97bd-5dc9-4da9-bea1-1531d0f29001";
        let request = |path: &Path, id: &str| ExportCampaignPackageRequest {
            out_path: path.to_str().unwrap().into(),
            collection_id: id.into(),
            home_deck_ids: vec![card.original_or_current_deck_id().0],
            selections: vec![CampaignNotetypeSelection {
                notetype_id: nt.id.0,
                ..Default::default()
            }],
        };

        // Sync changed the collection's ID after the caller captured the old
        // one. A matching request still produces a normal package.
        source.set_config("donationCampaignCollectionId", &current)?;
        let matching = dir.path().join("matching.colpkg");
        source.write_campaign_package(request(&matching, current))?;
        assert!(matching.is_file());

        let stale = dir.path().join("stale.colpkg");
        assert!(
            source.write_campaign_package(request(&stale, old)).is_err(),
            "a stale collection ID must not label a fresh export"
        );
        assert!(!stale.exists());
        assert_eq!(
            source.get_config_optional::<String, _>("donationCampaignCollectionId"),
            Some(current.into())
        );
        Ok(())
    }

    #[test]
    fn campaign_writes_only_selected_content_and_preserves_review_history() -> Result<()> {
        let mut source = Collection::new();
        let mut nt = source.basic_notetype();
        nt.templates[0].config.q_format = "private-layout-8672 {{Front}}".into();
        nt.templates[0].config.a_format_browser = "private-browser-8672".into();
        nt.config.css = "/* private-style-8672 */".into();
        // The kept field is the sort field, the cleared one feeds the checksum.
        nt.config.sort_field_idx = 1;
        source.update_notetype(&mut nt, false)?;
        let note = NoteAdder::new(&nt)
            .fields(&["private-sort-field-8672", "shared definition"])
            .add(&mut source);
        let card = source.storage.all_cards_of_note(note.id)?.remove(0);
        let review = RevlogEntry {
            id: RevlogId(123456),
            cid: card.id,
            button_chosen: 3,
            ..Default::default()
        };
        source.storage.add_revlog_entry(&review, false)?;
        let dir = tempfile::tempdir()?;
        let package = dir.path().join("campaign.colpkg");
        let field = &nt.fields[1];
        source.write_campaign_package(ExportCampaignPackageRequest {
            out_path: package.to_str().unwrap().into(),
            collection_id: "test-donor".into(),
            home_deck_ids: vec![card.original_or_current_deck_id().0],
            selections: vec![CampaignNotetypeSelection {
                notetype_id: nt.id.0,
                fields: vec![sharing_key(field.config.id, &field.name)],
                templates: vec![],
                ..Default::default()
            }],
        })?;
        // The tests read the package back; a zip error here is a test failure, not
        // AnkiError.
        let mut archive =
            ZipArchive::new(File::open(package)?).expect("the package is a zip archive");
        let bytes = zstd::decode_all(
            archive
                .by_name("collection.anki21b")
                .expect("the collection is inside"),
        )?;
        for marker in [
            "private-sort-field-8672",
            "private-layout-8672",
            "private-browser-8672",
            "private-style-8672",
        ] {
            assert!(
                !bytes.windows(marker.len()).any(|w| w == marker.as_bytes()),
                "{marker}"
            );
        }
        let db = dir.path().join("copy.anki2");
        std::fs::write(&db, bytes)?;
        let copy = CollectionBuilder::new(db).build()?;
        assert_eq!(
            copy.storage.get_note(note.id)?.unwrap().fields(),
            &["", "shared definition"]
        );
        let copied_note = copy.storage.get_note(note.id)?.unwrap();
        assert_eq!(copied_note.sort_field.as_deref(), Some("shared definition"));
        assert_eq!(copied_note.checksum, Some(field_checksum("")));
        assert_eq!(copy.storage.all_cards_of_note(note.id)?, [card]);
        assert_eq!(
            copy.storage.get_all_revlog_entries_in_card_order()?,
            [review]
        );
        assert_eq!(source.storage.get_note(note.id)?.unwrap(), note);
        assert_eq!(source.get_notetype(nt.id)?.unwrap().templates, nt.templates);
        Ok(())
    }

    #[test]
    fn campaign_strips_user_text_but_keeps_deck_structure_and_presets() -> Result<()> {
        let mut source = Collection::new();
        let mut nt = source.basic_notetype();
        nt.fields[1].config.description = "private-description-8672".into();
        nt.templates[0].name = "private-selected-template-name-8672".into();
        source.update_notetype(&mut nt, false)?;
        let mut excluded = source.basic_notetype();
        excluded.id = NotetypeId(0);
        excluded.name = "private-notetype-8672".into();
        excluded.fields[0].name = "private-fieldname-8672".into();
        excluded.templates[0].name = "private-template-8672".into();
        excluded.templates[0].config.q_format = "{{private-fieldname-8672}}".into();
        source.add_notetype(&mut excluded, false)?;

        let mut preset = DeckConfig {
            name: "private-preset-8672".into(),
            ..Default::default()
        };
        preset.inner.desired_retention = 0.83;
        preset.inner.new_per_day = 7;
        preset.inner.param_search = "private-paramsearch-8672".into();
        preset.inner.new_card_gather_field = "private-gather-field-8672".into();
        preset.inner.ignore_revlogs_before_date = "private-revlog-setting-8672".into();
        preset.inner.other = serde_json::to_vec(&serde_json::json!({
            "jschoreels.deckoptions": {"intraday_learning_mix": 1},
            "fsrsEvaluationSearch": "private-evalsearch-8672",
        }))?;
        source.add_or_update_deck_config(&mut preset)?;
        let preset = source.storage.get_deck_config(preset.id)?.unwrap();
        let mut child =
            source.get_or_create_normal_deck("private-parent-8672::private-child-8672")?;
        child.normal_mut()?.config_id = preset.id.0;
        child.normal_mut()?.description = "private-deckdesc-8672".into();
        child.set_rwkv_respect_subdeck_minimums(true)?;
        source.update_deck(&mut child)?;
        let parent = source.get_or_create_normal_deck("private-parent-8672")?;
        let mut filtered = Deck::new_filtered();
        filtered.name = NativeDeckName::from_human_name("private-filtered-8672");
        filtered.filtered_mut()?.search_terms[0].search = "private-search-8672".into();
        source.add_deck(&mut filtered)?;

        let mut note = NoteAdder::new(&nt)
            .fields(&["front", "back"])
            .deck(child.id)
            .add(&mut source);
        note.tags = vec!["private-tag-8672".into()];
        source.update_note(&mut note)?;
        let mut card = source.storage.all_cards_of_note(note.id)?.remove(0);
        card.original_deck_id = child.id;
        card.deck_id = filtered.id;
        card.custom_data = r#"{"x":"private-custom-8672"}"#.into();
        source.storage.update_card(&card)?;

        let dir = tempfile::tempdir()?;
        let package = dir.path().join("campaign.colpkg");
        source.write_campaign_package(ExportCampaignPackageRequest {
            out_path: package.to_str().unwrap().into(),
            collection_id: "test-donor".into(),
            home_deck_ids: vec![card.original_or_current_deck_id().0],
            selections: vec![CampaignNotetypeSelection {
                notetype_id: nt.id.0,
                fields: nt
                    .fields
                    .iter()
                    .map(|f| sharing_key(f.config.id, &f.name))
                    .collect(),
                templates: vec![],
                ..Default::default()
            }],
        })?;
        // The tests read the package back; a zip error here is a test failure, not
        // AnkiError.
        let mut archive =
            ZipArchive::new(File::open(package)?).expect("the package is a zip archive");
        let bytes = zstd::decode_all(
            archive
                .by_name("collection.anki21b")
                .expect("the collection is inside"),
        )?;
        for marker in [
            "private-description-8672",
            "private-selected-template-name-8672",
            "private-notetype-8672",
            "private-fieldname-8672",
            "private-template-8672",
            "private-preset-8672",
            "private-paramsearch-8672",
            "private-gather-field-8672",
            "private-revlog-setting-8672",
            "private-evalsearch-8672",
            "private-parent-8672",
            "private-child-8672",
            "private-deckdesc-8672",
            "private-filtered-8672",
            "private-search-8672",
            "private-tag-8672",
            "private-custom-8672",
        ] {
            assert!(
                !bytes.windows(marker.len()).any(|w| w == marker.as_bytes()),
                "{marker}"
            );
        }
        let db = dir.path().join("copy.anki2");
        std::fs::write(&db, bytes)?;
        let mut copy = CollectionBuilder::new(db).build()?;

        let copied_child = copy.storage.get_deck(child.id)?.unwrap();
        assert_eq!(
            copied_child.human_name(),
            format!("Deck {}::Deck {}", parent.id.0, child.id.0)
        );
        assert_eq!(copied_child.config_id(), Some(preset.id));
        assert!(copied_child.rwkv_respect_subdeck_minimums());
        let copied_filtered = copy.storage.get_deck(filtered.id)?.unwrap();
        let terms = &copied_filtered.filtered()?.search_terms;
        assert_eq!(terms.len(), 2);
        assert_eq!(terms[0].limit, 100);
        assert!(terms.iter().all(|t| t.search.is_empty()));

        let copied_preset = copy.storage.get_deck_config(preset.id)?.unwrap();
        assert_eq!(copied_preset.name, format!("Preset {}", preset.id.0));
        assert_eq!(
            copied_preset.intraday_learning_mix(),
            preset.intraday_learning_mix()
        );
        assert_ne!(
            preset.intraday_learning_mix(),
            crate::deckconfig::ReviewMix::MixWithReviews
        );
        assert_eq!(
            copied_preset.inner,
            crate::deckconfig::DeckConfigInner {
                param_search: String::new(),
                new_card_gather_field: String::new(),
                ignore_revlogs_before_date: String::new(),
                other: copied_preset.inner.other.clone(),
                ..preset.inner.clone()
            }
        );

        assert!(copy.get_notetype(excluded.id)?.is_none());
        let copied_nt = copy.get_notetype(nt.id)?.unwrap();
        // Field and notetype names are not shared: only the note type id and
        // each field's ordinal travel with the package (Server#190, question 7).
        assert_eq!(copied_nt.name, format!("Note type {}", nt.id.0));
        for (index, field) in copied_nt.fields.iter().enumerate() {
            assert_eq!(field.name, format!("Field {index}"));
        }
        assert_eq!(copied_nt.templates[0].name, "Template 0");
        assert_eq!(
            source.get_notetype(nt.id)?.unwrap().templates[0].name,
            "private-selected-template-name-8672"
        );
        // With no template selected the styling text counts as user text too, so the
        // copy keeps the structure but drops the css and the latex scaffolding.
        let mut expected_config = nt.config.clone();
        expected_config.css.clear();
        expected_config.latex_pre.clear();
        expected_config.latex_post.clear();
        expected_config.other.clear();
        assert_eq!(copied_nt.config, expected_config);
        let copied_note = copy.storage.get_note(note.id)?.unwrap();
        assert!(copied_note.tags.is_empty());
        assert_eq!(copied_note.fields(), note.fields());
        let stored = source.storage.get_note(note.id)?.unwrap();
        assert_eq!(copied_note.sort_field, stored.sort_field);
        assert_eq!(copied_note.checksum, stored.checksum);
        card.custom_data.clear();
        assert_eq!(copy.storage.all_cards_of_note(note.id)?, [card]);
        assert_eq!(source.storage.get_note(note.id)?.unwrap(), note);
        Ok(())
    }

    #[test]
    fn selected_campaign_layouts_fail_closed_on_unrecognized_references() {
        let fields = HashMap::from([("Front".to_string(), Some("Field 0".to_string()))]);
        for invalid in ["{{#Front}}", "{{unknown-private-reference}}"] {
            let mut layout = invalid.to_string();
            assert!(campaign_layout(&mut layout, &fields).is_err());
        }
    }

    #[test]
    fn selected_campaign_layouts_use_anonymized_field_references() -> Result<()> {
        let mut source = Collection::new();
        let mut nt = source.basic_notetype();
        let private = "private-selected-field-5927";
        nt.fields[0].name = private.into();
        source.update_notetype(&mut nt, false)?;
        nt.templates[0].config.q_format = concat!(
            "{{#private-selected-field-5927}} ",
            "{{type:private-selected-field-5927}} ",
            "{{/private-selected-field-5927}}",
        )
        .into();
        nt.templates[0].config.a_format = concat!(
            "{{FrontSide}} {{^private-selected-field-5927}} ",
            "{{Back}} {{/private-selected-field-5927}}",
        )
        .into();
        nt.templates[0].config.q_format_browser = "{{private-selected-field-5927}}".into();
        nt.templates[0].config.a_format_browser = "{{Back}}".into();
        source.update_notetype(&mut nt, false)?;
        let note = NoteAdder::new(&nt)
            .fields(&["private-content-5927", "another private-content-5927"])
            .add(&mut source);
        let card = source.storage.all_cards_of_note(note.id)?.remove(0);
        let dir = tempfile::tempdir()?;
        let package = dir.path().join("campaign.colpkg");
        source.write_campaign_package(ExportCampaignPackageRequest {
            out_path: package.to_str().unwrap().into(),
            collection_id: "test-donor".into(),
            home_deck_ids: vec![card.original_or_current_deck_id().0],
            selections: vec![CampaignNotetypeSelection {
                notetype_id: nt.id.0,
                fields: vec![],
                templates: vec![sharing_key(
                    nt.templates[0].config.id,
                    &nt.templates[0].name,
                )],
                ..Default::default()
            }],
        })?;
        let mut archive =
            ZipArchive::new(File::open(package)?).expect("the package is a zip archive");
        let bytes = zstd::decode_all(
            archive
                .by_name("collection.anki21b")
                .expect("the collection is inside"),
        )?;
        for marker in [private, "private-content-5927"] {
            assert!(
                !bytes.windows(marker.len()).any(|w| w == marker.as_bytes()),
                "{marker}"
            );
        }
        let db = dir.path().join("copy.anki2");
        std::fs::write(&db, bytes)?;
        let mut copy = CollectionBuilder::new(db).build()?;
        let copied = copy.get_notetype(nt.id)?.unwrap();
        let layout = &copied.templates[0].config;
        assert_eq!(copied.fields[0].name, "Field 0");
        assert_eq!(
            layout.q_format,
            "{{#Field 0}} {{type:Field 0}} {{/Field 0}}"
        );
        assert_eq!(
            layout.a_format,
            "{{FrontSide}} {{^Field 0}} {{Field 1}} {{/Field 0}}"
        );
        assert_eq!(layout.q_format_browser, "{{Field 0}}");
        assert_eq!(layout.a_format_browser, "{{Field 1}}");
        assert_eq!(source.get_notetype(nt.id)?.unwrap().fields[0].name, private);
        assert_eq!(source.get_notetype(nt.id)?.unwrap().templates, nt.templates);
        Ok(())
    }

    #[test]
    fn campaign_names_require_separate_current_selections() -> Result<()> {
        let mut source = Collection::new();
        let mut nt = source.basic_notetype();
        let type_name = "private-type-name-4371";
        let field_name = "private-field-name-4371";
        let selected = "field 0";
        nt.name = type_name.into();
        nt.fields[0].name = field_name.into();
        nt.fields[1].name = selected.into();
        nt.templates[0].name = "private-template-name-4371".into();
        source.update_notetype(&mut nt, false)?;
        nt.templates[0].config.q_format = "{{private-field-name-4371}}".into();
        nt.templates[0].config.a_format = "{{FrontSide}} {{field 0}}".into();
        source.update_notetype(&mut nt, false)?;
        let note = NoteAdder::new(&nt)
            .fields(&["private-front-4371", "private-back-4371"])
            .add(&mut source);
        let card = source.storage.all_cards_of_note(note.id)?.remove(0);
        let dir = tempfile::tempdir()?;

        // Explicit names only: do not copy field text or real template names. The
        // selected field deliberately collides with the first anonymized ordinal.
        for (index, current) in [true, false].into_iter().enumerate() {
            let package = dir.path().join(format!("names-{index}.colpkg"));
            let notetype_name = if current { type_name } else { "old-type-name" };
            let field_name_choice = if current { selected } else { "old-field-name" };
            source.write_campaign_package(ExportCampaignPackageRequest {
                out_path: package.to_str().unwrap().into(),
                collection_id: "test-donor".into(),
                home_deck_ids: vec![card.original_or_current_deck_id().0],
                selections: vec![CampaignNotetypeSelection {
                    notetype_id: nt.id.0,
                    notetype_name: Some(notetype_name.into()),
                    field_names: vec![sharing_key(nt.fields[1].config.id, field_name_choice)],
                    fields: vec![],
                    templates: vec![],
                }],
            })?;
            let mut archive =
                ZipArchive::new(File::open(package)?).expect("the package is a zip archive");
            let bytes = zstd::decode_all(
                archive
                    .by_name("collection.anki21b")
                    .expect("the collection is inside"),
            )?;
            for marker in [
                field_name,
                "private-template-name-4371",
                "private-front-4371",
                "private-back-4371",
                "old-type-name",
                "old-field-name",
            ] {
                assert!(
                    !bytes.windows(marker.len()).any(|w| w == marker.as_bytes()),
                    "{marker}"
                );
            }
            assert_eq!(
                bytes
                    .windows(type_name.len())
                    .any(|w| w == type_name.as_bytes()),
                current
            );
            let db = dir.path().join(format!("copy-{index}.anki2"));
            std::fs::write(&db, bytes)?;
            let mut copy = CollectionBuilder::new(db).build()?;
            let copied = copy.get_notetype(nt.id)?.unwrap();
            assert_eq!(copied.templates[0].name, "Template 0");
            assert!(copied.templates[0].config.q_format.is_empty());
            assert_eq!(copy.storage.get_note(note.id)?.unwrap().fields(), &["", ""]);
            if current {
                assert_eq!(copied.name, type_name);
                assert_eq!(copied.fields[0].name, "Field 0+");
                assert_eq!(copied.fields[1].name, selected);
            } else {
                assert_eq!(copied.name, format!("Note type {}", nt.id.0));
                assert_eq!(copied.fields[0].name, "Field 0");
                assert_eq!(copied.fields[1].name, "Field 1");
            }
        }
        let original = source.get_notetype(nt.id)?.unwrap();
        assert_eq!(original.name, type_name);
        assert_eq!(original.fields[0].name, field_name);
        assert_eq!(original.fields[1].name, selected);
        assert_eq!(source.storage.get_note(note.id)?.unwrap(), note);
        Ok(())
    }

    #[test]
    fn selected_campaign_layout_keeps_only_selected_names() -> Result<()> {
        let mut source = Collection::new();
        let mut nt = source.basic_notetype();
        nt.fields[0].name = "private-front-name-5318".into();
        nt.fields[1].name = "Shared Back name".into();
        source.update_notetype(&mut nt, false)?;
        nt.templates[0].config.q_format = "{{private-front-name-5318}}".into();
        nt.templates[0].config.a_format = "{{FrontSide}} {{Shared Back name}}".into();
        nt.templates[0].config.q_format_browser = "{{private-front-name-5318}}".into();
        nt.templates[0].config.a_format_browser = "{{Shared Back name}}".into();
        source.update_notetype(&mut nt, false)?;
        let note = NoteAdder::new(&nt)
            .fields(&["private-front-value-5318", "private-back-value-5318"])
            .add(&mut source);
        let card = source.storage.all_cards_of_note(note.id)?.remove(0);
        let dir = tempfile::tempdir()?;
        let package = dir.path().join("names-and-layout.colpkg");
        source.write_campaign_package(ExportCampaignPackageRequest {
            out_path: package.to_str().unwrap().into(),
            collection_id: "test-donor".into(),
            home_deck_ids: vec![card.original_or_current_deck_id().0],
            selections: vec![CampaignNotetypeSelection {
                notetype_id: nt.id.0,
                field_names: vec![sharing_key(nt.fields[1].config.id, &nt.fields[1].name)],
                templates: vec![sharing_key(
                    nt.templates[0].config.id,
                    &nt.templates[0].name,
                )],
                ..Default::default()
            }],
        })?;
        let mut archive =
            ZipArchive::new(File::open(package)?).expect("the package is a zip archive");
        let bytes = zstd::decode_all(
            archive
                .by_name("collection.anki21b")
                .expect("the collection is inside"),
        )?;
        for marker in [
            "private-front-name-5318",
            "private-front-value-5318",
            "private-back-value-5318",
        ] {
            assert!(
                !bytes.windows(marker.len()).any(|w| w == marker.as_bytes()),
                "{marker}"
            );
        }
        let db = dir.path().join("copy.anki2");
        std::fs::write(&db, bytes)?;
        let mut copy = CollectionBuilder::new(db).build()?;
        let copied = copy.get_notetype(nt.id)?.unwrap();
        assert_eq!(copied.fields[0].name, "Field 0");
        assert_eq!(copied.fields[1].name, "Shared Back name");
        let layout = &copied.templates[0].config;
        assert_eq!(layout.q_format, "{{Field 0}}");
        assert_eq!(layout.a_format, "{{FrontSide}} {{Shared Back name}}");
        assert_eq!(layout.q_format_browser, "{{Field 0}}");
        assert_eq!(layout.a_format_browser, "{{Shared Back name}}");
        assert_eq!(copy.storage.get_note(note.id)?.unwrap().fields(), &["", ""]);
        assert_eq!(source.get_notetype(nt.id)?.unwrap().templates, nt.templates);
        Ok(())
    }

    #[test]
    fn shared_notetype_name_does_not_collide_with_redacted_name() -> Result<()> {
        let mut source = Collection::new();
        let mut shared = source.basic_notetype();
        let mut hidden = source.basic_notetype();
        hidden.id = NotetypeId(0);
        hidden.name = "private-second-notetype-8149".into();
        source.add_notetype(&mut hidden, false)?;
        // Anki compares note type names without case: reserve the explicitly
        // selected real name before generating any replacement names.
        shared.name = format!("note type {}", hidden.id.0);
        source.update_notetype(&mut shared, false)?;
        let shared_note = NoteAdder::new(&shared).fields(&["a", "b"]).add(&mut source);
        let hidden_note = NoteAdder::new(&hidden).fields(&["c", "d"]).add(&mut source);
        let card = source.storage.all_cards_of_note(shared_note.id)?.remove(0);
        let dir = tempfile::tempdir()?;
        let package = dir.path().join("two-types.colpkg");
        source.write_campaign_package(ExportCampaignPackageRequest {
            out_path: package.to_str().unwrap().into(),
            collection_id: "test-donor".into(),
            home_deck_ids: vec![card.original_or_current_deck_id().0],
            selections: vec![
                CampaignNotetypeSelection {
                    notetype_id: shared.id.0,
                    notetype_name: Some(shared.name.clone()),
                    ..Default::default()
                },
                CampaignNotetypeSelection {
                    notetype_id: hidden.id.0,
                    ..Default::default()
                },
            ],
        })?;
        let mut archive =
            ZipArchive::new(File::open(package)?).expect("the package is a zip archive");
        let bytes = zstd::decode_all(
            archive
                .by_name("collection.anki21b")
                .expect("the collection is inside"),
        )?;
        let marker = hidden.name.as_bytes();
        assert!(!bytes.windows(marker.len()).any(|w| w == marker));
        let db = dir.path().join("copy.anki2");
        std::fs::write(&db, bytes)?;
        let mut copy = CollectionBuilder::new(db).build()?;
        assert_eq!(copy.get_notetype(shared.id)?.unwrap().name, shared.name);
        assert_eq!(
            copy.get_notetype(hidden.id)?.unwrap().name,
            format!("Note type {}+", hidden.id.0)
        );
        assert_eq!(
            copy.storage.get_note(shared_note.id)?.unwrap().fields(),
            &["", ""]
        );
        assert_eq!(
            copy.storage.get_note(hidden_note.id)?.unwrap().fields(),
            &["", ""]
        );
        Ok(())
    }

    #[test]
    fn history_only_campaign_drops_all_note_text_and_layout() -> Result<()> {
        let mut source = Collection::new();
        let mut nt = source.basic_notetype();
        nt.name = "private-history-type-9183".into();
        nt.fields[0].name = "private-history-field-9183".into();
        nt.templates[0].name = "private-history-template-9183".into();
        nt.templates[0].config.q_format =
            "{{private-history-field-9183}} private-history-layout-9183".into();
        nt.templates[0].config.a_format =
            "{{FrontSide}} {{Back}} private-history-answer-9183".into();
        nt.config.css = "/* private-history-style-9183 */".into();
        source.update_notetype(&mut nt, false)?;
        let note = NoteAdder::new(&nt)
            .fields(&["private-history-front-9183", "private-history-back-9183"])
            .add(&mut source);
        let card = source.storage.all_cards_of_note(note.id)?.remove(0);
        let review = RevlogEntry {
            id: RevlogId(9183),
            cid: card.id,
            button_chosen: 3,
            ..Default::default()
        };
        source.storage.add_revlog_entry(&review, false)?;
        let dir = tempfile::tempdir()?;
        let package = dir.path().join("history.colpkg");
        source.write_campaign_package(ExportCampaignPackageRequest {
            out_path: package.to_str().unwrap().into(),
            collection_id: "test-donor".into(),
            home_deck_ids: vec![card.original_or_current_deck_id().0],
            selections: vec![CampaignNotetypeSelection {
                notetype_id: nt.id.0,
                fields: vec![],
                templates: vec![],
                ..Default::default()
            }],
        })?;
        let mut archive =
            ZipArchive::new(File::open(package)?).expect("the package is a zip archive");
        let bytes = zstd::decode_all(
            archive
                .by_name("collection.anki21b")
                .expect("the collection is inside"),
        )?;
        let marker = b"private-history-";
        assert!(!bytes.windows(marker.len()).any(|window| window == marker));
        let db = dir.path().join("copy.anki2");
        std::fs::write(&db, bytes)?;
        let mut copy = CollectionBuilder::new(db).build()?;
        let copied_note = copy.storage.get_note(note.id)?.unwrap();
        assert_eq!(copied_note.fields(), &["", ""]);
        assert_eq!(copied_note.checksum, Some(field_checksum("")));
        assert_eq!(copy.storage.all_cards_of_note(note.id)?, [card]);
        assert_eq!(
            copy.storage.get_all_revlog_entries_in_card_order()?,
            [review]
        );
        let copied_nt = copy.get_notetype(nt.id)?.unwrap();
        assert_eq!(copied_nt.name, format!("Note type {}", nt.id.0));
        assert_eq!(copied_nt.fields[0].name, "Field 0");
        assert_eq!(copied_nt.templates[0].name, "Template 0");
        assert!(copied_nt.templates[0].config.q_format.is_empty());
        assert!(copied_nt.config.css.is_empty());
        assert_eq!(source.storage.get_note(note.id)?.unwrap(), note);
        Ok(())
    }

    #[test]
    fn campaign_replaces_guid_and_recomputes_stale_sort_field_and_checksum() -> Result<()> {
        let mut source = Collection::new();
        let mut nt = source.basic_notetype();
        nt.config.sort_field_idx = 1;
        source.update_notetype(&mut nt, false)?;
        let note = NoteAdder::new(&nt)
            .fields(&["<b>front</b>", "back"])
            .add(&mut source);
        // A CSV import can supply any GUID, and an add-on writing the table
        // directly can leave a stale sort field, even for shared fields.
        let mut stored = source.storage.get_note(note.id)?.unwrap();
        stored.guid = "private-guid-8672".into();
        stored.sort_field = Some("private-stale-sort-8672".into());
        stored.checksum = Some(8672);
        source.storage.update_note(&stored)?;
        let card = source.storage.all_cards_of_note(note.id)?.remove(0);

        let dir = tempfile::tempdir()?;
        let package = dir.path().join("campaign.colpkg");
        source.write_campaign_package(ExportCampaignPackageRequest {
            out_path: package.to_str().unwrap().into(),
            collection_id: "test-donor".into(),
            home_deck_ids: vec![card.original_or_current_deck_id().0],
            selections: vec![CampaignNotetypeSelection {
                notetype_id: nt.id.0,
                fields: nt
                    .fields
                    .iter()
                    .map(|f| sharing_key(f.config.id, &f.name))
                    .collect(),
                templates: vec![],
                ..Default::default()
            }],
        })?;
        // The tests read the package back; a zip error here is a test failure, not
        // AnkiError.
        let mut archive =
            ZipArchive::new(File::open(package)?).expect("the package is a zip archive");
        let bytes = zstd::decode_all(
            archive
                .by_name("collection.anki21b")
                .expect("the collection is inside"),
        )?;
        for marker in ["private-guid-8672", "private-stale-sort-8672"] {
            assert!(
                !bytes.windows(marker.len()).any(|w| w == marker.as_bytes()),
                "{marker}"
            );
        }
        let db = dir.path().join("copy.anki2");
        std::fs::write(&db, bytes)?;
        let copy = CollectionBuilder::new(db).build()?;
        let copied_note = copy.storage.get_note(note.id)?.unwrap();
        assert_eq!(copied_note.guid, note.id.0.to_string());
        assert_eq!(copied_note.fields(), note.fields());
        assert_eq!(copied_note.sort_field.as_deref(), Some("back"));
        assert_eq!(copied_note.checksum, Some(field_checksum("front")));
        Ok(())
    }
}
