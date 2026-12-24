<!--
Copyright: Anki Software, LLC and contributors
License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html
-->
<script lang="ts">
    import * as tr from "@generated/ftl";

    import type { Choice } from "#lib/components/EnumSelector.svelte";
    import Item from "#lib/components/Item.svelte";
    import SettingTitle from "#lib/components/SettingTitle.svelte";
    import SwitchRow from "#lib/components/SwitchRow.svelte";

    import type { DeckOptionsState } from "./lib";
    import {
        dueDateScheduler,
        type DueDateScheduler,
        scheduler,
        type Scheduler,
        withDueDateScheduler,
        withScheduler,
    } from "./scheduler-choice";
    import SchedulerSelect from "./SchedulerSelect.svelte";
    import SpinBoxRow from "./SpinBoxRow.svelte";

    export let state: DeckOptionsState;
    export let onSelect: () => void;
    export let openHelp: (key: string) => void;

    const config = state.currentConfig;
    const defaults = state.defaults;
    const limits = state.deckLimits;
    const dueDateChoices: Choice<DueDateScheduler>[] = [
        { value: "fsrs-6", label: "FSRS-6" },
        { value: "fsrs-7", label: "FSRS-7" },
        { value: "rwkv-curve", label: "RWKV-Curve" },
    ];
    const schedulerChoices: Choice<Scheduler>[] = [
        ...dueDateChoices,
        { value: "rwkv-instant", label: "RWKV-Instant" },
    ];

    function selectScheduler(choice: Scheduler): void {
        config.update((current) => withScheduler(current, choice));
        onSelect();
    }

    function selectDueDates(choice: DueDateScheduler): void {
        config.update((current) => withDueDateScheduler(current, choice));
        onSelect();
    }

    // An older backend leaves this unset; keep it unset until it changes.
    let respectSubdeckMinimums = $limits.rwkvRespectSubdeckMinimums ?? false;
    $: if (respectSubdeckMinimums !== ($limits.rwkvRespectSubdeckMinimums ?? false)) {
        $limits.rwkvRespectSubdeckMinimums = respectSubdeckMinimums;
    }
</script>

<div class="scheduler-options">
    <Item>
        <SchedulerSelect
            id="review-scheduler"
            title={tr.deckConfigSchedulerReview()}
            value={scheduler($config)}
            choices={schedulerChoices}
            onChange={selectScheduler}
            onHelp={() => openHelp("review")}
        />
    </Item>

    {#if $config.rwkvReviewInstantOrderEnabled}
        <Item>
            <SchedulerSelect
                id="due-date-scheduler"
                title={tr.deckConfigSchedulerDueDates()}
                recommended="FSRS-7"
                value={dueDateScheduler($config)}
                choices={dueDateChoices}
                onChange={selectDueDates}
                onHelp={() => openHelp("dueDates")}
            />
        </Item>
        <Item>
            <SpinBoxRow
                bind:value={$config.rwkvReviewMinimumReviewsPerDay}
                defaultValue={defaults.rwkvReviewMinimumReviewsPerDay}
            >
                <SettingTitle on:click={() => openHelp("minimumReviews")}>
                    {tr.deckConfigRwkvReviewMinimumReviewsPerDay()}
                </SettingTitle>
            </SpinBoxRow>
        </Item>
        {#if $config.rwkvReviewMinimumReviewsPerDay > 0}
            <Item>
                <SwitchRow
                    bind:value={$config.rwkvReviewNewCardsIgnoreMinimumReviews}
                    defaultValue={defaults.rwkvReviewNewCardsIgnoreMinimumReviews}
                >
                    <SettingTitle on:click={() => openHelp("newBeforeMinimumReviews")}>
                        {tr.deckConfigRwkvNewCardsBeforeMinimumReviews()}
                    </SettingTitle>
                </SwitchRow>
            </Item>
        {/if}
        <Item>
            <SwitchRow bind:value={respectSubdeckMinimums} defaultValue={false}>
                <SettingTitle on:click={() => openHelp("subdeckMinimums")}>
                    {tr.deckConfigRwkvReviewRespectSubdeckMinimums()}
                </SettingTitle>
            </SwitchRow>
        </Item>
        <Item>
            <SwitchRow
                bind:value={$limits.rwkvApplyRespectSubdeckMinimumsToChildren}
                defaultValue={false}
            >
                <SettingTitle on:click={() => openHelp("subdeckMinimums")}>
                    {tr.deckConfigRwkvApplyRespectSubdeckMinimumsToChildren()}
                </SettingTitle>
            </SwitchRow>
        </Item>
    {/if}
</div>

<style>
    .scheduler-options {
        container: scheduler-controls / inline-size;
    }
</style>
