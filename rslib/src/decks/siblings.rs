// Copyright: Anki Software, LLC and contributors
// License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

//! Sibling burying for the deck list. The study queue buries a card when a
//! sibling gathered before it comes from a deck that buries that kind of
//! card. The deck list applies the same rule, so its counts match the queue.

use std::collections::HashMap;

use anki_proto::decks::DeckTreeNode;

use super::counts::ScopedDueCounts;
use super::limits::remaining_limits_map;
use super::limits::RemainingLimits;
use super::DueCounts;
use crate::deckconfig::DeckConfig;
use crate::deckconfig::DeckConfigId;
use crate::prelude::*;
use crate::scheduler::queue::BuryMode;
use crate::scheduler::timing::SchedTimingToday;

/// The kind of a card that may be due today, in the order the queue gathers
/// them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum DueKind {
    IntradayLearning,
    InterdayLearning,
    Review,
    New,
}

impl DueKind {
    /// The kind for the rank `due_siblings.sql` gives it.
    pub(crate) fn from_rank(rank: u8) -> Self {
        match rank {
            0 => Self::IntradayLearning,
            1 => Self::InterdayLearning,
            2 => Self::Review,
            _ => Self::New,
        }
    }
}

/// A card that may be due today.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DueSibling {
    pub note: NoteId,
    pub deck: DeckId,
    /// The home deck of a card in a filtered deck, whose options bury it.
    pub original_deck: DeckId,
    pub kind: DueKind,
}

impl DueSibling {
    fn options_deck(&self) -> DeckId {
        self.original_deck.or(self.deck)
    }
}

/// Cards the study queue buries, by kind.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct BuriedCounts {
    pub new: u32,
    pub review: u32,
    pub interday_learning: u32,
}

impl BuriedCounts {
    fn add(&mut self, kind: DueKind) {
        match kind {
            DueKind::IntradayLearning => {}
            DueKind::InterdayLearning => self.interday_learning += 1,
            DueKind::Review => self.review += 1,
            DueKind::New => self.new += 1,
        }
    }

    /// Takes the buried cards out of a deck's counts. Buried cards use no
    /// limit.
    fn remove_from(&self, counts: &mut DueCounts) {
        counts.new = counts.new.saturating_sub(self.new);
        counts.review = counts.review.saturating_sub(self.review);
        counts.review_limit_exempt = counts.review_limit_exempt.min(counts.review);
        counts.interday_learning = counts
            .interday_learning
            .saturating_sub(self.interday_learning);
        counts.interday_learning_limit_exempt = counts
            .interday_learning_limit_exempt
            .min(counts.interday_learning);
        counts.learning = counts.intraday_learning + counts.interday_learning;
    }
}

impl BuryMode {
    fn buries(self, kind: DueKind) -> bool {
        match kind {
            DueKind::IntradayLearning => false,
            DueKind::InterdayLearning => self.bury_interday_learning,
            DueKind::Review => self.bury_reviews,
            DueKind::New => self.bury_new,
        }
    }

    fn union(self, other: Self) -> Self {
        Self {
            bury_new: self.bury_new || other.bury_new,
            bury_reviews: self.bury_reviews || other.bury_reviews,
            bury_interday_learning: self.bury_interday_learning || other.bury_interday_learning,
        }
    }
}

