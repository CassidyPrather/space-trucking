// The rules one at a time. Classic asserts only: these run under `dotnet test`
// and in Unity's Test Runner.

using NUnit.Framework;
using R = Wirenook.SpaceTrucking.HaulRules;

namespace Wirenook.SpaceTrucking.Tests
{
    public class HaulRulesTests
    {
        private const int Ann = 1;
        private const int Bo = 2;
        private const int Cas = 3;

        private const int Rations = 0;
        private const int Gas = 2;
        private const int Cryo = 4;
        private const int Seedlings = 6;
        private const int Scrap = 8;
        private const int Scrap2 = 9;

        private static int[] New(int rules = R.ALL_RULES)
        {
            return R.NewState(7, 80, rules);
        }

        private static void Carry(int[] s, int piece, int player, int dest)
        {
            Assert.IsTrue(R.Grab(s, piece, 0, player), "grab " + piece);
            Assert.AreEqual(dest, R.LetGo(s, piece, player, dest), "set down " + piece);
        }

        private static void CarryTogether(int[] s, int piece, int dest)
        {
            Assert.IsTrue(R.Grab(s, piece, 0, Ann));
            Assert.IsTrue(R.Grab(s, piece, 1, Bo));
            Assert.AreEqual(dest, R.LetGo(s, piece, Ann, dest));
        }

        private static void Launch(int[] s)
        {
            Assert.IsTrue(R.PullLever(s));
            Assert.IsTrue(R.Tick(s, R.COUNTDOWN_SECONDS));
            Assert.AreEqual(R.FLIGHT, s[R.S_PHASE]);
        }

        private static void FlyOver(int[] s)
        {
            Launch(s);
            R.Tick(s, s[R.S_FLIGHT_SECONDS]);
            Assert.AreEqual(R.TRADING, s[R.S_PHASE]);
        }

        // ---- Hands ----------------------------------------------------------

        [Test]
        public void two_people_reach_for_one_crate_and_the_first_gets_it()
        {
            int[] s = New();
            Assert.IsTrue(R.Grab(s, Rations, 0, Ann));
            Assert.IsFalse(R.Grab(s, Rations, 0, Bo));
            Assert.IsTrue(R.Grab(s, Rations, 0, Ann), "asking twice is not a mistake");
            Assert.AreEqual(-1, R.LetGo(s, Rations, Bo, 0), "nobody sets down what another holds");
            Assert.AreEqual(R.HELD, R.Loc(s, Rations));
        }

        [Test]
        public void a_long_piece_carried_by_two_arrives_sound()
        {
            int[] s = New();
            CarryTogether(s, Scrap, 0);
            Assert.AreEqual(R.SOUND, R.Get(s, Scrap, R.F_CONDITION));
            Assert.AreEqual(Scrap, R.PieceInCell(s, 0));
            Assert.AreEqual(Scrap, R.PieceInCell(s, 1), "it fills two cells");
        }

        [Test]
        public void a_long_piece_dragged_by_one_is_scraped_but_never_ruined()
        {
            int[] s = New();
            Carry(s, Scrap, Ann, 0);
            Assert.AreEqual(R.SCUFFED, R.Get(s, Scrap, R.F_CONDITION));
            Carry(s, Scrap, Ann, 2);
            Assert.AreEqual(R.SCUFFED, R.Get(s, Scrap, R.F_CONDITION));
        }

        [Test]
        public void one_person_on_both_handles_is_still_one_person()
        {
            int[] s = New();
            Assert.IsTrue(R.Grab(s, Scrap, 0, Ann));
            Assert.IsTrue(R.Grab(s, Scrap, 1, Ann));
            Assert.IsFalse(R.IsShared(s, Scrap));
            R.LetGo(s, Scrap, Ann, 0);
            Assert.AreEqual(R.SCUFFED, R.Get(s, Scrap, R.F_CONDITION));
        }

        [Test]
        public void letting_go_a_moment_apart_is_not_punished()
        {
            int[] s = New();
            R.Grab(s, Scrap, 0, Ann);
            R.Grab(s, Scrap, 1, Bo);
            Assert.AreEqual(R.HELD, R.LetGo(s, Scrap, Ann, R.DECK), "Bo still has it");
            Assert.IsTrue(R.IsHolding(s, Scrap, Bo));
            Assert.AreEqual(R.DECK, R.LetGo(s, Scrap, Bo, R.DECK));
            Assert.AreEqual(R.SOUND, R.Get(s, Scrap, R.F_CONDITION));
        }

