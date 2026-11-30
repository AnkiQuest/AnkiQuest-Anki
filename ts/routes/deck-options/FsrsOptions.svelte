<!--
Copyright: Anki Software, LLC and contributors
License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html
-->
<script lang="ts">
    import {
        ComputeRetentionProgress,
        type ComputeParamsProgress,
    } from "@generated/anki/collection_pb";
    import { SimulateFsrsReviewRequest } from "@generated/anki/scheduler_pb";
    import {
        computeFsrsParams,
        evaluateParamsLegacy,
        getRetentionWorkload,
        setWantsAbort,
    } from "@generated/backend";
    import * as tr from "@generated/ftl";
    import { runWithBackendProgress } from "@tslib/progress";

    import SettingTitle from "#lib/components/SettingTitle.svelte";
    import SwitchRow from "#lib/components/SwitchRow.svelte";

    import GlobalLabel from "./GlobalLabel.svelte";
    import { commitEditing, fsrsParams, type DeckOptionsState, ValueTab } from "./lib";
    import { usesRwkv } from "./scheduler-choice";
    import SpinBoxFloatRow from "./SpinBoxFloatRow.svelte";
    import Warning from "./Warning.svelte";
    import ParamsInputRow from "./ParamsInputRow.svelte";
    import ParamsSearchRow from "./ParamsSearchRow.svelte";
    import SimulatorModal from "./SimulatorModal.svelte";
    import {
<<<<<<< HEAD
=======
        deltaClass,
        formatDelta,
        formatMetric,
        formatPercentDelta,
        metricDelta,
        metricDeltaPercent,
    } from "./optimize-comparison";
    import {
        customDecayCandidates,
        formatDecay,
        supportsCustomDecayTable,
        withLastParam,
    } from "./custom-decay-table";
    import {
        readFsrs7SameDaySettings,
        withFsrs7SameDaySettings,
    } from "./fsrs-same-day-settings";
    import {
        DEFAULT_FSRS7_SCHEDULING_PENALTIES,
        readFsrs7SchedulingPenaltySettings,
        withFsrs7SchedulingPenaltySettings,
    } from "./fsrs-scheduling-penalty-settings";
    import {
        readFsrsSearchSettings,
        withFsrsSearchSettings,
    } from "./fsrs-search-settings";
    import {
        fsrsParamDiagnostics,
        fsrsParamsSupportSameDayEvaluation,
        fsrsSameDayEvaluationOverrideForComparison,
        OUTDATED_FSRS7_PREVIEW_PARAMS_WARNING,
        type FsrsParamDiagnostics,
    } from "./fsrs-param-diagnostics";
    import {
        costWeightForAverageDr,
        dynamicDesiredRetentionEnabled,
        schedulingTargetDr,
        targetDrCalibration,
        validCalibration,
        validOptionalFixedTargetCalibration,
        validPolicyParams,
        validRetentionBounds,
    } from "./dynamic-desired-retention";
    import {
        DeckConfig_Config,
        DeckConfig_Config_FsrsVersion,
>>>>>>> d4f47c2e4b455695ac737608f5d6565fc9171950
        GetRetentionWorkloadRequest,
        type GetRetentionWorkloadResponse,
        UpdateDeckConfigsMode,
    } from "@generated/anki/deck_config_pb";
    import type Modal from "bootstrap/js/dist/modal";
    import TabbedValue from "./TabbedValue.svelte";
    import Item from "#lib/components/Item.svelte";
    import DynamicallySlottable from "#lib/components/DynamicallySlottable.svelte";

    export let state: DeckOptionsState;
<<<<<<< HEAD
    export let openHelpModal: (String) => void;
=======
    export let study = false;
    export let openSchedulerHelp: (key: string) => void;
>>>>>>> d4f47c2e4b455695ac737608f5d6565fc9171950
    export let newlyEnabled = false;

    export function onPresetChange() {
        desiredRetentionTabs[0] = new ValueTab(
            tr.deckConfigSharedPreset(),
            $config.desiredRetention,
            (value) => ($config.desiredRetention = value!),
            $config.desiredRetention,
            null,
        );
        effectiveDesiredRetention =
            $limits.desiredRetention ?? $config.desiredRetention;
    }

    const config = state.currentConfig;
    const defaults = state.defaults;
    const fsrsReschedule = state.fsrsReschedule;
    const daysSinceLastOptimization = state.daysSinceLastOptimization;
    const limits = state.deckLimits;

    $: lastOptimizationWarning =
        $daysSinceLastOptimization > 30 ? tr.deckConfigTimeToOptimize() : "";
    // RWKV presets get only their FSRS fallback optimized; say so where optimizing starts.
    $: rwkvOptimizeCurrent = usesRwkv($config)
        ? tr.deckConfigRwkvOptimizeCurrent()
        : "";
    $: rwkvOptimizeAll = state.anyPresetUsesRwkv($config)
        ? tr.deckConfigRwkvOptimizeAll()
        : "";
    let desiredRetentionFocused = false;
    let desiredRetentionEverFocused = false;
    let optimized = false;
    const initialParams = [...fsrsParams($config)];
    $: if (desiredRetentionFocused) {
        desiredRetentionEverFocused = true;
    }
    $: showDesiredRetentionTooltip =
        newlyEnabled || desiredRetentionEverFocused || optimized;

    let computeParamsProgress: ComputeParamsProgress | undefined;
    let computingParams = false;
    let checkingParams = false;
