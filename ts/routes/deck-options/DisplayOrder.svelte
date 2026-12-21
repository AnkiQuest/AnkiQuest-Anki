<!--
Copyright: Anki Software, LLC and contributors
License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html
-->
<script lang="ts">
    import {
        DeckConfig_Config_NewCardGatherPriority as GatherOrder,
        DeckConfig_Config_NewCardSortOrder as SortOrder,
    } from "@generated/anki/deck_config_pb";
    import * as tr from "@generated/ftl";
    import { HelpPage } from "@tslib/help-page";
    import type Carousel from "bootstrap/js/dist/carousel";
    import type Modal from "bootstrap/js/dist/modal";

    import Col from "#lib/components/Col.svelte";
    import ConfigInput from "#lib/components/ConfigInput.svelte";
    import DynamicallySlottable from "#lib/components/DynamicallySlottable.svelte";
    import EnumSelectorRow from "#lib/components/EnumSelectorRow.svelte";
    import HelpModal from "#lib/components/HelpModal.svelte";
    import Item from "#lib/components/Item.svelte";
    import RevertButton from "#lib/components/RevertButton.svelte";
    import Row from "#lib/components/Row.svelte";
    import SettingTitle from "#lib/components/SettingTitle.svelte";
    import TitledContainer from "#lib/components/TitledContainer.svelte";
    import type { HelpItem } from "#lib/components/types.js";

    import {
        newGatherPriorityChoices,
        newSortOrderChoices,
        reviewMixChoices,
        reviewOrderChoices,
        usesGatherField,
    } from "./choices";
    import type { DeckOptionsState } from "./lib";

    export let state: DeckOptionsState;
    export let api: Record<string, never>;

    const config = state.currentConfig;
    const defaults = state.defaults;
    const fsrs = state.fsrs;

    const currentDeck = "\n\n" + tr.deckConfigDisplayOrderWillUseCurrentDeck();

    $: reviewOrders = reviewOrderChoices($fsrs);
    // reset to default order if the current one isn't offered
    // (e.g. retrievability orders are only offered with FSRS)
    $: if (!reviewOrders.some((c) => c.value === $config.reviewOrder)) {
        $config.reviewOrder = defaults.reviewOrder;
    }

    let disabledNewSortOrders: number[] = [];
    $: {
        switch ($config.newCardGatherPriority) {
            case GatherOrder.RANDOM_NOTES:
                disabledNewSortOrders = [
                    // same as TEMPLATE
                    SortOrder.TEMPLATE_THEN_RANDOM,
                    // same as NO_SORT
                    SortOrder.RANDOM_NOTE_THEN_TEMPLATE,
                ];
                break;
            case GatherOrder.RANDOM_CARDS:
                disabledNewSortOrders = [
                    // same as TEMPLATE
                    SortOrder.TEMPLATE_THEN_RANDOM,
                    // not useful if siblings are not gathered together
                    SortOrder.RANDOM_NOTE_THEN_TEMPLATE,
                    // same as NO_SORT
                    SortOrder.RANDOM_CARD,
                ];
                break;
            default:
                disabledNewSortOrders = [];
                break;
        }

        // disabled options aren't deselected automatically
        if (disabledNewSortOrders.includes($config.newCardSortOrder)) {
            // default option should never be disabled
            $config.newCardSortOrder = 0;
        }

        // check for invalid index from previous version
        if (!($config.newCardSortOrder in SortOrder)) {
            $config.newCardSortOrder = 0;
        }
    }

    const settings = {
        newGatherPriority: {
            title: tr.deckConfigNewGatherPriority(),
            help: tr.deckConfigNewGatherPriorityTooltip3() + currentDeck,
        },
        newGatherField: {
            title: tr.deckConfigNewGatherField(),
            help: tr.deckConfigNewGatherFieldTooltip(),
        },
        newCardSortOrder: {
            title: tr.deckConfigNewCardSortOrder(),
            help: tr.deckConfigNewCardSortOrderTooltip2() + currentDeck,
        },
        newReviewPriority: {
            title: tr.deckConfigNewReviewPriority(),
            help: tr.deckConfigNewReviewPriorityTooltip() + currentDeck,
        },
        interdayStepPriority: {
            title: tr.deckConfigInterdayStepPriority(),
            help: tr.deckConfigInterdayStepPriorityTooltip() + currentDeck,
        },
        reviewSortOrder: {
            title: tr.deckConfigReviewSortOrder(),
            help: tr.deckConfigReviewSortOrderTooltip() + currentDeck,
        },
    };
    const helpSections: HelpItem[] = Object.values(settings);

    let modal: Modal;
    let carousel: Carousel;

    function openHelpModal(index: number): void {
        modal.show();
        carousel.to(index);
    }
