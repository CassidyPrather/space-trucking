// Where everything in the grey box stands, in metres.
//
// Engine-free so that reach and aisle widths are tested without Unity. The ship
// points along z: the front of the cabin is z = 0, the bay is behind it, and
// the calling room (quay or trader) is behind that. Up is y. The rack is on the
// left wall as you face the bay.

namespace Wirenook.SpaceTrucking
{
    /// <summary>Dimensions of the ship and the rooms that call on it.</summary>
    public static class ShipLayout
    {
        // ---- The shell ------------------------------------------------------

        public const float CABIN_END = 3.2f;
        public const float BAY_END = 8.0f;
        public const float ROOM_END = 13.2f;
        public const float HALF_WIDTH = 1.6f;
        public const float ROOM_HALF_WIDTH = 2.4f;
        public const float HEIGHT = 2.5f;
        public const float DOOR_HALF_WIDTH = 0.9f;
        public const float DOOR_HEIGHT = 2.1f;

        // ---- Cargo ------------------------------------------------------------

        public const float CRATE = 0.40f;
        public const float LONG_LENGTH = 1.30f;
        public const float LONG_GIRTH = 0.34f;
        /// <summary>From the middle of a long piece to either handle.</summary>
        public const float HANDLE_REACH = 0.55f;

        // ---- The rack ---------------------------------------------------------

        public const float CELL_PITCH = 0.70f;
        public const float RACK_DEPTH = 0.56f;

        public static float CellX() { return -HALF_WIDTH + RACK_DEPTH * 0.5f; }

        public static float CellY(int cell) { return cell < HaulRules.COLUMNS ? 0.42f : 1.04f; }

        /// <summary>Column 0, the cold one, is at the far end against the outer hull.</summary>
        public static float CellZ(int cell) { return 7.3f - (cell % HaulRules.COLUMNS) * CELL_PITCH; }

        // ---- The quay -----------------------------------------------------------

        public static float DockX(int piece) { return HaulRules.IsLong(piece) ? 2.1f : -2.1f; }

        public static float DockY(int piece)
        {
            if (HaulRules.IsLong(piece)) return HaulRules.KindOf(piece) == HaulRules.SCRAP ? 0.42f : 0.98f;
            return piece % 2 == 0 ? 0.45f : 1.02f;
        }

        public static float DockZ(int piece)
        {
            if (HaulRules.IsLong(piece)) return piece % 2 == 0 ? 9.4f : 11.1f;
            return 9.1f + HaulRules.KindOf(piece) * CELL_PITCH;
        }

        // ---- The trader ---------------------------------------------------------
        // The crew's pan is four low pallets in the middle of the floor, so two
        // people can walk a long piece in from both sides.

        public const float PALLET_HALF_WIDTH = 0.75f;
        public const float PALLET_DEPTH = 0.50f;
        public const float PALLET_TOP = 0.30f;

        public static float TrayY() { return PALLET_TOP + CRATE * 0.5f; }

        public static float TrayZ(int spot) { return 9.3f + spot * 0.6f; }

        public const float COUNTER_FRONT = 12.45f;
        public const float COUNTER_TOP = 0.80f;
        public const float PAN_Z = 12.70f;
        public const float PAN_Y = 1.02f;

        public static float StandX(int prize)
        {
            switch (prize)
            {
                case 0: return -1.75f;
                case 1: return -1.15f;
                case 2: return 1.15f;
                default: return 1.75f;
            }
        }

        public const float BELL_X = 0.60f;
        public const float BELL_Y = 0.98f;

        // ---- The cabin ----------------------------------------------------------

        public const float SHELF_X = 1.42f;
        public const float SHELF_Y = 1.10f;

        public static float ShelfZ(int prize) { return 1.0f + prize * 0.5f; }

        public const float LEVER_X = 0.55f;
        public const float LEVER_Y = 1.00f;
        public const float LEVER_Z = 0.25f;

        /// <summary>The scope is a booth with a slot tall enough for a seated or a standing eye.</summary>
        public const float SCOPE_X = -0.85f;
        public const float SCOPE_BOTTOM = 0.95f;
        public const float SCOPE_TOP = 1.80f;
        public const float SCOPE_DEPTH = 0.55f;
        public const float SCOPE_HALF_WIDTH = 0.42f;

        public const float SPAWN_X = 0.1f;
        public const float SPAWN_Z = 2.3f;

        // ---- Loose cargo ----------------------------------------------------------
        // Anything set down in the bay is nudged into this strip of aisle, so it
        // never ends up inside the rack or outside the hull.

        public const float DECK_MIN_X = -0.55f;
        public const float DECK_MAX_X = 1.25f;
        public const float DECK_MIN_Z = 3.9f;
        public const float DECK_MAX_Z = 7.2f;
    }
}