<<<<<<< HEAD
=======
    let checkingHealth = false;
    type OptimizationMetrics = {
        logLoss: number;
        rmseBins: number;
    };
    type OptimizationComparison = {
        optimizedParams: number[];
        dynamicDesiredRetentionParams: number[];
        dynamicDesiredRetentionWeights: number[];
        dynamicDesiredRetentionAvgDrs: number[];
        dynamicDesiredRetentionFsrsEqWeights: number[];
        dynamicDesiredRetentionFsrsEqDrs: number[];
        dynamicDesiredRetentionFixedTargetWeights: number[];
        dynamicDesiredRetentionFixedTargetDrs: number[];
        dynamicDesiredRetentionMin: number;
        dynamicDesiredRetentionMax: number;
        search: string;
        ignoreRevlogsBeforeMs: bigint;
        includeSameDayReviews: boolean | undefined;
        current: OptimizationMetrics;
        optimized: OptimizationMetrics;
    };
    type DecayRow = {
        decay: number;
        isBaseline: boolean;
        logLoss: number;
        rmseBins: number;
        logLossDelta: number;
        logLossDeltaPercent: number | undefined;
        rmseDelta: number;
        rmseDeltaPercent: number | undefined;
    };
    type SameDayDecisionRow = {
        label: string;
        fsrsItems: number;
        allTargets: OptimizationMetrics;
        longTermTargets: OptimizationMetrics;
    };
    type SameDayParamsCandidate = {
        label: string;
        fsrsItems: number;
        params: number[];
    };
    type FsrsParamRole = "current" | "optimized";

    class FsrsOptimizationFeedbackError extends Error {}
    type SameDayDecisionComparison = {
        withSameDay: SameDayDecisionRow;
        withoutSameDay: SameDayDecisionRow;
    };
    type SameDayRecommendation = {
        tone: "better" | "worse" | "equal";
        text: string;
    };
    let optimizationComparison: OptimizationComparison | undefined;
    let sameDayDecisionComparison: SameDayDecisionComparison | undefined;
    let customDecayRows: DecayRow[] = [];
    let loadingCustomDecayTable = false;
    let evaluationSearchFilter = "";
    let includeSameDayReviewsInFsrs7 = true;
    let enableSchedulingPenaltiesInFsrs7 = DEFAULT_FSRS7_SCHEDULING_PENALTIES;
    let checkingSameDayDecision = false;
    $: evaluationSearchFilter = readFsrsSearchSettings($auxData).evaluationSearch;
    $: {
        const updated = withFsrsSearchSettings($auxData, {
            evaluationSearch: evaluationSearchFilter,
        });
        if (updated) {
            auxData.set(updated);
        }
    }
    $: {
        const settings = readFsrs7SameDaySettings($auxData);
        includeSameDayReviewsInFsrs7 = settings.includeSameDayReviews;
    }
    $: {
        const updated = withFsrs7SameDaySettings($auxData, {
            includeSameDayReviews: includeSameDayReviewsInFsrs7,
        });
        if (updated) {
            auxData.set(updated);
        }
    }
    $: {
        const settings = readFsrs7SchedulingPenaltySettings($auxData);
        enableSchedulingPenaltiesInFsrs7 = settings.enableSchedulingPenalties;
    }
    $: {
        const updated = withFsrs7SchedulingPenaltySettings($auxData, {
            enableSchedulingPenalties: enableSchedulingPenaltiesInFsrs7,
        });
        if (updated) {
            auxData.set(updated);
        }
    }
    function selectedFsrsParams(config: DeckConfig_Config): number[] {
        switch (config.fsrsVersion) {
            case DeckConfig_Config_FsrsVersion.SIX:
                return config.fsrsParams6;
            case DeckConfig_Config_FsrsVersion.FIVE:
                return config.fsrsParams5;
            case DeckConfig_Config_FsrsVersion.FOUR:
                return config.fsrsParams4;
            default:
                return config.fsrsParams7;
        }
    }

    function setSelectedFsrsParams(params: number[]): void {
        config.update((current) => withSelectedFsrsParams(current, params));
    }

    function errorMessage(err: unknown): string {
        return err instanceof Error ? err.message : String(err);
    }

    function isInterrupted(err: unknown): boolean {
        return errorMessage(err) === "500: Interrupted";
    }

    function isInvalidFsrsParametersError(err: unknown): boolean {
        return errorMessage(err).includes(tr.deckConfigInvalidParameters());
    }

    function fsrsParamDiagnosticDetails(diagnostics: FsrsParamDiagnostics): string {
        if (diagnostics.outdatedFsrs7PreviewParams) {
            return OUTDATED_FSRS7_PREVIEW_PARAMS_WARNING;
        }
        if (!diagnostics.validCount) {
            return `Expected 0, 17, 19, 21, or 34 values, but found ${diagnostics.count}.`;
        }
        if (diagnostics.nonFiniteIndexes.length) {
            const positions = diagnostics.nonFiniteIndexes
                .slice(0, 5)
                .map((index) => index + 1)
                .join(", ");
            return `Non-finite value at position ${positions}.`;
        }
        return "";
    }

    function invalidFsrsParamsFeedback(
        role: FsrsParamRole,
        diagnostics: FsrsParamDiagnostics,
        rejectedByBackend = false,
    ): string {
        const details = fsrsParamDiagnosticDetails(diagnostics);
        const backendDetail = rejectedByBackend
            ? "FSRS rejected these parameters during evaluation."
            : "";
        const reason = [details, backendDetail].filter((text) => text).join("\n");
        const roleMessage =
            role === "current"
                ? "Anki cannot evaluate the current FSRS parameters, so it cannot compare them with the optimized parameters."
                : "Anki cannot evaluate the optimized FSRS parameters, so it cannot show the optimization comparison.";
        let nextStep = "Please report this with the console details.";
        if (role === "current") {
            nextStep = diagnostics.outdatedFsrs7PreviewParams
                ? ""
                : "Leave the FSRS parameters field blank to use the default values, then optimize again.";
        }

        return [
            roleMessage,
            reason,
            nextStep,
            "Details have been logged to the console.",
        ]
            .filter((text) => text)
            .join("\n\n");
    }

    function logFsrsParamProblem(
        reason: string,
        role: FsrsParamRole,
        params: number[],
        err?: unknown,
    ): void {
        const details = {
            params,
            diagnostics: fsrsParamDiagnostics(params),
            fsrsVersion: $config.fsrsVersion,
            includeSameDayReviews: includeSameDayOverride(),
            enableSchedulingPenalties: enableSchedulingPenaltiesOverride(),
            dynamicDesiredRetentionEnabled: $config.fsrsDynamicDesiredRetentionEnabled,
            search: optimizeSearchFilter(),
            evaluationSearch: evaluateSearchFilter(),
            ignoreRevlogsBeforeMs: getIgnoreRevlogsBeforeMs().toString(),
            error: err ? errorMessage(err) : undefined,
        };
        console.warn(
            `FSRS ${role} parameter ${reason}: ${JSON.stringify(details)}`,
            err,
        );
    }

    function requireValidFsrsParams(role: FsrsParamRole, params: number[]): void {
        const diagnostics = fsrsParamDiagnostics(params);
        if (diagnostics.valid) {
            return;
        }
        logFsrsParamProblem("validation failed before backend call", role, params);
        throw new FsrsOptimizationFeedbackError(
            invalidFsrsParamsFeedback(role, diagnostics),
        );
    }

    async function evaluateParamsLegacyForOptimization(
        role: FsrsParamRole,
        input: Parameters<typeof evaluateParamsLegacy>[0],
    ): ReturnType<typeof evaluateParamsLegacy> {
        requireValidFsrsParams(role, input.params);
        try {
            return await evaluateParamsLegacy(input, { alertOnError: false });
        } catch (err) {
            logFsrsParamProblem("backend evaluation failed", role, input.params, err);
            if (isInvalidFsrsParametersError(err)) {
                throw new FsrsOptimizationFeedbackError(
                    invalidFsrsParamsFeedback(
                        role,
                        fsrsParamDiagnostics(input.params),
                        true,
                    ),
                );
            }
            throw err;
        }
    }

    function optimizationFailureFeedback(err: unknown, params: number[]): string {
        if (err instanceof FsrsOptimizationFeedbackError) {
            return err.message;
        }

        const diagnostics = fsrsParamDiagnostics(params);
        if (isInvalidFsrsParametersError(err) && !diagnostics.valid) {
            logFsrsParamProblem(
                "backend rejected current parameters",
                "current",
                params,
                err,
            );
            return invalidFsrsParamsFeedback("current", diagnostics, true);
        }

        console.warn(
            "FSRS optimization failed",
            {
                params,
                diagnostics,
                fsrsVersion: $config.fsrsVersion,
                includeSameDayReviews: includeSameDayOverride(),
                dynamicDesiredRetentionEnabled:
                    $config.fsrsDynamicDesiredRetentionEnabled,
                search: optimizeSearchFilter(),
                evaluationSearch: evaluateSearchFilter(),
                ignoreRevlogsBeforeMs: getIgnoreRevlogsBeforeMs().toString(),
                error: errorMessage(err),
            },
            err,
        );

        const dynamicDesiredRetentionHint =
            $config.fsrsVersion === DeckConfig_Config_FsrsVersion.SEVEN &&
            $config.fsrsDynamicDesiredRetentionEnabled
                ? "\n\nDynamic DR (ADR) is enabled. Try disabling it and optimizing again to check whether it is involved."
                : "";
        return `FSRS optimization failed. Details have been logged to the console.${dynamicDesiredRetentionHint}\n\n${errorMessage(err)}`;
    }
