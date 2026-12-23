// Whether the rules make decisions that matter, asked of simulated crews.
//
// The margins here are deliberately far from the measured values: a test that
// asserts what its own bot happened to score proves nothing. Each asks one
// question whose wrong answer would mean a rule is decoration.

using System;
using NUnit.Framework;
using R = Wirenook.SpaceTrucking.HaulRules;

namespace Wirenook.SpaceTrucking.Tests
{
    public class HaulPlayTests
    {
        private const int Hauls = 60;

        private static double Mean(int players, Style style, Skill skill = null, int rules = R.ALL_RULES)
        {
            double total = 0;
            for (int i = 0; i < Hauls; i++)
            {
                total += new HaulSim(i * 31 + 5, players, style, skill, 90, rules).Run().Score;
            }
            return total / Hauls;
        }

        // ---- Bad play does clearly worse -----------------------------------------

        [TestCase(1)]
        [TestCase(2)]
        [TestCase(4)]
        public void doing_nothing_or_anything_gets_nothing(int players)
        {
            Assert.AreEqual(0, Mean(players, Style.Idle), 0.001);
            Assert.AreEqual(0, Mean(players, Style.LeverMasher), 0.001);
            Assert.Less(Mean(players, Style.Random), 0.5);
        }

        [TestCase(1)]
        [TestCase(2)]
        [TestCase(4)]
        public void a_stranger_who_follows_the_beacon_gets_through_but_not_far(int players)
        {
            double sum = 0;
            for (int i = 0; i < Hauls; i++)
            {
                HaulSim sim = new HaulSim(i * 31 + 5, players, Style.Follower).Run();
                Assert.IsTrue(sim.Finished, "the beacon lost its follower in haul " + i);
                sum += sim.Score;
            }
            Assert.Greater(sum / Hauls, 1.0);
            Assert.Less(sum / Hauls, Mean(players, Style.Crew) * 0.75);
        }

        [TestCase(1)]
        [TestCase(2)]
        [TestCase(4)]
        public void every_single_bad_habit_costs_a_crew(int players)
        {
            double good = Mean(players, Style.Crew);
            Assert.Less(Mean(players, Style.Crew, new Skill { ReadsScope = false }), good * 0.9, "ignoring the scope");
            Assert.Less(Mean(players, Style.Crew, new Skill { StowsWell = false }), good * 0.9, "stowing anywhere");
            Assert.Less(Mean(players, Style.Crew, new Skill { MindsLoose = false }), good * 0.9, "leaving cargo loose");
            Assert.Less(Mean(players, Style.Crew, new Skill { Weighs = false }), good * 0.9, "ignoring the balance");
        }

        // ---- Each rule is load-bearing ----------------------------------------------

        [Test]
        public void a_second_pair_of_hands_is_worth_having()
        {
            double alone = Mean(1, Style.Crew);
            double together = Mean(2, Style.Crew);
            Assert.Greater(together, alone * 1.05);
            // And it is this rule that does it.
            Assert.AreEqual(together, Mean(1, Style.Crew, null, R.ALL_RULES & ~R.R_PARTNER), 0.15);
            Assert.Less(Mean(2, Style.Crew, new Skill { Helps = false }), together * 0.95);
        }

        [Test]
        public void removing_the_stowage_rules_changes_the_game()
        {
            double with = Mean(2, Style.Crew);
            Assert.Greater(Mean(2, Style.Crew, null, R.ALL_RULES & ~R.R_STOWAGE), with * 1.1);
        }

        [Test]
        public void removing_what_the_trader_wants_makes_the_scope_pointless()
        {
            Skill blind = new Skill { ReadsScope = false };
            int noWants = R.ALL_RULES & ~R.R_WANTS;
            double worth = Mean(2, Style.Crew) - Mean(2, Style.Crew, blind);
            double worthless = Mean(2, Style.Crew, null, noWants) - Mean(2, Style.Crew, blind, noWants);
            Assert.Greater(worth, 0.5);
            Assert.Less(worthless, worth * 0.5);
        }

        [Test]
        public void removing_the_jolts_forgives_an_inattentive_crew()
        {
            Skill careless = new Skill { MindsLoose = false };
            Assert.Greater(
                Mean(2, Style.Crew, careless, R.ALL_RULES & ~R.R_LOOSE),
                Mean(2, Style.Crew, careless) * 1.1);
        }

        [Test]
        public void removing_prices_gives_everything_away()
        {
            Assert.Greater(Mean(2, Style.Crew, null, R.ALL_RULES & ~R.R_PRICES), 3.9);
            Assert.Less(Mean(2, Style.Crew), 3.7);
        }

        // ---- People come and go -------------------------------------------------------

