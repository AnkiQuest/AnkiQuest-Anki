// Copyright: Anki Software, LLC and contributors
// License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

import * as fabric from "fabric";

import { get, type Readable } from "svelte/store";
import { stopDraw } from "./lib";
import { undoStack } from "./tool-undo-redo";

export const fillMask = (canvas: fabric.Canvas, colourStore: Readable<string>): void => {
    // remove selectable for shapes
    canvas.discardActiveObject();
    canvas.forEachObject(function(o) {
        o.selectable = false;
        if (o instanceof fabric.Group) {
            o.subTargetCheck = true;
        }
    });
    canvas.selectionColor = "rgba(0, 0, 0, 0)";
    stopDraw(canvas);

    canvas.on("mouse:down", function(o) {
        const target = o.target instanceof fabric.Group ? o.subTargets?.[0] : o.target;
        const colour = get(colourStore);
        if (!target || target.fill === colour) { return; }
        target.set("fill", colour);
        canvas.requestRenderAll();
        undoStack.onObjectModified();
    });
};
