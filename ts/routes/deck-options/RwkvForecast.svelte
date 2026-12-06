<!--
Copyright: Anki Software, LLC and contributors
Copyright: Ankitects Pty Ltd and contributors
License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html
-->
<!--
kuma3 (phones): the desktop "RWKV forecast" add-on's deck options part. Under desired
retention: this preset's review cards due / near / safe now at the current vs the selected
desired retention, and a histogram (cards grouped by recall, red line at the selected
DR). Recall does not depend on the target, so typing a DR only moves the line. Every number
means "if you stop reviewing now". Recall comes from the backend (`rwkv_offline_forecast`
in rslib/src/scheduler/rwkv/offline.rs).

"minimum" (blue) = cards that are not due but are in today's reviews to reach "minimum reviews
per day"; "waiting" = due cards the deck list leaves out until enough other cards were answered
(minimum intervening reviews). For the current DR both come from the backend's own deck count;
for a typed DR the minimum is estimated (see minimumAt).
-->
<script lang="ts">
    import {
        RwkvOfflineForecastRequest,
        RwkvOfflineForecastResponse,
        RwkvOfflineModel_State,
    } from "@generated/anki/scheduler_pb";
    import { postProto } from "@generated/post";
    import * as tr from "@generated/ftl";
    import { onDestroy } from "svelte";
    import {
        AXIS_MIN,
        forecastHistogram,
        type ForecastKind,
        recallPercent,
    } from "./rwkv-forecast-distribution";

    /** The preset's name, escaped for a search. */
    export let presetSearch: string;
    /** The desired retention being typed. */
    export let selected: number;

    const NEAR_MARGIN = 0.03;

    type Card = { recall: number; target: number; minimum: boolean; waiting: boolean };
    let cards: Card[] | null = null;
    let status = tr.deckConfigRwkvStatusCalculating();
    // while RWKV loads (no runtime yet, no error): ask again every POLL_MS
    const POLL_MS = 2000;
    const MAX_TRIES = 150;
    let tries = 0;
    let request: AbortController | undefined;
    let timer: ReturnType<typeof setTimeout> | undefined;

    async function load(search: string, signal: AbortSignal): Promise<void> {
        try {
            const reply = await postProto(
                "rwkvOfflineForecast",
                new RwkvOfflineForecastRequest({
                    search: `preset:"${search}" is:review -is:learn -is:suspended -is:buried`,
                    offsetsSecs: [BigInt(0)],
                }),
                RwkvOfflineForecastResponse,
                { signal, alertOnError: false },
            );
            if (signal.aborted) {
                return;
            }
            if (!reply.available) {
                cards = null;
                if (reply.modelState === RwkvOfflineModel_State.NO_MODEL) {
                    status = tr.deckConfigRwkvStatusNoModel();
                } else if (reply.buildError) {
                    status = tr.deckConfigRwkvStatusFailed({ error: reply.buildError });
                } else if (reply.modelState === RwkvOfflineModel_State.BUILDING) {
                    // the forecast call starts the build; ask again until it is in
                    status = tr.deckConfigRwkvStatusLoading();
                    if (tries++ < MAX_TRIES) {
                        clearTimeout(timer);
                        timer = setTimeout(() => void load(search, signal), POLL_MS);
                    } else {
                        status = tr.deckConfigRwkvStatusUnavailable();
                    }
                } else {
                    status = tr.deckConfigRwkvStatusUnavailable();
                }
                return;
            }
            cards = reply.cards
                .filter((c) => c.recall.length > 0)
                .map((c) => ({
                    recall: c.recall[0],
                    target: c.targetRetention,
                    minimum: c.minimumToday,
                    waiting: c.waiting,
                }));
            status = cards.length ? "" : tr.deckConfigRwkvForecastEmpty();
        } catch (error) {
            if (signal.aborted) {
                return;
            }
            cards = null;
            status = tr.deckConfigRwkvForecastError({ error: String(error) });
        }
    }

    // a function, so the reactive statement depends on presetSearch only (not timer/tries)
    function restart(search: string): void {
        tries = 0;
        cards = null;
        status = tr.deckConfigRwkvStatusCalculating();
        clearTimeout(timer);
        request?.abort();
        request = new AbortController();
        void load(search, request.signal);
    }
    $: restart(presetSearch);
    onDestroy(() => {
        request?.abort();
        clearTimeout(timer);
    });

    /**
     * The cards "minimum reviews per day" adds at `target`. At the current DR, the backend's.
     * Otherwise: today's total (counted due + minimum) stays while the minimum is not reached,
     * filled with the lowest-recall cards that are not due at `target`.
     * ponytail: per preset, ignores parent decks' own minimums; exact only at the current DR.
     */
    function minimumAt(list: Card[], target: number | null): Set<Card> {
        if (target === null || list.every((c) => Math.abs(c.target - target) < 1e-4)) {
            return new Set(list.filter((c) => c.minimum));
        }
        const added = list.filter((c) => c.minimum).length;
        if (!added) {
            return new Set();
        }
        const counted = (t: (c: Card) => number) =>
            list.filter((c) => c.recall < t(c) && !c.waiting).length;
        const total = counted((c) => c.target) + added;
        const fill = Math.max(0, total - counted(() => target));
        const candidates = list
            .filter((c) => c.recall >= target)
            .sort((a, b) => a.recall - b.recall);
        return new Set(candidates.slice(0, fill));
    }

    function kind(c: Card, target: number, minimum: Set<Card>): ForecastKind {
        if (c.recall < target) {
            return "due";
        }
        if (minimum.has(c)) {
            return "minimum";
        }
        return c.recall < target + NEAR_MARGIN ? "near" : "safe";
    }

    function counts(list: Card[], target: number | null): Record<string, number> {
        const minimum = minimumAt(list, target);
        const out: Record<string, number> = {
            due: 0,
            minimum: 0,
            near: 0,
            safe: 0,
            waiting: 0,
        };
        for (const c of list) {
            const t = target ?? c.target;
            out[kind(c, t, minimum)] += 1;
            if (c.waiting && c.recall < t) {
                out.waiting += 1;
            }
        }
        return out;
    }

    function layout(list: Card[], target: number) {
        const minimum = minimumAt(list, target);
        return forecastHistogram(list, (card) => kind(card, target, minimum));
    }

    function dueCell(n: Record<string, number>): string {
        return n.waiting
            ? tr.deckConfigRwkvForecastWaiting({
                  total: n.due,
                  readyCount: n.due - n.waiting,
                  waitingCount: n.waiting,
              })
            : n.due.toLocaleString();
    }

    $: current = cards?.length ? counts(cards, null) : null;
    $: chosen = cards?.length ? counts(cards, selected) : null;
    $: currentLabel = cards
        ? [...new Set(cards.map((c) => `${+(c.target * 100).toFixed(2)}%`))].join("/")
        : "";
    $: bar = cards?.length ? layout(cards, selected) : null;
    const ticks = [0, 1, 2, 3, 4].map((k) => AXIS_MIN + ((1 - AXIS_MIN) * k) / 4);
