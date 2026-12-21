// Copyright: Anki Software, LLC and contributors
// License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

import { CardStatsResponse, RevlogEntry_ReviewKind } from "@generated/anki/stats_pb";

import { expect, test } from "./fixtures";

test("a narrow review log keeps saved predictions aligned and clears them for older cards", async ({ page }) => {
    await page.setViewportSize({ width: 320, height: 640 });
    const review = {
        reviewKind: RevlogEntry_ReviewKind.REVIEW,
        interval: 86400n,
        takenSecs: 5,
    };
    const stats = new CardStatsResponse({
        cardId: 1n,
        revlog: [
            { ...review, time: 1700172800n, buttonChosen: 3, fsrsRecall: 0 },
            { ...review, time: 1700086400n, buttonChosen: 2 },
            { ...review, time: 1700000000n, buttonChosen: 1, fsrsRecall: 0.75, rwkvRecall: 0.5 },
        ],
    });
    await page.route("**/_anki/cardStats", (route) => route.fulfill({ body: Buffer.from(stats.toBinary()) }));
    await page.goto("/card-info/1");

    const log = page.locator(".revlog-table");
    const cells = (heading: string) =>
        log.locator(".column").filter({ hasText: heading }).locator(".column-content > div");
    await expect(cells("Rating")).toHaveText(["3", "2", "1"]);
    await expect(cells("FSRS recall")).toHaveText(["0%", "", "75%"]);
    await expect(cells("RWKV recall")).toHaveText(["", "", "50%"]);
    expect(await cells("FSRS recall").nth(1).evaluate((row) => row.clientHeight)).toBeGreaterThan(0);

    const last = cells("RWKV recall").last();
    await last.scrollIntoViewIfNeeded();
    await expect(last).toBeInViewport();
    expect(await log.evaluate((table) => table.scrollLeft)).toBeGreaterThan(0);

    // Reuse the same view as the host does when the selected card changes.
    stats.cardId = 2n;
    stats.revlog = [stats.revlog[1]];
    await page.evaluate(() => (window as any).anki.updateCard("2"));
    await expect(cells("Rating")).toHaveText(["2"]);
    await expect(log.getByText("FSRS recall")).toHaveCount(0);
    await expect(log.getByText("RWKV recall")).toHaveCount(0);
});
