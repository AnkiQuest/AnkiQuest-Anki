import "fabric";

declare module "fabric" {
    interface FabricObject {
        id: string;
        ordinal: number;
        /** Ungrouping must not create an extra undo entry. */
        destroyed: boolean;
    }
}