        [Test]
        public void either_carrier_can_guide_it_home()
        {
            int[] s = New();
            R.Grab(s, Scrap, 0, Ann);
            R.Grab(s, Scrap, 1, Bo);
            Assert.AreEqual(2, R.LetGo(s, Scrap, Bo, 2));
            Assert.IsFalse(R.IsHolding(s, Scrap, Ann), "Ann's hand is opened for her");
        }

        [Test]
        public void a_taken_cell_means_the_deck()
        {
            int[] s = New();
            CarryTogether(s, Scrap, 0);
            Assert.IsTrue(R.Grab(s, Rations, 0, Ann));
            Assert.AreEqual(R.DECK, R.LetGo(s, Rations, Ann, 1));
            Assert.IsFalse(R.CanPlace(s, Scrap2, 1));
            Assert.IsFalse(R.CanPlace(s, Scrap2, 3), "it would stick out of the end");
            Assert.IsFalse(R.CanPlace(s, Scrap2, 5), "long pieces are floor cargo");
            Assert.IsTrue(R.CanPlace(s, Scrap2, 2));
        }

        // ---- Leaving --------------------------------------------------------

        [Test]
        public void what_a_leaver_held_goes_back_where_it_was()
        {
            int[] s = New();
            Carry(s, Rations, Ann, 5);
            R.Grab(s, Rations, 0, Ann);
            Assert.IsTrue(R.PlayerLeft(s, Ann));
            Assert.AreEqual(5, R.Loc(s, Rations));
        }

        [Test]
        public void or_onto_the_deck_if_someone_took_the_spot()
        {
            int[] s = New();
            Carry(s, Rations, Ann, 5);
            R.Grab(s, Rations, 0, Ann);
            Carry(s, Cryo, Bo, 5);
            R.PlayerLeft(s, Ann);
            Assert.AreEqual(R.DECK, R.Loc(s, Rations));
        }

        [Test]
        public void a_partner_who_vanishes_leaves_you_holding_your_end()
        {
            int[] s = New();
            R.Grab(s, Scrap, 0, Ann);
            R.Grab(s, Scrap, 1, Bo);
            R.PlayerLeft(s, Ann);
            Assert.IsTrue(R.IsHolding(s, Scrap, Bo));
            Assert.AreEqual(2, R.LetGo(s, Scrap, Bo, 2));
            Assert.AreEqual(R.SOUND, R.Get(s, Scrap, R.F_CONDITION));
        }

        // ---- Stowage --------------------------------------------------------

        [Test]
        public void each_fussy_kind_names_its_own_fault()
        {
            int[] s = New();
            Assert.AreEqual(R.SAFE, R.FaultInCell(s, Cryo, 0));
            Assert.AreEqual(R.SAFE, R.FaultInCell(s, Cryo, 4));
            Assert.AreEqual(R.FAULT_WARM, R.FaultInCell(s, Cryo, 3));
            Assert.AreEqual(R.SAFE, R.FaultInCell(s, Gas, 2));
            Assert.AreEqual(R.FAULT_TOPPLING, R.FaultInCell(s, Gas, 6));
            Assert.AreEqual(R.SAFE, R.FaultInCell(s, Seedlings, 1));
            Carry(s, Cryo, Ann, 0);
            Assert.AreEqual(R.FAULT_FROST, R.FaultInCell(s, Seedlings, 1));
            Assert.AreEqual(R.FAULT_FROST, R.FaultInCell(s, Seedlings, 4));
            Assert.AreEqual(R.SAFE, R.FaultInCell(s, Seedlings, 5), "corners do not touch");
            Assert.AreEqual(R.SAFE, R.FaultInCell(s, Rations, 1), "rations mind nothing");
        }

        [Test]
        public void bad_stowage_is_allowed_and_paid_for_at_every_jolt()
        {
            int[] s = New(R.ALL_RULES & ~R.R_LOOSE);
            Carry(s, Gas, Ann, 6);
            Carry(s, Rations, Ann, 0);
            Launch(s);
            R.Tick(s, 20);
            Assert.AreEqual(1, s[R.S_JOLTS]);
            Assert.AreEqual(R.SCUFFED, R.Get(s, Gas, R.F_CONDITION));
            R.Tick(s, 40);
            Assert.AreEqual(R.RUINED, R.Get(s, Gas, R.F_CONDITION));
            Assert.AreEqual(R.SOUND, R.Get(s, Rations, R.F_CONDITION));
        }