</script>

<TitledContainer title={tr.deckConfigOrderingTitle()}>
    <HelpModal
        title={tr.deckConfigOrderingTitle()}
        url={HelpPage.DeckOptions.displayOrder}
        slot="tooltip"
        {helpSections}
        on:mount={(e) => {
            modal = e.detail.modal;
            carousel = e.detail.carousel;
        }}
    />
    <DynamicallySlottable slotHost={Item} {api}>
        <Item>
            <EnumSelectorRow
                bind:value={$config.newCardGatherPriority}
                defaultValue={defaults.newCardGatherPriority}
                choices={newGatherPriorityChoices()}
            >
                <SettingTitle
                    on:click={() =>
                        openHelpModal(
                            Object.keys(settings).indexOf("newGatherPriority"),
                        )}
                >
                    {settings.newGatherPriority.title}
                </SettingTitle>
            </EnumSelectorRow>
        </Item>

        {#if usesGatherField($config.newCardGatherPriority)}
            <Item>
                <Row --cols={13}>
                    <Col --col-size={7} breakpoint="md">
                        <SettingTitle
                            on:click={() =>
                                openHelpModal(
                                    Object.keys(settings).indexOf("newGatherField"),
                                )}
                        >
                            {settings.newGatherField.title}
                        </SettingTitle>
                    </Col>
                    <Col --col-size={6} breakpoint="md">
                        <ConfigInput>
                            <input
                                type="text"
                                class="w-100"
                                aria-label={settings.newGatherField.title}
                                placeholder={tr.deckConfigNewGatherFieldPlaceholder()}
                                bind:value={$config.newCardGatherField}
                            />
                            <RevertButton
                                slot="revert"
                                bind:value={$config.newCardGatherField}
                                defaultValue={defaults.newCardGatherField}
                            />
                        </ConfigInput>
                    </Col>
                </Row>
            </Item>
        {/if}

        <Item>
            <EnumSelectorRow
                bind:value={$config.newCardSortOrder}
                defaultValue={defaults.newCardSortOrder}
                choices={newSortOrderChoices()}
                disabledChoices={disabledNewSortOrders}
            >
                <SettingTitle
                    on:click={() =>
                        openHelpModal(
                            Object.keys(settings).indexOf("newCardSortOrder"),
                        )}
                >
                    {settings.newCardSortOrder.title}
                </SettingTitle>
            </EnumSelectorRow>
        </Item>

        <Item>
            <EnumSelectorRow
                bind:value={$config.newMix}
                defaultValue={defaults.newMix}
                choices={reviewMixChoices()}
            >
                <SettingTitle
                    on:click={() =>
                        openHelpModal(
                            Object.keys(settings).indexOf("newReviewPriority"),
                        )}
                >
                    {settings.newReviewPriority.title}
                </SettingTitle>
            </EnumSelectorRow>
        </Item>

        <Item>
            <EnumSelectorRow
                bind:value={$config.interdayLearningMix}
                defaultValue={defaults.interdayLearningMix}
                choices={reviewMixChoices()}
            >
                <SettingTitle
                    on:click={() =>
                        openHelpModal(
                            Object.keys(settings).indexOf("interdayStepPriority"),
                        )}
                >
                    {settings.interdayStepPriority.title}
                </SettingTitle>
            </EnumSelectorRow>
        </Item>

        <Item>
            <EnumSelectorRow
                bind:value={$config.reviewOrder}
                defaultValue={defaults.reviewOrder}
                choices={reviewOrders}
            >
                <SettingTitle
                    on:click={() =>
                        openHelpModal(Object.keys(settings).indexOf("reviewSortOrder"))}
                >
                    {settings.reviewSortOrder.title}
                </SettingTitle>
            </EnumSelectorRow>
        </Item>
    </DynamicallySlottable>
</TitledContainer>
