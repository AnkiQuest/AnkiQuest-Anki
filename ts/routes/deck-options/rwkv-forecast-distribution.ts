// Copyright: Anki Software, LLC and contributors
// License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

export const AXIS_MIN = 0.6;
const MAX_HEIGHT = 70;
const RECALL_BIN_WIDTH = 0.006;
const BIN_COUNT = Math.ceil((1 - AXIS_MIN) / RECALL_BIN_WIDTH);
const kinds = ["due", "minimum", "near", "safe"] as const;
export type ForecastKind = typeof kinds[number];

export const recallPercent = (recall: number) => Math.max(0, Math.min(1, (recall - AXIS_MIN) / (1 - AXIS_MIN))) * 100;

/** One coloured column per recall interval, independent of the card count. */
export function forecastHistogram<T extends { recall: number }>(
    cards: T[],
    classify: (card: T) => ForecastKind,
) {
    const bins = Array.from({ length: BIN_COUNT }, () => ({
        total: 0,
        due: 0,
        minimum: 0,
        near: 0,
        safe: 0,
    }));
    let tallest = 1;
    for (const card of cards) {
        const index = Math.min(BIN_COUNT - 1, Math.floor(recallPercent(card.recall) * BIN_COUNT / 100));
        const bin = bins[index];
        bin[classify(card)]++;
        tallest = Math.max(tallest, ++bin.total);
    }

    const unit = Math.min(7, MAX_HEIGHT / tallest);
    const columns = bins.flatMap((bin, index) => {
        if (!bin.total) {
            return [];
        }
        let end = 0;
        const present = kinds.filter((k) => bin[k] > 0);
        const colors = present.map((k) => {
            const start = end;
            end += 100 * bin[k] / bin.total;
            return `var(--${k}-color) ${start}% ${end}%`;
        });
        return [{
            left: 100 * index / BIN_COUNT,
            height: Math.max(1, unit * bin.total),
            fill: present.length === 1
                ? `var(--${present[0]}-color)`
                : `linear-gradient(to top, ${colors.join(", ")})`,
        }];
    });
    return { columns, height: tallest * unit + 4, width: 100 / BIN_COUNT };
}
