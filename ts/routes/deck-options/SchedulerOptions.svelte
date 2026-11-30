<!--
<<<<<<< HEAD
<<<<<<< HEAD
Copyright: Anki Software, LLC and contributors
=======
Copyright: Ankitects Pty Ltd and contributors
>>>>>>> a8cf880ce2907229d2edcadcd6977d855b7954a8
=======
Copyright: Anki Software, LLC and contributors
>>>>>>> d4f47c2e4b455695ac737608f5d6565fc9171950
License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html
-->
<script lang="ts">
    import * as tr from "@generated/ftl";

<<<<<<< HEAD
    import type { Choice } from "#lib/components/EnumSelector.svelte";
    import Item from "#lib/components/Item.svelte";
=======
    import type { Choice } from "$lib/components/EnumSelector.svelte";
    import EnumSelector from "$lib/components/EnumSelector.svelte";
    import Item from "$lib/components/Item.svelte";
>>>>>>> a8cf880ce2907229d2edcadcd6977d855b7954a8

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

    export let state: DeckOptionsState;
    export let study = false;
    export let onSelect: () => void;
    export let openHelp: (key: string) => void;

    const config = state.currentConfig;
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
</script>

<div class="scheduler-options">
<<<<<<< HEAD
    <Item>
        <SchedulerSelect
            id="review-scheduler"
            title={tr.deckConfigSchedulerReview()}
<<<<<<< HEAD
=======
            recommended="RWKV-Instant"
>>>>>>> a8cf880ce2907229d2edcadcd6977d855b7954a8
            value={scheduler($config)}
            choices={schedulerChoices}
            onChange={selectScheduler}
            onHelp={() => openHelp("review")}
        />
    </Item>

    {#if $config.rwkvReviewInstantOrderEnabled}
=======
    {#if study}
        <Item>
            <div class="study-line">
                <span>
                    {tr.deckConfigSchedulerReview()}
                    <EnumSelector
                        inlineValue
                        accessibleLabel={tr.deckConfigSchedulerReview()}
                        value={scheduler($config)}
                        choices={schedulerChoices}
                        on:change={(e) => selectScheduler(e.detail.value)}
                    />
                </span>
                {#if $config.rwkvReviewInstantOrderEnabled}
                    <span>
                        {tr.deckConfigSchedulerDueDates()}
                        <EnumSelector
                            inlineValue
                            accessibleLabel={tr.deckConfigSchedulerDueDates()}
                            value={dueDateScheduler($config)}
                            choices={dueDateChoices}
                            on:change={(e) => selectDueDates(e.detail.value)}
                        />
                    </span>
                {/if}
            </div>
        </Item>
    {:else}
>>>>>>> d4f47c2e4b455695ac737608f5d6565fc9171950
        <Item>
            <SchedulerSelect
                id="review-scheduler"
                title={tr.deckConfigSchedulerReview()}
                recommended="RWKV-Instant"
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
        {/if}
    {/if}
</div>

<style>
    .scheduler-options {
        container: scheduler-controls / inline-size;
    }
</style>