impl Collection {
    /// For each deck in `tree` whose study queue buries siblings, the cards
    /// it buries in each of its decks. Cards the queue's daily limits keep
    /// out bury nothing, as the queue never sees them.
    pub(crate) fn buried_siblings(
        &mut self,
        tree: &DeckTreeNode,
        decks: &HashMap<DeckId, Deck>,
        configs: &HashMap<DeckConfigId, DeckConfig>,
        counts: &HashMap<DeckId, DueCounts>,
        timing: SchedTimingToday,
        new_cards_ignore_review_limit: bool,
    ) -> Result<BuriedByScope> {
        // Without any burying there is nothing to read.
        if !configs
            .values()
            .any(|config| BuryMode::from_deck_config(config).any_burying())
        {
            return Ok(HashMap::new());
        }
        let cards =
            self.storage
                .due_sibling_cards(timing.days_elapsed, timing.next_day_at, timing.now)?;
        let ancestors = DeckAncestors::new(tree);
        let limits = remaining_limits_map(
            decks.values(),
            configs,
            timing.days_elapsed,
            new_cards_ignore_review_limit,
        );
        let totals = SubtreeTotals::new(tree, counts);
        let mode = |deck: DeckId| {
            decks
                .get(&deck)
                .and_then(Deck::config_id)
                .and_then(|id| configs.get(&id))
                .map(BuryMode::from_deck_config)
                .unwrap_or_default()
        };

        // How many of the sibling cards the queue studying each scope
        // actually gathers, after its daily limits take the cards that come
        // before them.
        let mut candidate_totals: HashMap<DeckId, (u32, u32)> = HashMap::new();
        for note_cards in cards.chunk_by(|a, b| a.note == b.note) {
            if note_cards.len() < 2 {
                continue;
            }
            for card in note_cards {
                for scope in ancestors.of(card.deck) {
                    let totals = candidate_totals.entry(*scope).or_default();
                    match card.kind {
                        DueKind::IntradayLearning => {}
                        DueKind::InterdayLearning | DueKind::Review => totals.0 += 1,
                        DueKind::New => totals.1 += 1,
                    }
                }
            }
        }
        let mut slots: HashMap<DeckId, (u32, u32)> = candidate_totals
            .keys()
            .map(|scope| {
                (
                    *scope,
                    gathered_counts(*scope, &candidate_totals, &limits, &totals),
                )
            })
            .collect();

        // Gather each note's cards in every deck that holds at least one of
        // them, in queue order, as the queue would when studying that deck.
        let mut buried = BuriedByScope::new();
        for note_cards in cards.chunk_by(|a, b| a.note == b.note) {
            if note_cards.len() < 2 {
                continue;
            }
            let mut scopes: Vec<DeckId> = note_cards
                .iter()
                .flat_map(|card| ancestors.of(card.deck))
                .copied()
                .collect();
            scopes.sort_unstable();
            scopes.dedup();
            for scope in scopes {
                let mut seen: Option<BuryMode> = None;
                for card in note_cards
                    .iter()
                    .filter(|card| ancestors.of(card.deck).contains(&scope))
                {
                    let card_mode = mode(card.options_deck());
                    if seen.is_some_and(|seen| seen.buries(card.kind)) {
                        buried
                            .entry(scope)
                            .or_default()
                            .entry(card.deck)
                            .or_default()
                            .add(card.kind);
                        // A buried card is never gathered, so it uses no
                        // limit slot.
                    } else if card.uses_limit()
                        && !slots
                            .get_mut(&scope)
                            .is_some_and(|slots| take_slot(slots, card.kind))
                    {
                        // The queue's limit keeps this card out, so it
                        // buries nothing and sets no bury mode.
                        continue;
                    }
                    seen = Some(seen.map_or(card_mode, |seen| seen.union(card_mode)));
                }
            }
        }
        Ok(buried)
    }
}

impl DueSibling {
    /// True when the queue only gathers this card while a daily limit has
    /// room left for it.
    fn uses_limit(self) -> bool {
        !matches!(self.kind, DueKind::IntradayLearning)
    }
}

/// Takes a gather slot of `kind` from `slots`, which hold the review and new
/// slots left in a scope. Returns false when the kind's limit is spent.
fn take_slot(slots: &mut (u32, u32), kind: DueKind) -> bool {
    let slot = match kind {
        DueKind::IntradayLearning => return true,
        DueKind::InterdayLearning | DueKind::Review => &mut slots.0,
        DueKind::New => &mut slots.1,
    };
    if *slot == 0 {
        false
    } else {
        *slot -= 1;
        true
    }
}

/// The sibling cards the queue studying `scope` gathers: the cards that
/// remain after the scope's other due cards have taken their share of the
/// daily limits.
fn gathered_counts(
    scope: DeckId,
    candidate_totals: &HashMap<DeckId, (u32, u32)>,
    limits: &HashMap<DeckId, RemainingLimits>,
    totals: &SubtreeTotals,
) -> (u32, u32) {
    let limits = limits.get(&scope).copied().unwrap_or_default();
    let (candidates_limited, candidates_new) =
        candidate_totals.get(&scope).copied().unwrap_or_default();
    let due_limited = totals.limited_reviews(scope);
    let due_new = totals.new_cards(scope);
    let gathered_limited = due_limited.min(limits.review);
    let review_room_after = limits.review.saturating_sub(gathered_limited);
    let new_limit = if limits.cap_new_to_review {
        limits.new.min(review_room_after)
    } else {
        limits.new
    };
    let gathered_new = due_new.min(new_limit);
    (
        candidates_limited.saturating_sub(due_limited - gathered_limited),
        candidates_new.saturating_sub(due_new - gathered_new),
    )
}

/// The due counts of a deck and its subdecks, by limit kind.
struct SubtreeTotals {
    limited_reviews: HashMap<DeckId, u32>,
    new_cards: HashMap<DeckId, u32>,
}

