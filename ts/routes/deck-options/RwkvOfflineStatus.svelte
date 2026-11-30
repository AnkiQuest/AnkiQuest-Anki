<!--
Copyright: Anki Software, LLC and contributors
License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html
-->
<script lang="ts">
    import { rwkvOfflineInstantPassStep } from "@generated/backend";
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
                if (controller.signal.aborted) return;
                if (p.available) {
                    const reviews = p.reviewsAbsorbed.toLocaleString();
                    status = p.scored
                        ? `RWKV is active: ${reviews} reviews absorbed, ${p.scored.toLocaleString()} cards scored.`
                        : `RWKV is active: ${reviews} reviews absorbed.`;
                } else if (p.buildError) {
                    status = `RWKV failed to load: ${p.buildError}. Save the options to retry.`;
                } else if (remaining-- > 0) {
                    status = p.replayTotal > 0n
                        ? `RWKV is loading (${p.replayDone.toLocaleString()} / ${p.replayTotal.toLocaleString()} reviews).`
                        : "RWKV is loading on this device…";
                    timer = setTimeout(refresh, 2000);
                } else {
                    status = "RWKV is unavailable on this device.";
                }
            } catch (error) {
                if (!controller.signal.aborted) status = `RWKV status unavailable: ${error}`;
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