>>>>>>> d4f47c2e4b455695ac737608f5d6565fc9171950

    const healthCheck = state.fsrsHealthCheck;

    $: computing = computingParams || checkingParams;
    $: defaultparamSearch = `preset:"${state.getCurrentNameForSearch()}" -is:suspended`;
    $: roundedRetention = Number(effectiveDesiredRetention.toFixed(2));
    $: desiredRetentionWarning = getRetentionLongShortWarning(roundedRetention);

    let desiredRetentionChangeInfo = "";
    $: if (showDesiredRetentionTooltip) {
        getRetentionChangeInfo(roundedRetention, fsrsParams($config));
    }

    $: retentionWarningClass = getRetentionWarningClass(roundedRetention);

    $: newCardsIgnoreReviewLimit = state.newCardsIgnoreReviewLimit;

    // Create tabs for desired retention
    const desiredRetentionTabs: ValueTab[] = [
        new ValueTab(
            tr.deckConfigSharedPreset(),
            $config.desiredRetention,
            (value) => ($config.desiredRetention = value!),
            $config.desiredRetention,
            null,
        ),
        new ValueTab(
            tr.deckConfigDeckOnly(),
            $limits.desiredRetention ?? null,
            (value) => ($limits.desiredRetention = value ?? undefined),
            null,
            null,
        ),
    ];

    // Get the effective desired retention value (deck-specific if set, otherwise config default)
    let effectiveDesiredRetention =
        $limits.desiredRetention ?? $config.desiredRetention;
    const startingDesiredRetention = effectiveDesiredRetention.toFixed(2);

    $: simulateFsrsRequest = new SimulateFsrsReviewRequest({
        params: fsrsParams($config),
        desiredRetention: $config.desiredRetention,
        newLimit: $config.newPerDay,
        reviewLimit: $config.reviewsPerDay,
        maxInterval: $config.maximumReviewInterval,
        search: `preset:"${state.getCurrentNameForSearch()}" -is:suspended`,
        newCardsIgnoreReviewLimit: $newCardsIgnoreReviewLimit,
        easyDaysPercentages: $config.easyDaysPercentages,
        reviewOrder: $config.reviewOrder,
        historicalRetention: $config.historicalRetention,
        learningStepCount: $config.learnSteps.length,
        relearningStepCount: $config.relearnSteps.length,
    });

    const DESIRED_RETENTION_LOW_THRESHOLD = 0.8;
    const DESIRED_RETENTION_HIGH_THRESHOLD = 0.95;

    function getRetentionLongShortWarning(retention: number) {
        if (retention < DESIRED_RETENTION_LOW_THRESHOLD) {
            return tr.deckConfigDesiredRetentionTooLow();
        } else if (retention > DESIRED_RETENTION_HIGH_THRESHOLD) {
            return tr.deckConfigDesiredRetentionTooHigh();
        } else {
            return "";
        }
    }

    let retentionWorkloadInfo: undefined | Promise<GetRetentionWorkloadResponse> =
        undefined;
    let lastParams = [...fsrsParams($config)];

    async function getRetentionChangeInfo(retention: number, params: number[]) {
        if (+startingDesiredRetention == roundedRetention) {
            desiredRetentionChangeInfo = tr.deckConfigWorkloadFactorUnchanged();
            return;
        }
        if (
            // If the cache is empty and a request has not yet been made to fill it
            !retentionWorkloadInfo ||
            // If the parameters have been changed
            lastParams.toString() !== params.toString()
        ) {
            const request = new GetRetentionWorkloadRequest({
                w: params,
                search: defaultparamSearch,
            });
            lastParams = [...params];
            retentionWorkloadInfo = getRetentionWorkload(request);
        }

        const previous = +startingDesiredRetention * 100;
        const after = retention * 100;
        const resp = await retentionWorkloadInfo;
        const factor = resp.costs[after] / resp.costs[previous];

        desiredRetentionChangeInfo = tr.deckConfigWorkloadFactorChange({
            factor: factor.toFixed(2),
            previousDr: previous.toString(),
        });
    }

    function getRetentionWarningClass(retention: number): string {
        if (retention < 0.7 || retention > 0.97) {
            return "alert-danger";
        } else if (
            retention < DESIRED_RETENTION_LOW_THRESHOLD ||
            retention > DESIRED_RETENTION_HIGH_THRESHOLD
        ) {
            return "alert-warning";
        } else {
            return "alert-info";
        }
    }

    function getIgnoreRevlogsBeforeMs() {
        return BigInt(
            $config.ignoreRevlogsBeforeDate
                ? new Date($config.ignoreRevlogsBeforeDate).getTime()
                : 0,
        );
    }

    async function computeParams(): Promise<void> {
        if (computingParams) {
            await setWantsAbort({});
            return;
        }
        if (state.presetAssignmentsChanged()) {
            alert(tr.deckConfigPleaseSaveYourChangesFirst());
            return;
        }
        computingParams = true;
        computeParamsProgress = undefined;
        try {
            await runWithBackendProgress(
                async () => {
                    const params = fsrsParams($config);
                    const RelearningSteps = $config.relearnSteps;
                    let numOfRelearningStepsInDay = 0;
                    let accumulatedTime = 0;
                    for (let i = 0; i < RelearningSteps.length; i++) {
                        accumulatedTime += RelearningSteps[i];
                        if (accumulatedTime >= 1440) {
                            break;
                        }
                        numOfRelearningStepsInDay++;
                    }
                    const resp = await computeFsrsParams({
                        search: $config.paramSearch
                            ? $config.paramSearch
                            : defaultparamSearch,
                        ignoreRevlogsBeforeMs: getIgnoreRevlogsBeforeMs(),
                        currentParams: params,
                        numOfRelearningSteps: numOfRelearningStepsInDay,
                        healthCheck: $healthCheck,
                        dynamicDesiredRetentionEnabled:
                            $config.fsrsDynamicDesiredRetentionEnabled,
                    });

                    const alreadyOptimal =
                        (params.length &&
                            params.every(
                                (n, i) => n.toFixed(4) === resp.params[i].toFixed(4),
                            )) ||
                        resp.params.length === 0;

                    let healthCheckMessage = "";
                    if (resp.healthCheckPassed !== undefined) {
                        healthCheckMessage = resp.healthCheckPassed
                            ? tr.deckConfigFsrsGoodFit()
                            : tr.deckConfigFsrsBadFitWarning();
                    }
                    let alreadyOptimalMessage = "";
                    if (alreadyOptimal) {
                        alreadyOptimalMessage = resp.fsrsItems
                            ? tr.deckConfigFsrsParamsOptimal()
                            : tr.deckConfigFsrsParamsNoReviews();
                    }
                    const message = [alreadyOptimalMessage, healthCheckMessage]
                        .filter((a) => a)
                        .join("\n\n");

                    if (message) {
                        setTimeout(() => alert(message), 200);
                    }

                    if (!alreadyOptimal) {
                        $config.fsrsParams6 = resp.params;
                        setTimeout(() => {
                            optimized = true;
                        }, 201);
                    }
                    if (computeParamsProgress) {
                        computeParamsProgress.current = computeParamsProgress.total;
                    }
                },
                (progress) => {
                    if (progress.value.case === "computeParams") {
                        computeParamsProgress = progress.value.value;
                    }
                },
            );
        } finally {
            computingParams = false;
        }
    }

    async function checkParams(): Promise<void> {
        if (checkingParams) {
            await setWantsAbort({});
            return;
        }
        if (state.presetAssignmentsChanged()) {
            alert(tr.deckConfigPleaseSaveYourChangesFirst());
            return;
        }
        checkingParams = true;
        computeParamsProgress = undefined;
        try {
            await runWithBackendProgress(
                async () => {
                    const search = $config.paramSearch
                        ? $config.paramSearch
                        : defaultparamSearch;
                    const resp = await evaluateParamsLegacy({
                        search,
                        ignoreRevlogsBeforeMs: getIgnoreRevlogsBeforeMs(),
                        params: fsrsParams($config),
                    });
                    if (computeParamsProgress) {
                        computeParamsProgress.current = computeParamsProgress.total;
                    }
                    setTimeout(
                        () =>
                            alert(
                                `Log loss: ${resp.logLoss.toFixed(4)}, RMSE(bins): ${(
                                    resp.rmseBins * 100
                                ).toFixed(2)}%. ${tr.deckConfigSmallerIsBetter()}`,
                            ),
                        200,
                    );
                },
                (progress) => {
                    if (progress.value.case === "computeParams") {
                        computeParamsProgress = progress.value.value;
                    }
                },
            );
        } finally {
            checkingParams = false;
        }
    }

    $: computeParamsProgressString = renderWeightProgress(computeParamsProgress);
    $: totalReviews = computeParamsProgress?.reviews ?? undefined;

    function renderWeightProgress(val: ComputeParamsProgress | undefined): String {
        if (!val || !val.total) {
            return "";
        }
        const pct = ((val.current / val.total) * 100).toFixed(1);
        if (val instanceof ComputeRetentionProgress) {
            return `${pct}%`;
        } else {
            if (val.current === val.total) {
                return tr.deckConfigCheckingForImprovement();
            } else {
                return tr.deckConfigPercentOfReviews({ pct, reviews: val.reviews });
            }
        }
    }

    async function computeAllParams(): Promise<void> {
<<<<<<< HEAD
        const modified = await state.isModified();
        if (!modified || confirm(tr.deckConfigFsrsConfirmSaveAndOptimize())) {
            await commitEditing();
            await state.save(UpdateDeckConfigsMode.COMPUTE_ALL_PARAMS);
            window.location.reload();
        }
=======
        await commitEditing();
        const incompatiblePresetNames = state.incompatibleFsrsParamPresetNames();
        if (incompatiblePresetNames.length) {
            const shownPresets = incompatiblePresetNames
                .slice(0, 8)
                .map((name) => `- ${name}`)
                .join("\n");
            const remaining = incompatiblePresetNames.length - 8;
            const remainingText = remaining > 0 ? `\n- ...and ${remaining} more` : "";
            const shouldClear = confirm(
                [
                    "Some presets have incompatible FSRS parameters. Optimize All Presets needs to clear those fields first so the default parameters can be used.",
                    `Affected presets:\n${shownPresets}${remainingText}`,
                    "Clear the incompatible FSRS parameters and continue?",
                ].join("\n\n"),
            );
            if (!shouldClear) {
                return;
            }
            state.clearIncompatibleFsrsParams();
        }
        await state.save(UpdateDeckConfigsMode.COMPUTE_ALL_PARAMS);
>>>>>>> d4f47c2e4b455695ac737608f5d6565fc9171950
    }

    function showSimulatorModal(modal: Modal) {
        if (fsrsParams($config).toString() === initialParams.toString()) {
            modal?.show();
        } else {
            alert(tr.deckConfigFsrsSimulateSavePreset());
        }
    }

    let simulatorModal: Modal;
    let workloadModal: Modal;
