<!--
Copyright: Anki Software, LLC and contributors
License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html
-->
<script lang="ts">
    import { rwkvOfflineInstantPassStep } from "@generated/backend";
    import { RwkvOfflineModel_State } from "@generated/anki/scheduler_pb";
    import * as tr from "@generated/ftl";
    import { onMount } from "svelte";

    let status = "";

    onMount(() => {
        const controller = new AbortController();
        let timer: ReturnType<typeof setTimeout> | undefined;
        let remaining = 150;

        async function refresh(): Promise<void> {
            try {
                const p = await rwkvOfflineInstantPassStep(
                    { restart: false, statusOnly: true },
                    { signal: controller.signal, alertOnError: false },
                );
                if (controller.signal.aborted) {
                    return;
                }
                if (p.available) {
                    const reviews = Number(p.reviewsAbsorbed);
                    status = p.scored
                        ? tr.deckConfigRwkvStatusScored({
                              reviews,
                              cards: Number(p.scored),
                          })
                        : tr.deckConfigRwkvStatusActive({ reviews });
                } else if (p.modelState === RwkvOfflineModel_State.NO_MODEL) {
                    status = tr.deckConfigRwkvStatusNoModel();
                } else if (p.buildError) {
                    status = tr.deckConfigRwkvStatusFailed({ error: p.buildError });
                } else if (
                    p.modelState === RwkvOfflineModel_State.BUILDING &&
                    remaining-- > 0
                ) {
                    status =
                        p.replayTotal > 0n
                            ? tr.deckConfigRwkvStatusProgress({
                                  currentCount: Number(p.replayDone),
                                  total: Number(p.replayTotal),
                              })
                            : tr.deckConfigRwkvStatusLoading();
                    timer = setTimeout(refresh, 2000);
                } else {
                    status = tr.deckConfigRwkvStatusUnavailable();
                }
            } catch (error) {
                if (!controller.signal.aborted) {
                    status = tr.deckConfigRwkvStatusError({ error: String(error) });
                }
            }
        }

        void refresh();
        return () => {
            controller.abort();
            clearTimeout(timer);
        };
    });
</script>

<p>{status}</p>
