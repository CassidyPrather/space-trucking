// Whether a body fits the ship, seated or standing, before anyone puts on a
// headset. The numbers are building-code reach and clearance for a wheelchair
// user: a stand-in for a seated VR player, and a kind one for everybody else.

using System;
using NUnit.Framework;
using L = Wirenook.SpaceTrucking.ShipLayout;
using R = Wirenook.SpaceTrucking.HaulRules;

namespace Wirenook.SpaceTrucking.Tests
{
    public class ShipLayoutTests
    {
        private const float LowestReach = 0.381f; // 15 in
        private const float HighestReach = 1.219f; // 48 in
        private const float ClearPath = 0.915f; // 36 in
        private const float TurningCircle = 1.525f; // 60 in

        private static void Reachable(string what, float height)
        {
            Assert.IsTrue(height >= LowestReach && height <= HighestReach, what + " is at " + height);
        }

        [Test]
        public void everything_a_hand_goes_to_is_in_seated_reach()
        {
            for (int c = 0; c < R.CELLS; c++) Reachable("cell " + c, L.CellY(c));
            for (int p = 0; p < R.GOODS; p++) Reachable("dock place " + p, L.DockY(p));
            Reachable("tray", L.TrayY());
            Reachable("pan", L.PAN_Y);
            Reachable("bell", L.BELL_Y);
            Reachable("shelf", L.SHELF_Y);
            Reachable("lever", L.LEVER_Y);
        }

        [Test]
        public void the_scope_serves_a_seated_and_a_standing_eye()
        {
            Assert.Less(L.SCOPE_BOTTOM, 1.10f, "seated");
            Assert.Greater(L.SCOPE_TOP, 1.70f, "standing");
        }

        [Test]
        public void two_people_can_pass_and_turn_in_the_bay()
        {
            float aisle = 2 * L.HALF_WIDTH - L.RACK_DEPTH;
            Assert.Greater(aisle, TurningCircle);
            Assert.Greater(aisle, L.LONG_LENGTH + 0.5f, "room to swing a long piece round");
        }

        [Test]
        public void a_long_piece_fits_through_the_door_sideways()
        {
            Assert.Greater(2 * L.DOOR_HALF_WIDTH, L.LONG_LENGTH + 0.3f);
        }

        [Test]
        public void there_is_a_way_all_round_the_pallets()
        {
            Assert.Greater(L.ROOM_HALF_WIDTH - L.PALLET_HALF_WIDTH, TurningCircle, "beside them, with a partner");
            float first = L.TrayZ(0) - L.PALLET_DEPTH * 0.5f;
            float last = L.TrayZ(R.TRAY_SPOTS - 1) + L.PALLET_DEPTH * 0.5f;
            Assert.Greater(first - L.BAY_END, ClearPath, "coming in");
            Assert.Greater(L.COUNTER_FRONT - last, ClearPath, "at the counter");
        }

        [Test]
        public void nothing_starts_inside_anything_else()
        {
            for (int p = 0; p < R.GOODS; p++)
            {
                for (int q = 0; q < p; q++)
                {
                    float halfP = (R.IsLong(p) ? L.LONG_LENGTH : L.CRATE) * 0.5f;
                    float halfQ = (R.IsLong(q) ? L.LONG_LENGTH : L.CRATE) * 0.5f;
                    bool apart = Math.Abs(L.DockX(p) - L.DockX(q)) >= L.CRATE
                        || Math.Abs(L.DockY(p) - L.DockY(q)) >= L.CRATE
                        || Math.Abs(L.DockZ(p) - L.DockZ(q)) >= halfP + halfQ;
                    Assert.IsTrue(apart, p + " and " + q);
                }
                float half = (R.IsLong(p) ? L.LONG_LENGTH : L.CRATE) * 0.5f;
                Assert.IsTrue(L.DockZ(p) - half > L.BAY_END && L.DockZ(p) + half < L.ROOM_END, "off the quay: " + p);
            }
            Assert.Greater(L.CELL_PITCH, L.CRATE);
            Assert.GreaterOrEqual(2 * L.CELL_PITCH, L.LONG_LENGTH);
        }

        [Test]
        public void you_do_not_spawn_inside_the_furniture()
        {
            Assert.Greater(L.SPAWN_Z, L.SCOPE_DEPTH + 0.5f);
            Assert.Less(L.SPAWN_X + 0.3f, L.SHELF_X - 0.2f);
        }
    }
}