        [Test]
        public void a_jolt_shakes_one_piece_loose_and_there_is_time_to_put_it_back()
        {
            int[] s = New();
            Carry(s, Rations, Ann, 0);
            Launch(s);
            R.Tick(s, 20);
            Assert.AreEqual(R.DECK, R.Loc(s, Rations));
            Assert.AreEqual(R.SOUND, R.Get(s, Rations, R.F_CONDITION), "falling is a warning, not a wound");
            Assert.AreEqual(R.HINT_PIECE + Rations, R.Hint(s));
            Carry(s, Rations, Ann, 0);
            R.Tick(s, 40);
            Assert.AreEqual(R.SOUND, R.Get(s, Rations, R.F_CONDITION));
        }

        [Test]
        public void hugging_a_crate_through_a_jolt_keeps_it_safe()
        {
            int[] s = New();
            Carry(s, Rations, Ann, 0);
            Carry(s, Gas, Ann, 6);
            Launch(s);
            R.Grab(s, Gas, 0, Ann);
            R.Tick(s, 20);
            Assert.AreEqual(R.SOUND, R.Get(s, Gas, R.F_CONDITION));
        }

        // ---- Lever and clock --------------------------------------------------

        [Test]
        public void the_lever_is_stiff_until_something_is_stowed()
        {
            int[] s = New();
            Assert.IsFalse(R.PullLever(s));
            Carry(s, Rations, Ann, R.DECK);
            Assert.IsFalse(R.PullLever(s), "on the deck is not stowed");
            Carry(s, Rations, Ann, 0);
            Assert.IsTrue(R.PullLever(s));
        }

        [Test]
        public void a_second_pull_stops_the_countdown()
        {
            int[] s = New();
            Carry(s, Rations, Ann, 0);
            R.PullLever(s);
            Assert.IsFalse(R.Tick(s, R.COUNTDOWN_SECONDS - 1));
            Assert.IsTrue(R.PullLever(s));
            Assert.IsFalse(R.Tick(s, 1000));
            Assert.AreEqual(R.LOADING, s[R.S_PHASE]);
        }

        [Test]
        public void emptying_the_hold_during_the_countdown_calls_it_off()
        {
            int[] s = New();
            Carry(s, Rations, Ann, 0);
            R.PullLever(s);
            R.Grab(s, Rations, 0, Bo);
            Assert.IsTrue(R.Tick(s, 1));
            Assert.AreEqual(0, s[R.S_ARMED]);
            Assert.AreEqual(R.LOADING, s[R.S_PHASE]);
        }

        [Test]
        public void what_you_hold_at_launch_comes_along_and_the_rest_stays()
        {
            int[] s = New();
            Carry(s, Rations, Ann, 0);
            R.Grab(s, Gas, 0, Ann);
            Launch(s);
            Assert.IsFalse(R.Grab(s, Cryo, 0, Bo), "the quay is gone");
            R.PlayerLeft(s, Ann);
            Assert.AreEqual(R.DECK, R.Loc(s, Gas), "and it does not fall back to the quay");
        }

        [Test]
        public void catching_up_in_one_step_equals_living_through_it()
        {
            for (int seed = 0; seed < 200; seed++)
            {
                int[] slow = R.NewState(seed, 80, R.ALL_RULES);
                Carry(slow, Rations, Ann, 1);
                Carry(slow, Gas, Ann, 5);
                Carry(slow, Cryo, Ann, 4);
                Launch(slow);
                int[] fast = (int[])slow.Clone();
                for (int t = 0; t <= 80; t++) R.Tick(slow, t);
                R.Tick(fast, 80);
                Assert.AreEqual(slow, fast);
            }
        }

        // ---- Barter -----------------------------------------------------------

        [Test]
        public void a_fair_offer_buys_the_prize_and_overpaying_is_your_loss()
        {
            int[] s = New(R.ALL_RULES & ~R.R_WANTS & ~R.R_LOOSE);
            Carry(s, Rations, Ann, 0);
            Carry(s, Rations + 1, Ann, 1);
            Carry(s, Seedlings, Ann, 2);
            FlyOver(s);
            Assert.IsFalse(R.RingBell(s), "nothing chosen");
            Assert.IsTrue(R.ChoosePrize(s, 0));
            Carry(s, Rations, Ann, R.TRAY);
            Assert.Less(R.Lean(s), 0);
            Assert.IsFalse(R.RingBell(s), "too little");
            Assert.AreEqual(R.TRAY, R.Loc(s, Rations), "and nothing is taken for asking");
            Carry(s, Rations + 1, Ann, R.TRAY + 1);
            Carry(s, Seedlings, Ann, R.TRAY + 2);
            Assert.Greater(R.Lean(s), 0, "the pan shows you are giving too much");
            Assert.IsTrue(R.RingBell(s));
            Assert.AreEqual(R.WON, R.Loc(s, R.GOODS));
            Assert.AreEqual(R.GONE, R.Loc(s, Seedlings));
        }