</script>

<DynamicallySlottable slotHost={Item} api={{}}>
    <Item>
        <SpinBoxFloatRow
            bind:value={effectiveDesiredRetention}
            defaultValue={defaults.desiredRetention}
            min={0.7}
            max={0.99}
            percentage={true}
            bind:focused={desiredRetentionFocused}
        >
            <TabbedValue
                slot="tabs"
                tabs={desiredRetentionTabs}
                bind:value={effectiveDesiredRetention}
            />
            <SettingTitle on:click={() => openHelpModal("desiredRetention")}>
                {tr.deckConfigDesiredRetention()}
            </SettingTitle>
        </SpinBoxFloatRow>
    </Item>
</DynamicallySlottable>

<button
    class="btn btn-primary"
    on:click={() => {
        simulateFsrsRequest.reviewLimit = 9999;
        showSimulatorModal(workloadModal);
    }}
>
    {tr.deckConfigFsrsDesiredRetentionHelpMeDecideExperimental()}
</button>

<Warning warning={desiredRetentionChangeInfo} className={"alert-info two-line"} />
<Warning warning={desiredRetentionWarning} className={retentionWarningClass} />

<div class="ms-1 me-1">
    <ParamsInputRow bind:value={$config.fsrsParams6} defaultValue={[]}>
        <SettingTitle on:click={() => openHelpModal("modelParams")}>
            {tr.deckConfigWeights()}
        </SettingTitle>
    </ParamsInputRow>

    <ParamsSearchRow
        bind:value={$config.paramSearch}
        placeholder={defaultparamSearch}
    />

    <SwitchRow bind:value={$fsrsReschedule} defaultValue={false}>
        <SettingTitle on:click={() => openHelpModal("rescheduleCardsOnChange")}>
            <GlobalLabel title={tr.deckConfigRescheduleCardsOnChange()} />
        </SettingTitle>
    </SwitchRow>

    {#if $fsrsReschedule}
        <Warning warning={tr.deckConfigRescheduleCardsWarning()} />
    {/if}

    <SwitchRow bind:value={$healthCheck} defaultValue={false}>
        <SettingTitle on:click={() => openHelpModal("healthCheck")}>
            <GlobalLabel
                title={tr.deckConfigSlowSuffix({ text: tr.deckConfigHealthCheck() })}
            />
        </SettingTitle>
    </SwitchRow>

    <Warning warning={rwkvOptimizeCurrent} className="alert-info" />
    <button
        class="btn {computingParams ? 'btn-warning' : 'btn-primary'}"
        disabled={!computingParams && computing}
        on:click={() => computeParams()}
    >
        {#if computingParams}
            {tr.actionsCancel()}
        {:else}
            {tr.deckConfigOptimizeButton()}
        {/if}
    </button>
    {#if state.legacyEvaluate}
        <button
            class="btn {checkingParams ? 'btn-warning' : 'btn-primary'}"
            disabled={!checkingParams && computing}
            on:click={() => checkParams()}
        >
            {#if checkingParams}
                {tr.actionsCancel()}
            {:else}
                {tr.deckConfigEvaluateButton()}
            {/if}
        </button>
    {/if}
    <div>
        {#if computingParams || checkingParams}
            {computeParamsProgressString}
        {:else if totalReviews !== undefined}
            {tr.statisticsReviews({ reviews: totalReviews })}
        {/if}
    </div>
</div>

<div class="m-1">
    <Warning warning={lastOptimizationWarning} className="alert-warning" />
    <Warning warning={rwkvOptimizeAll} className="alert-info" />

    <button class="btn btn-primary" on:click={() => computeAllParams()}>
        {tr.deckConfigSaveAndOptimize()}
    </button>
</div>

<<<<<<< HEAD
<hr />

<div class="m-1">
    <button class="btn btn-primary" on:click={() => showSimulatorModal(simulatorModal)}>
        {tr.deckConfigFsrsSimulatorExperimental()}
    </button>
</div>
=======
            <details class="fsrs-advanced m-1" open={study}>
                <summary>{tr.deckConfigAdvancedSettings()}</summary>

                <div>
                    <button
                        class="btn btn-outline-primary"
                        on:click={() => {
                            simulateFsrsRequest.reviewLimit = 9999;
                            showSimulatorModal(workloadModal);
                        }}
                    >
                        {tr.deckConfigFsrsDesiredRetentionHelpMeDecideExperimental()}
                    </button>
                </div>

                <Warning warning={lastOptimizationWarning} className="alert-warning" />

                {#if $config.fsrsVersion === DeckConfig_Config_FsrsVersion.SEVEN}
                    <SwitchRow
                        bind:value={includeSameDayReviewsInFsrs7}
                        defaultValue={true}
                    >
                        <SettingTitle>Include same-day reviews in FSRS-7</SettingTitle>
                    </SwitchRow>
                    <SwitchRow
                        bind:value={enableSchedulingPenaltiesInFsrs7}
                        defaultValue={DEFAULT_FSRS7_SCHEDULING_PENALTIES}
                    >
                        <SettingTitle>
                            Use scheduling penalties in FSRS-7 optimization
                        </SettingTitle>
                    </SwitchRow>
                    <button
                        class="btn {checkingSameDayDecision
                            ? 'btn-warning'
                            : 'btn-outline-primary'}"
                        disabled={!checkingSameDayDecision && computing}
                        on:click={() => checkSameDayDecision()}
                    >
                        {#if checkingSameDayDecision}
                            {tr.actionsCancel()}
                        {:else}
                            Same-day reviews: Help Me Decide
                        {/if}
                    </button>
                {/if}

                {#if $config.fsrsVersion === DeckConfig_Config_FsrsVersion.SIX}
                    <ParamsInputRow bind:value={$config.fsrsParams6} defaultValue={[]}>
                        <SettingTitle on:click={() => openHelpModal("modelParams")}>
                            {tr.deckConfigWeights()}
                        </SettingTitle>
                    </ParamsInputRow>
                {:else if $config.fsrsVersion === DeckConfig_Config_FsrsVersion.FIVE}
                    <ParamsInputRow bind:value={$config.fsrsParams5} defaultValue={[]}>
                        <SettingTitle on:click={() => openHelpModal("modelParams")}>
                            {tr.deckConfigWeights()}
                        </SettingTitle>
                    </ParamsInputRow>
                {:else if $config.fsrsVersion === DeckConfig_Config_FsrsVersion.FOUR}
                    <ParamsInputRow bind:value={$config.fsrsParams4} defaultValue={[]}>
                        <SettingTitle on:click={() => openHelpModal("modelParams")}>
                            {tr.deckConfigWeights()}
                        </SettingTitle>
                    </ParamsInputRow>
                {:else}
                    <ParamsInputRow bind:value={$config.fsrsParams7} defaultValue={[]}>
                        <SettingTitle on:click={() => openHelpModal("modelParams")}>
                            {tr.deckConfigWeights()}
                        </SettingTitle>
                    </ParamsInputRow>
                {/if}

                {#if $config.fsrsVersion === DeckConfig_Config_FsrsVersion.SEVEN}
                    <SwitchRow
                        bind:value={$config.fsrsDynamicDesiredRetentionEnabled}
                        defaultValue={false}
                    >
                        <SettingTitle>Dynamic DR (ADR)</SettingTitle>
                    </SwitchRow>

                    {#if $config.fsrsDynamicDesiredRetentionEnabled}
                        <SwitchRow
                            bind:value={$config.fsrsDynamicDesiredRetentionClamp}
                            defaultValue={false}
                        >
                            <SettingTitle>
                                Clamp Unsupported Dynamic DR Targets
                            </SettingTitle>
                        </SwitchRow>
                        <ParamsInputRow
                            bind:value={$config.fsrsDynamicDesiredRetentionParams}
                            defaultValue={[]}
                            validParamCounts={[0, 15]}
                            ariaLabel="Dynamic DR ADR policy parameters"
                        >
                            <SettingTitle>ADR Policy Parameters</SettingTitle>
                        </ParamsInputRow>
                        <ParamsInputRow
                            bind:value={$config.fsrsDynamicDesiredRetentionWeights}
                            defaultValue={[]}
                            validParamCounts={dynamicDesiredRetentionCalibrationCounts}
                            ariaLabel="Dynamic DR calibration weights"
                        >
                            <SettingTitle>Calibration Weights</SettingTitle>
                        </ParamsInputRow>
                        <ParamsInputRow
                            bind:value={$config.fsrsDynamicDesiredRetentionAvgDrs}
                            defaultValue={[]}
                            validParamCounts={dynamicDesiredRetentionCalibrationCounts}
                            ariaLabel="Dynamic DR calibration average desired retentions"
                        >
                            <SettingTitle>Calibration Avg ADR DRs</SettingTitle>
                        </ParamsInputRow>
                        <div class="dynamic-dr-actions">
                            <span>
                                Weight:
                                {dynamicDesiredRetentionWeight === null
                                    ? "n/a"
                                    : dynamicDesiredRetentionWeight.toFixed(2)}
                            </span>
                            <span>
                                Bounds:
                                {formatDynamicDrBound(
                                    $config.fsrsDynamicDesiredRetentionMin,
                                )}
                                -
                                {formatDynamicDrBound(
                                    $config.fsrsDynamicDesiredRetentionMax,
                                )}
                            </span>
                            <button
                                class="btn btn-outline-primary"
                                disabled={!dynamicDesiredRetentionReady}
                                on:click={() =>
                                    dynamicDesiredRetentionPlotModal?.show()}
                            >
                                Visualize DR plot
                            </button>
                        </div>
                        <Warning
                            warning={dynamicDesiredRetentionWarning}
                            className="alert-warning"
                        />
                    {/if}
                {/if}

                <ParamsSearchRow
                    bind:value={$config.paramSearch}
                    placeholder={defaultparamSearch}
                >
                    <SettingTitle>Optimize Search Filter</SettingTitle>
                </ParamsSearchRow>
                <ParamsSearchRow
                    bind:value={evaluationSearchFilter}
                    placeholder={defaultparamSearch}
                >
                    <SettingTitle>Evaluation Search Filter</SettingTitle>
                </ParamsSearchRow>

                <SwitchRow bind:value={$fsrsReschedule} defaultValue={false}>
                    <SettingTitle
                        on:click={() => openHelpModal("rescheduleCardsOnChange")}
                    >
                        <GlobalLabel title={tr.deckConfigRescheduleCardsOnChange()} />
                    </SettingTitle>
                </SwitchRow>

                {#if $fsrsReschedule}
                    <Warning warning={tr.deckConfigRescheduleCardsWarning()} />
                {/if}

                <SwitchRow bind:value={$healthCheck} defaultValue={false}>
                    <SettingTitle on:click={() => openHelpModal("healthCheck")}>
                        <GlobalLabel
                            title={tr.deckConfigSlowSuffix({
                                text: tr.deckConfigHealthCheck(),
                            })}
                        />
                    </SettingTitle>
                </SwitchRow>

                <button
                    class="btn {checkingHealth ? 'btn-warning' : 'btn-primary'}"
                    disabled={!checkingHealth && computing}
                    on:click={() => checkHealth()}
                >
                    {#if checkingHealth}
                        {tr.actionsCancel()}
                    {:else}
                        {tr.deckConfigHealthCheckButton()}
                    {/if}
                </button>
                {#if state.legacyEvaluate}
                    <button
                        class="btn {checkingParams ? 'btn-warning' : 'btn-primary'}"
                        disabled={!checkingParams && computing}
                        on:click={() => checkParams()}
                    >
                        {#if checkingParams}
                            {tr.actionsCancel()}
                        {:else}
                            {tr.deckConfigEvaluateButton()}
                        {/if}
                    </button>
                {/if}
                <button
                    class="btn btn-primary"
                    on:click={() => showSimulatorModal(simulatorModal)}
                >
                    {tr.deckConfigFsrsSimulatorExperimental()}
                </button>
            </details>
        </TitledContainer>
    </Row>
{/if}
>>>>>>> d4f47c2e4b455695ac737608f5d6565fc9171950

<SimulatorModal
    bind:modal={simulatorModal}
    {state}
    {simulateFsrsRequest}
    {computing}
    {openHelpModal}
    {onPresetChange}
/>

<SimulatorModal
    bind:modal={workloadModal}
    workload
    {state}
    {simulateFsrsRequest}
    {computing}
    {openHelpModal}
    {onPresetChange}
/>

<style>
    .btn {
        margin-bottom: 0.375rem;
    }

    :global(.two-line) {
        white-space: pre-wrap;
        min-height: calc(2ch + 30px);
        box-sizing: content-box;
        display: flex;
        align-content: center;
        flex-wrap: wrap;
    }

    hr {
        border-top: 1px solid var(--border);
        opacity: 1;
    }
</style>