impl SubtreeTotals {
    fn new(tree: &DeckTreeNode, counts: &HashMap<DeckId, DueCounts>) -> Self {
        fn add(
            node: &DeckTreeNode,
            counts: &HashMap<DeckId, DueCounts>,
            limited_reviews: &mut HashMap<DeckId, u32>,
            new_cards: &mut HashMap<DeckId, u32>,
        ) -> (u32, u32) {
            let own = counts.get(&DeckId(node.deck_id));
            let own_limited = own
                .map(|counts| {
                    (counts.review + counts.interday_learning)
                        .saturating_sub(counts.review_limit_exempt)
                        .saturating_sub(counts.interday_learning_limit_exempt)
                })
                .unwrap_or_default();
            let own_new = own.map_or(0, |counts| counts.new);
            let mut total_limited = own_limited;
            let mut total_new = own_new;
            for child in &node.children {
                let (child_limited, child_new) = add(child, counts, limited_reviews, new_cards);
                total_limited += child_limited;
                total_new += child_new;
            }
            if node.deck_id != 0 {
                limited_reviews.insert(DeckId(node.deck_id), total_limited);
                new_cards.insert(DeckId(node.deck_id), total_new);
            }
            (total_limited, total_new)
        }
        let mut limited_reviews = HashMap::new();
        let mut new_cards = HashMap::new();
        add(tree, counts, &mut limited_reviews, &mut new_cards);
        Self {
            limited_reviews,
            new_cards,
        }
    }

    fn limited_reviews(&self, deck: DeckId) -> u32 {
        self.limited_reviews.get(&deck).copied().unwrap_or_default()
    }

    fn new_cards(&self, deck: DeckId) -> u32 {
        self.new_cards.get(&deck).copied().unwrap_or_default()
    }
}

/// Cards buried when studying a deck (the key), by the deck they are in.
pub(crate) type BuriedByScope = HashMap<DeckId, HashMap<DeckId, BuriedCounts>>;

/// Gives every deck that buries siblings, and every subdeck of one, its own
/// counts without the cards studying it buries. A subdeck needs its own
/// counts too, or it would be counted with its parent's burying.
pub(crate) fn add_buried_scopes(
    tree: &DeckTreeNode,
    counts: &HashMap<DeckId, DueCounts>,
    scoped: &mut ScopedDueCounts,
    buried: &BuriedByScope,
) {
    fn add(
        node: &DeckTreeNode,
        counts: &HashMap<DeckId, DueCounts>,
        scoped: &mut ScopedDueCounts,
        buried: &BuriedByScope,
        parent_scoped: bool,
    ) {
        let deck = DeckId(node.deck_id);
        let own = buried.get(&deck);
        let needs_scope = node.deck_id != 0 && (parent_scoped || own.is_some());
        if needs_scope {
            let scope = scoped
                .entry(deck)
                .or_insert_with(|| subtree_counts(node, counts));
            for (deck, buried) in own.into_iter().flatten() {
                if let Some(counts) = scope.get_mut(deck) {
                    buried.remove_from(counts);
                }
            }
        }
        for child in &node.children {
            add(child, counts, scoped, buried, needs_scope);
        }
    }
    add(tree, counts, scoped, buried, false);
}

/// The counts of `node` and its subdecks.
fn subtree_counts(
    node: &DeckTreeNode,
    counts: &HashMap<DeckId, DueCounts>,
) -> HashMap<DeckId, DueCounts> {
    let mut subtree = HashMap::new();
    let mut nodes = vec![node];
    while let Some(node) = nodes.pop() {
        let deck = DeckId(node.deck_id);
        if let Some(counts) = counts.get(&deck) {
            subtree.insert(deck, counts.clone());
        }
        nodes.extend(&node.children);
    }
    subtree
}

/// Each deck in the tree with its parents, nearest first.
struct DeckAncestors {
    ancestors: HashMap<DeckId, Vec<DeckId>>,
}

impl DeckAncestors {
    fn new(tree: &DeckTreeNode) -> Self {
        fn add(
            node: &DeckTreeNode,
            parents: &mut Vec<DeckId>,
            ancestors: &mut HashMap<DeckId, Vec<DeckId>>,
        ) {
            // The root is never studied, so it is nobody's ancestor.
            let studied = node.deck_id != 0;
            if studied {
                parents.push(DeckId(node.deck_id));
                ancestors.insert(
                    DeckId(node.deck_id),
                    parents.iter().rev().copied().collect(),
                );
            }
            for child in &node.children {
                add(child, parents, ancestors);
            }
            if studied {
                parents.pop();
            }
        }
        let mut ancestors = HashMap::new();
        add(tree, &mut Vec::new(), &mut ancestors);
        Self { ancestors }
    }

    /// `deck` and its parents; nothing for a deck missing from the tree,
    /// which the deck list doesn't show.
    fn of(&self, deck: DeckId) -> &[DeckId] {
        self.ancestors.get(&deck).map_or(&[], Vec::as_slice)
    }
}