</script>

<div class="rwkv-forecast ms-1 me-1">
    <div class="title">
        {tr.deckConfigRwkvForecastHeading()}
        <span class="note">
            {#if cards?.length}
                {tr.deckConfigRwkvForecastSummary({
                    count: cards.length,
                    amount: NEAR_MARGIN * 100,
                })}
            {:else}
                {status}
            {/if}
        </span>
    </div>
    {#if cards?.length && current && chosen}
        <table>
            <thead>
                <tr>
                    <th></th>
                    <th>
                        {tr.deckConfigRwkvForecastCurrent({ retention: currentLabel })}
                    </th>
                    <th>
                        {tr.deckConfigRwkvForecastSelected({
                            retention: `${(selected * 100).toFixed(2)}%`,
                        })}
                    </th>
                </tr>
            </thead>
            <tbody>
                <tr>
                    <th class="due">{tr.deckConfigRwkvForecastDue()}</th>
                    <td>{dueCell(current)}</td>
                    <td>{dueCell(chosen)}</td>
                </tr>
                {#if current.minimum || chosen.minimum}
                    <tr>
                        <th class="minimum">{tr.deckConfigRwkvForecastMinimum()}</th>
                        <td>{current.minimum}</td>
                        <td>{chosen.minimum}</td>
                    </tr>
                {/if}
                {#each ["near", "safe"] as k}
                    <tr>
                        <th class={k}>
                            {k === "near"
                                ? tr.deckConfigRwkvForecastNear()
                                : tr.deckConfigRwkvForecastSafe()}
                        </th>
                        <td>{current[k]}</td>
                        <td>{chosen[k]}</td>
                    </tr>
                {/each}
            </tbody>
        </table>
    {/if}
    {#if bar}
        <div class="bar" style="height: {bar.height}px">
            <div class="target" style="left: {recallPercent(selected)}%"></div>
            {#each bar.columns as column}
                <div
                    class="bin"
                    style="left: {column.left}%; height: {column.height}px; width: {bar.width}%; background: {column.fill}"
                ></div>
            {/each}
        </div>
        <div class="axis">
            {#each ticks as v}
                <span style="left: {recallPercent(v)}%">{Math.round(v * 100)}%</span>
            {/each}
        </div>
    {/if}
</div>

<style>
    .rwkv-forecast {
        margin-bottom: 0.75rem;
        --due-color: #ef5350;
        --near-color: #ffa726;
        --safe-color: #66bb6a;
        --minimum-color: #42a5f5;
    }

    .title {
        font-weight: 600;
        margin-bottom: 0.375rem;
    }

    .note {
        font-weight: normal;
        opacity: 0.6;
        font-size: 0.85em;
    }

    table {
        width: 100%;
        font-size: 0.9rem;
        border-collapse: collapse;
    }

    th,
    td {
        padding: 0.35rem 0.5rem;
        border: 1px solid var(--border);
        text-align: left;
        white-space: nowrap;
    }

    thead th {
        background: var(--canvas-elevated);
    }

    /* one colour per kind: the column heading's text and its dots */
    .due {
        --kind: var(--due-color);
    }

    .near {
        --kind: var(--near-color);
    }

    .safe {
        --kind: var(--safe-color);
    }

    .minimum {
        --kind: var(--minimum-color);
    }

    th {
        color: var(--kind);
    }

    .bar {
        position: relative;
        margin: 0.8em 6px 0;
        border-bottom: 1px solid rgba(128, 128, 128, 0.5);
    }

    .bin {
        position: absolute;
        bottom: 0;
    }

    .target {
        position: absolute;
        z-index: 1;
        top: -4px;
        bottom: 0;
        width: 2px;
        margin-left: -1px;
        background: #ef5350;
    }

    .axis {
        position: relative;
        height: 14px;
        margin: 0 6px 0.8em;
        font-size: 10px;
        opacity: 0.6;
    }

    .axis span {
        position: absolute;
        transform: translateX(-50%);
        white-space: nowrap;
    }
</style>
