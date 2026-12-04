// Copyright: Anki Software, LLC and contributors
// License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

import { expect, test } from "vitest";

import { forecastHistogram } from "./rwkv-forecast-distribution";

test("a large preset uses one column per recall interval", () => {
    const cards = Array.from({ length: 100_000 }, (_, i) => ({ recall: i / 99_999 }));
    const bar = forecastHistogram(cards, (card) => card.recall < 0.9 ? "due" : "safe");
    expect(bar.columns).toHaveLength(67);
    expect(bar.columns[0].left).toBe(0);
    expect(bar.columns.at(-1)!.left + bar.width).toBeCloseTo(100);
    expect(bar.columns[0].fill).toBe("var(--due-color)");
    expect(bar.columns.at(-1)!.fill).toBe("var(--safe-color)");
});

test("shared recall intervals retain each card category's proportion", () => {
    const cards = [{ recall: 0.83, due: false }, { recall: 0.83, due: true }];
    const bar = forecastHistogram(cards, (card) => card.due ? "due" : "minimum");
    expect(bar.columns).toHaveLength(1);
    expect(bar.columns[0].fill).toBe(
        "linear-gradient(to top, var(--due-color) 0% 50%, var(--minimum-color) 50% 100%)",
    );
});
