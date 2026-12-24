// Copyright: Anki Software, LLC and contributors
// License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

import {
    DeckConfig_Config_SuspendedCardOrder,
    DeckConfigsForUpdate,
    UpdateDeckConfigsMode,
    UpdateDeckConfigsRequest,
} from "@generated/anki/deck_config_pb";

import { expect, test } from "./fixtures";

test("FSRS parameter unlock timing survives mounting and unmounting", async ({ page }) => {
    await page.clock.install();
    await page.goto("/deck-options/1");

    const fsrs = page.getByRole("checkbox", { name: /^FSRS\b/ });
    const parameters = page.getByRole("button", { name: "FSRS Parameters", exact: true });
    const input = parameters.locator("textarea");
    await expect(fsrs).not.toBeChecked();
    await expect(parameters).toHaveCount(0);
    await page.clock.pauseAt(await page.evaluate(() => Date.now() + 1000));

    async function setTimeoutMs(ms: number): Promise<void> {
        await page.evaluate((ms) => (window as any).anki.setParameterUnlockClickTimeoutMs(ms), ms);
    }

    async function clickThreeTimes(interval: number): Promise<void> {
        await parameters.click();
        await page.clock.runFor(interval);
        await parameters.click();
        await expect(input).toBeDisabled();
        await page.clock.runFor(interval);
        await parameters.click();
    }

    await setTimeoutMs(1000);
    const defaultMs = await page.evaluate(() => (window as any).anki.defaultParameterUnlockClickTimeoutMs);
    expect(defaultMs).toBe(500);

    // The host can configure timing before the first mount, and remounts retain it.
    for (let mount = 0; mount < 2; mount++) {
        await fsrs.check();
        await expect(input).toBeDisabled();
        await clickThreeTimes(750);
        await expect(input).toBeEnabled();
        await fsrs.uncheck();
        await expect(parameters).toHaveCount(0);
    }

    // Changing the timeout while the controls are absent applies to their next mount.
    await setTimeoutMs(2000);
    await fsrs.check();
    await clickThreeTimes(1250);
    await expect(input).toBeEnabled();
    await fsrs.uncheck();
    await fsrs.check();

    // Changes made after mounting also apply, without changing the three-click gate.
    await setTimeoutMs(defaultMs);
    await clickThreeTimes(750);
    await expect(input).toBeDisabled();
    await page.clock.runFor(defaultMs + 1);
    await clickThreeTimes(100);
    await expect(input).toBeEnabled();

    // Host preferences last for this page only; a fresh page starts at the default.
    await setTimeoutMs(2000);
    await page.reload();
    await expect(fsrs).not.toBeChecked();
    await fsrs.check();
    await clickThreeTimes(750);
    await expect(input).toBeDisabled();
});

test("a narrow deck options page explains the effect of studying suspended cards", async ({ page }) => {
    await page.setViewportSize({ width: 320, height: 640 });
    await page.goto("/deck-options/1");

    const include = page.getByRole("checkbox", { name: "Include manually suspended cards" });
    const notice = page.getByText("Answering a manually suspended card unsuspends it.", { exact: true });
    await expect(include).not.toBeChecked();
    await expect(notice).toBeHidden();

    await include.check();
    await expect(notice).toBeVisible();
    await include.uncheck();
    await expect(notice).toBeHidden();
});

test("saving a preset from an older deck preserves the suspended card order on reload", async ({ page }) => {
    await page.setViewportSize({ width: 320, height: 640 });
    const save = "**/_anki/updateDeckConfigs";
    const captured: { request?: UpdateDeckConfigsRequest } = {};
    // Keep the shared test collection unchanged. Replay only the preset sent by the page.
    await page.route(save, (route) => route.fulfill({ body: "" }));
    await page.route("**/_anki/getDeckConfigsForUpdate", async (route) => {
        const response = await route.fetch();
        const data = DeckConfigsForUpdate.fromBinary(await response.body());
        const deck = data.currentDeck!;
        deck.limits = undefined;
        const saved = captured.request;
        if (saved) {
            const preset = data.allConfig.find((entry) => entry.config?.id === deck.configId)!;
            preset.config = saved.configs.find((config) => config.id === deck.configId);
        }
        await route.fulfill({ response, body: Buffer.from(data.toBinary()) });
    });
    await page.goto("/deck-options/1");

    const include = page.getByRole("checkbox", { name: "Include manually suspended cards" });
    await expect(include).not.toBeChecked();
    await include.check();
    await page.getByRole("combobox").filter({ hasText: "Mix with new cards" }).click();
    await page.getByText("Suspended cards first", { exact: true }).click();

    const response = page.waitForResponse(save);
    await page.getByText("Save", { exact: true }).click();
    const saved = UpdateDeckConfigsRequest.fromBinary((await response).request().postDataBuffer()!);
    captured.request = saved;
    expect(saved.mode).toBe(UpdateDeckConfigsMode.NORMAL);
    expect(saved.limits?.rwkvRespectSubdeckMinimums).toBeUndefined();
    expect(saved.limits?.rwkvApplyRespectSubdeckMinimumsToChildren).toBe(false);
    expect(saved.configs.find((config) => config.id === 1n)?.config).toMatchObject({
        includeSuspendedCardsInLearnablePool: true,
        suspendedCardOrder: DeckConfig_Config_SuspendedCardOrder.SUSPENDED_BEFORE_NEW,
    });

    await page.reload();
    await expect(include).toBeChecked();
    await expect(page.getByRole("combobox").filter({ hasText: "Suspended cards first" })).toBeVisible();
});

test("the subdeck minimum choice is saved on the deck, not its preset", async ({ page }) => {
    const save = "**/_anki/updateDeckConfigs";
    // Keep the shared test collection unchanged.
    await page.route(save, (route) => route.fulfill({ body: "" }));
    await page.route("**/_anki/getDeckConfigsForUpdate", async (route) => {
        const response = await route.fetch();
        const data = DeckConfigsForUpdate.fromBinary(await response.body());
        const preset = data.allConfig.find((entry) => entry.config?.id === data.currentDeck!.configId)!;
        preset.config!.config!.rwkvReviewInstantOrderEnabled = true;
        await route.fulfill({ response, body: Buffer.from(data.toBinary()) });
    });
    await page.goto("/deck-options/1");

    const respect = page.getByRole("checkbox", { name: "Also honor subdeck minimums" });
    const applyToChildren = page.getByRole("checkbox", { name: "Apply this setting to all subdecks on save" });
    await expect(respect).not.toBeChecked();
    await expect(applyToChildren).not.toBeChecked();

    const saveLimits = async () => {
        const response = page.waitForResponse(save);
        await page.getByText("Save", { exact: true }).click();
        return UpdateDeckConfigsRequest.fromBinary((await response).request().postDataBuffer()!).limits;
    };

    await respect.check();
    expect(await saveLimits()).toMatchObject({
        rwkvRespectSubdeckMinimums: true,
        rwkvApplyRespectSubdeckMinimumsToChildren: false,
    });

    await page.reload();
    await respect.check();
    await applyToChildren.check();
    expect(await saveLimits()).toMatchObject({
        rwkvRespectSubdeckMinimums: true,
        rwkvApplyRespectSubdeckMinimumsToChildren: true,
    });
});