        [Test]
        public void a_prize_left_on_the_pan_holds_the_ship()
        {
            int[] s = New(R.ALL_RULES & ~R.R_PRICES & ~R.R_LOOSE & ~R.R_WANTS);
            Carry(s, Rations, Ann, 0);
            FlyOver(s);
            R.ChoosePrize(s, 2);
            Carry(s, Rations, Ann, R.TRAY);
            Assert.IsTrue(R.RingBell(s));
            Assert.IsFalse(R.PullLever(s));
            Assert.IsFalse(R.ChoosePrize(s, 0), "one thing on the pan at a time");
            Assert.AreEqual(R.HINT_PIECE + R.GOODS + 2, R.Hint(s));
            Assert.AreEqual(0, R.PrizesAboard(s), "bought is not aboard");
            R.Grab(s, R.GOODS + 2, 0, Ann);
            Assert.AreEqual(R.DECK, R.LetGo(s, R.GOODS + 2, Ann, R.SHELF), "that shelf is cut for another");
            Carry(s, R.GOODS + 2, Ann, R.SHELF + 2);
            Assert.AreEqual(1, R.PrizesAboard(s));
            Assert.IsTrue(R.PullLever(s));
            R.Tick(s, 5);
            Assert.AreEqual(R.DONE, s[R.S_PHASE]);
        }

        [Test]
        public void more_on_the_pan_never_reads_as_less()
        {
            for (int seed = 0; seed < 100; seed++)
            {
                int[] s = R.NewState(seed, 80, R.ALL_RULES & ~R.R_LOOSE);
                for (int p = 0; p < 4; p++) Carry(s, p, Ann, p);
                FlyOver(s);
                R.ChoosePrize(s, seed % 4);
                int before = R.Lean(s);
                Assert.AreEqual(-100, before);
                for (int p = 0; p < 4; p++)
                {
                    Carry(s, p, Ann, R.TRAY + p);
                    Assert.GreaterOrEqual(R.Lean(s), before);
                    before = R.Lean(s);
                }
            }
        }

        [Test]
        public void every_trader_loves_two_things_and_no_kind_is_always_loved()
        {
            int[] loved = new int[R.KINDS];
            for (int seed = 0; seed < 3000; seed++)
            {
                int[] s = R.NewState(seed, 80, R.ALL_RULES);
                int sum = 0;
                int threes = 0;
                for (int k = 0; k < R.KINDS; k++)
                {
                    sum += s[R.S_WANT + k];
                    if (s[R.S_WANT + k] != 3) continue;
                    threes++;
                    loved[k]++;
                }
                Assert.AreEqual(11, sum);
                Assert.AreEqual(2, threes);
            }
            // A fair shuffle gives 1000 each.
            for (int k = 0; k < R.KINDS; k++) Assert.IsTrue(loved[k] > 850 && loved[k] < 1150, k + ": " + loved[k]);
        }

        [Test]
        public void the_next_haul_starts_clean_and_different()
        {
            int[] s = New(R.ALL_RULES & ~R.R_LOOSE);
            Carry(s, Rations, Ann, 0);
            FlyOver(s);
            R.PullLever(s);
            R.Tick(s, 5);
            int seed = s[R.S_SEED];
            R.PullLever(s);
            R.Tick(s, 5);
            Assert.AreEqual(R.LOADING, s[R.S_PHASE]);
            Assert.AreNotEqual(seed, s[R.S_SEED]);
            for (int p = 0; p < R.GOODS; p++) Assert.AreEqual(R.DOCK, R.Loc(s, p));
        }

        [Test]
        public void a_haul_fits_the_wire_many_times_over()
        {
            // VRChat documents about 11 KB/s out for all Udon scripts together,
            // so a state this size survives being sent a few times a second.
            Assert.Less(R.STATE_LENGTH * 4, 512);
        }
    }
}