        [Test]
        public void a_crew_survives_anyone_leaving_at_any_time()
        {
            for (int i = 0; i < 200; i++)
            {
                Random rng = new Random(i);
                int players = 2 + i % 3;
                HaulSim sim = new HaulSim(i, players, Style.Crew);
                sim.RunUntil(20 + rng.Next(240));
                if (sim.Finished) continue;
                // Half the time it is the one who owns the state.
                int leaver = i % 2 == 0 ? sim.Owner : sim.Clients[sim.Clients.Count - 1].Id;
                sim.Leave(leaver);
                sim.Run();
                Assert.IsTrue(sim.Finished, "haul " + i + " never ended");
                Assert.GreaterOrEqual(sim.Score, 1, "haul " + i);
            }
        }

        [Test]
        public void a_late_joiner_lands_in_the_same_haul_and_can_take_over()
        {
            for (int i = 0; i < 100; i++)
            {
                HaulSim sim = new HaulSim(i, 1, Style.Crew);
                sim.RunUntil(30 + i * 2);
                if (sim.Finished) continue;
                Client late = sim.Join();
                Assert.AreEqual(sim.Host, late.View);
                sim.RunUntil(sim.Now + 20);
                if (sim.Finished) continue;
                sim.Leave(sim.Owner);
                Assert.AreEqual(late.Id, sim.Owner);
                sim.Run();
                Assert.IsTrue(sim.Finished, "haul " + i + " never ended");
            }
        }

        [Test]
        public void four_people_grabbing_at_random_never_break_anything()
        {
            // The simulator checks its invariants after every single change.
            int refusals = 0;
            for (int i = 0; i < 150; i++)
            {
                HaulSim sim = new HaulSim(i, 4, Style.Random);
                sim.RunUntil(60);
                if (!sim.Finished) sim.Leave(sim.Owner);
                sim.Join();
                sim.Run(400);
                refusals += sim.Refusals;
            }
            Assert.Greater(refusals, 1000, "they were supposed to collide");
        }

        [Test]
        public void there_is_always_a_way_to_finish()
        {
            // Wreck a haul at random, then have one person tidy up and leave.
            const int tidy = 9;
            for (int haul = 0; haul < 300; haul++)
            {
                HaulSim sim = new HaulSim(haul, 3, Style.Random);
                sim.RunUntil(20 + haul);
                int[] s = (int[])sim.Host.Clone();
                foreach (Client c in sim.Clients) R.PlayerLeft(s, c.Id);
                if (s[R.S_ARMED] == 1) R.PullLever(s);

                for (int pulls = 0; pulls < 3 && s[R.S_PHASE] != R.DONE; pulls++)
                {
                    for (int p = 0; p < R.PIECES; p++)
                    {
                        if (R.Loc(s, p) != R.WON) continue;
                        Assert.IsTrue(R.Grab(s, p, 0, tidy));
                        R.LetGo(s, p, tidy, R.SHELF + p - R.GOODS);
                    }
                    if (s[R.S_PHASE] == R.LOADING && R.GoodsStowed(s) == 0)
                    {
                        Assert.IsTrue(R.Grab(s, 0, 0, tidy));
                        R.LetGo(s, 0, tidy, 0);
                    }
                    if (s[R.S_PHASE] != R.FLIGHT)
                    {
                        Assert.IsTrue(R.PullLever(s), "haul " + haul + " is stuck in phase " + s[R.S_PHASE]);
                        R.Tick(s, R.COUNTDOWN_SECONDS);
                    }
                    if (s[R.S_PHASE] == R.FLIGHT) R.Tick(s, s[R.S_FLIGHT_SECONDS]);
                }
                Assert.AreEqual(R.DONE, s[R.S_PHASE], "haul " + haul);
            }
        }

        [Test]
        public void nonsense_from_a_client_changes_nothing_it_should_not()
        {
            Random rng = new Random(1);
            for (int haul = 0; haul < 60; haul++)
            {
                HaulSim sim = new HaulSim(haul, 3, Style.Idle);
                int clock = 0;
                for (int i = 0; i < 400; i++)
                {
                    int before = sim.Host[R.S_CLOCK];
                    int piece = rng.Next(-3, 20);
                    int who = rng.Next(1, 4);
                    switch (rng.Next(6))
                    {
                        case 0: R.Grab(sim.Host, piece, rng.Next(-1, 3), who); break;
                        case 1: R.LetGo(sim.Host, piece, who, rng.Next(-5, 45)); break;
                        case 2: if (rng.Next(5) == 0) R.PullLever(sim.Host); break;
                        case 3: R.ChoosePrize(sim.Host, rng.Next(-2, 6)); break;
                        case 4: R.RingBell(sim.Host); break;
                        default: clock += rng.Next(8); R.Tick(sim.Host, clock); break;
                    }
                    if (sim.Host[R.S_CLOCK] != before) clock = 0;
                    sim.CheckInvariants();
                    R.Hint(sim.Host);
                }
            }
        }
    }
}
