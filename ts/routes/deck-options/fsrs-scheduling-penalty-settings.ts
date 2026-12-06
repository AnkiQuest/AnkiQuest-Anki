// Copyright: Anki Software, LLC and contributors
// License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

export interface Fsrs7SchedulingPenaltySettings {
    enableSchedulingPenalties: boolean;
}

const KEY = "fsrs7EnableSchedulingPenalties";

function readBool(value: unknown, fallback: boolean): boolean {
    return typeof value === "boolean" ? value : fallback;
}

export function readFsrs7SchedulingPenaltySettings(
    auxData: Record<string, unknown>,
    defaultEnabled: boolean,
): Fsrs7SchedulingPenaltySettings {
    return {
        enableSchedulingPenalties: readBool(
            auxData[KEY],
            defaultEnabled,
        ),
    };
}

export function withFsrs7SchedulingPenaltySettings(
    auxData: Record<string, unknown>,
    settings: Fsrs7SchedulingPenaltySettings,
    defaultEnabled: boolean,
): Record<string, unknown> | undefined {
    const current = readFsrs7SchedulingPenaltySettings(auxData, defaultEnabled);
    if (
        current.enableSchedulingPenalties === settings.enableSchedulingPenalties
    ) {
        return;
    }

    return {
        ...auxData,
        [KEY]: settings.enableSchedulingPenalties,
    };
}
