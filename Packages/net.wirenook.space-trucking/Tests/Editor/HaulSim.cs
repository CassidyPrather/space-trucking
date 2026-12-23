// Simulated crews, for asking whether the rules make a game.
//
// The simulator stands in for VRChat: one client owns the state, the others
// send it requests that arrive late, and everyone acts on a stale copy. The
// crews stand in for people. They are crude, so read their scores against each
// other, not as predictions of what a person will do.

using System;
using System.Collections.Generic;
using R = Wirenook.SpaceTrucking.HaulRules;

namespace Wirenook.SpaceTrucking.Tests
{
    public enum Style
    {
        /// <summary>Stands there.</summary>
        Idle,
        /// <summary>Only ever pulls the lever.</summary>
        LeverMasher,
        /// <summary>Does anything at all, at random.</summary>
        Random,
        /// <summary>Knows nothing and goes where the beacon points.</summary>
        Follower,
        /// <summary>Plays to a plan, minus whatever its Skill leaves out.</summary>
        Crew
    }

    /// <summary>What a planning crew bothers to do. Take one away to see what it was worth.</summary>
    public class Skill
    {
        public bool ReadsScope = true;
        public bool StowsWell = true;
        public bool MindsLoose = true;
        public bool Weighs = true;
        public bool Helps = true;
    }

    public class Client
    {
        public int Id;
        public int[] View;
        public double BusyUntil;
        public double Position;
        public int Reaching = -1;
        public double ReachDeadline;
        public double WaitingSince = -1;
    }

    public class HaulSim
    {
        private struct Mail
        {
            public double At;
            public int To; // 0 means whoever owns the state on arrival
            public int From;
            public int What; // 0 grab, 1 let go, 2 lever, 3 prize, 4 bell, 5 snapshot
            public int A, B;
            public int[] State;
        }

        private const double Step = 0.25;
        private const double WalkSpeed = 1.5;
        private const double HandTime = 1.5;

        // Metres from the front of the cabin, matching the grey box.
        private const double AtLever = 0.5;
        private const double AtShelf = 1.5;
        private const double AtBay = 5.0;
        private const double AtRoom = 9.0;

        public int[] Host;
        public int Owner;
        public double Now;
        public int Refusals;
        public int LostToMigration;
        public readonly List<Client> Clients = new List<Client>();

        private readonly Random _rng;
        private readonly Style _style;
        private readonly Skill _skill;
        private readonly List<Mail> _mail = new List<Mail>();
        private double _phaseStart;
        private double _nextTick;
        private int _nextId = 1;
        private int _planFor = -1;
        private readonly int[] _planCell = new int[R.GOODS];
        private int _planPrize = -1;
        private readonly List<int> _planPay = new List<int>();
        /// <summary>Goods the crew has seen do nothing on the balance.</summary>
        private readonly HashSet<int> _junk = new HashSet<int>();

        public HaulSim(int seed, int players, Style style, Skill skill = null,
            int flightSeconds = 90, int rules = R.ALL_RULES)
        {
            _rng = new Random(seed * 7919 + players);
            _style = style;
            _skill = skill ?? new Skill();
            Host = R.NewState(seed, flightSeconds, rules);
            for (int i = 0; i < players; i++) Join();
            Owner = Clients[0].Id;
        }

        public int Score { get { return R.PrizesAboard(Host); } }
        public bool Finished { get { return Host[R.S_PHASE] == R.DONE; } }

        /// <summary>Plays until the crew casts off or the time runs out.</summary>
        public HaulSim Run(double limitSeconds = 1500)
        {
            while (Now < limitSeconds && !Finished) Advance();
            return this;
        }

        public void RunUntil(double time)
        {
            while (Now < time && !Finished) Advance();
        }

        // ---- People coming and going ------------------------------------

        public Client Join()
        {
            Client c = new Client { Id = _nextId++, View = (int[])Host.Clone(), Position = AtShelf };
            Clients.Add(c);
            return c;
        }

        /// <summary>
        /// The player vanishes. If they owned the state, the next client carries
        /// on from its own, possibly stale, copy and any mail in flight is lost.
        /// </summary>
        public void Leave(int id)
        {
            Clients.RemoveAll(c => c.Id == id);
            _mail.RemoveAll(m => m.From == id && m.What != 5);
            if (Owner == id)
            {
                Client heir = Clients[0];
                int hostClock = Host[R.S_CLOCK];
                LostToMigration += _mail.RemoveAll(m => m.To == 0);
                // Sent before the owner dropped, so it may still arrive.
                foreach (Mail m in _mail)
                {
                    if (m.What == 5 && m.To == heir.Id && _rng.Next(2) == 0) heir.View = m.State;
                }
                _mail.RemoveAll(m => m.What == 5);
                Owner = heir.Id;
                Host = (int[])heir.View.Clone();
                if (Host[R.S_CLOCK] != hostClock) _phaseStart = Now;
            }
            R.PlayerLeft(Host, id);
            Changed();
        }

        // ---- The world ---------------------------------------------------

        private void Advance()
        {
            Now += Step;
            for (int i = 0; i < _mail.Count; i++)
            {
                if (_mail[i].At > Now) continue;
                Mail m = _mail[i];
                _mail.RemoveAt(i);
                i--;
                Deliver(m);
            }
            if (Now >= _nextTick)
            {
                _nextTick = Now + 0.5;
                int clock = Host[R.S_CLOCK];
                if (R.Tick(Host, (int)(Now - _phaseStart)))
                {
                    if (Host[R.S_CLOCK] != clock) _phaseStart = Now;
                    Changed();
                }
            }
            for (int i = 0; i < Clients.Count; i++)
            {
                if (Clients[i].BusyUntil <= Now) Act(Clients[i]);
            }
        }

        private void Deliver(Mail m)
        {
            if (m.What == 5)
            {
                Client to = Clients.Find(c => c.Id == m.To);
                if (to != null) to.View = m.State;
                return;
            }
            int clock = Host[R.S_CLOCK];
            bool ok = true;
            if (m.What == 0) ok = R.Grab(Host, m.A, m.B, m.From);
            else if (m.What == 1) ok = R.LetGo(Host, m.A, m.From, m.B) >= 0;
            else if (m.What == 2) ok = R.PullLever(Host);
            else if (m.What == 3) ok = R.ChoosePrize(Host, m.A);
            else if (m.What == 4) ok = R.RingBell(Host);
            if (!ok) Refusals++;
            if (Host[R.S_CLOCK] != clock) _phaseStart = Now;
            Changed();
        }

        private double Latency()
        {
            return 0.1 + _rng.NextDouble() * 0.4;
        }

        private void Changed()
        {
            CheckInvariants();
            foreach (Client c in Clients)
            {
                if (c.Id == Owner) c.View = (int[])Host.Clone();
                else _mail.Add(new Mail { At = Now + Latency(), To = c.Id, What = 5, State = (int[])Host.Clone() });
            }
        }

        private void Send(Client c, double after, int what, int a, int b)
        {
            c.BusyUntil = Now + after + 0.75; // a beat to see what came of it
            _mail.Add(new Mail
            {
                At = Now + after + (c.Id == Owner ? 0 : Latency()),
                From = c.Id,
                What = what,
                A = a,
                B = b
            });
        }

        /// <summary>Things that must hold whatever anybody does.</summary>
        public void CheckInvariants()
        {
            int pans = 0;
            int won = 0;
            for (int p = 0; p < R.PIECES; p++)
            {
                int loc = R.Loc(Host, p);
                int a = R.Get(Host, p, R.F_HOLD_A);
                int b = R.Get(Host, p, R.F_HOLD_B);
                int condition = R.Get(Host, p, R.F_CONDITION);
                Require((loc == R.HELD) == (a > 0 || b > 0), "held and has a holder disagree for piece " + p);
                Require(condition >= R.RUINED && condition <= R.SOUND, "condition out of range for piece " + p);
                Require(b == 0 || R.IsLong(p), "a second hand on a short piece " + p);
                Require(a == 0 || Clients.Exists(c => c.Id == a), "a ghost holds piece " + p);
                Require(b == 0 || Clients.Exists(c => c.Id == b), "a ghost holds piece " + p);
                Require(!R.IsPrize(p) || loc >= R.SHELF, "prize " + p + " stowed as cargo");
                Require(R.IsPrize(p) || (loc != R.STAND && loc != R.PAN && loc != R.WON), "goods behind the counter");
                if (loc == R.PAN) pans++;
                if (loc == R.WON) won++;
                for (int q = 0; q < p; q++)
                {
                    int other = R.Loc(Host, q);
                    if (loc >= R.DOCK || other >= R.DOCK) continue;
                    Require(loc != other, "pieces " + q + " and " + p + " share a place");
                    if (loc < R.CELLS && R.IsLong(p)) Require(other != loc + 1, "piece " + p + " overlaps " + q);
                    if (other < R.CELLS && R.IsLong(q)) Require(loc != other + 1, "piece " + q + " overlaps " + p);
                }
            }
            Require(pans == (Host[R.S_CHOSEN] >= 0 ? 1 : 0), "chosen prize and the pan disagree");
            Require(won <= 1, "two prizes on one pan");
        }

        private static void Require(bool ok, string what)
        {
            if (!ok) throw new InvalidOperationException(what);
        }

        // ---- Bodies --------------------------------------------------------

        private double WalkTo(Client c, double where)
        {
            double time = Math.Abs(c.Position - where) / WalkSpeed;
            c.Position = where;
            return time;
        }

        private static double PlaceOf(int loc)
        {
            if (loc < R.CELLS || loc == R.DECK || loc == R.HELD) return AtBay;
            if (loc >= R.SHELF && loc < R.SHELF + R.PRIZES) return AtShelf;
            return AtRoom;
        }

        private void Reach(Client c, int piece, int end)
        {
            c.Reaching = piece;
            c.ReachDeadline = Now + 30;
            Send(c, WalkTo(c, PlaceOf(R.Loc(c.View, piece))) + HandTime, 0, piece, end);
        }

        private void PutDown(Client c, int piece, int dest)
        {
            // Hauling something long is slower, and slower still alone.
            double drag = !R.IsLong(piece) ? 1 : R.IsShared(c.View, piece) ? 1.3 : 2.5;
            Send(c, WalkTo(c, PlaceOf(dest)) * drag + HandTime * drag, 1, piece, dest);
        }

        private void Rest(Client c, double seconds)
        {
            c.BusyUntil = Now + seconds;
        }

        private static int HeldBy(int[] s, int player)
        {
            for (int p = 0; p < R.PIECES; p++)
            {
                if (R.IsHolding(s, p, player)) return p;
            }
            return -1;
        }

        // ---- Minds -----------------------------------------------------------

        private void Act(Client c)
        {
            if (_style == Style.Idle) { Rest(c, 5); return; }
            if (_style == Style.LeverMasher)
            {
                if (c.View[R.S_ARMED] == 0) Send(c, 1, 2, 0, 0);
                else Rest(c, 1);
                return;
            }
            if (_style == Style.Random) { ActRandom(c); return; }

            int held = HeldBy(c.View, c.Id);
            if (held >= 0) { c.Reaching = -1; CarryOn(c, held); return; }
            c.WaitingSince = -1;
            c.Reaching = -1;
            if (_style == Style.Follower) ActFollower(c);
            else ActCrew(c);
        }

        private void ActRandom(Client c)
        {
            int held = HeldBy(c.View, c.Id);
            if (held >= 0 && _rng.Next(10) < 8)
            {
                int pick = _rng.Next(R.CELLS + R.TRAY_SPOTS + R.PRIZES + 2);
                int dest = pick < R.CELLS ? pick
                    : pick < R.CELLS + R.TRAY_SPOTS ? R.TRAY + pick - R.CELLS
                    : pick < R.CELLS + R.TRAY_SPOTS + R.PRIZES ? R.SHELF + pick - R.CELLS - R.TRAY_SPOTS
                    : pick == R.CELLS + R.TRAY_SPOTS + R.PRIZES ? R.DECK : R.DOCK;
                PutDown(c, held, dest);
                return;
            }
            int what = _rng.Next(20);
            if (what < 14) Reach(c, _rng.Next(R.PIECES), _rng.Next(2));
            else if (what < 16) Send(c, WalkTo(c, AtRoom) + 1, 3, _rng.Next(R.PRIZES), 0);
            else if (what < 19) Send(c, WalkTo(c, AtRoom) + 1, 4, 0, 0);
            else Send(c, WalkTo(c, AtLever) + 1, 2, 0, 0);
        }

        /// <summary>Hands are full. Wait for a partner if one is worth waiting for, then put it somewhere.</summary>
        private void CarryOn(Client c, int piece)
        {
            int[] s = c.View;
            if (R.IsLong(piece) && R.IsShared(s, piece))
            {
                // One of the two leads. The other walks along.
                if (R.Get(s, piece, R.F_HOLD_A) != c.Id) { Rest(c, 0.5); return; }
            }
            else if (R.IsLong(piece) && WantsPartner())
            {
                if (c.WaitingSince < 0) c.WaitingSince = Now;
                if (Now - c.WaitingSince < 25) { Rest(c, 0.5); return; }
            }
            c.WaitingSince = -1;
            PutDown(c, piece, Destination(c, piece));
        }

        private bool WantsPartner()
        {
            return Clients.Count > 1 && _skill.Helps && _style != Style.Follower;
        }

        private int Destination(Client c, int piece)
        {
            int[] s = c.View;
            if (R.IsPrize(piece)) return R.SHELF + piece - R.GOODS;
            if (s[R.S_PHASE] == R.TRADING)
            {
                int from = R.Get(s, piece, R.F_HOME);
                if (from >= R.TRAY && from < R.TRAY + R.TRAY_SPOTS) { _junk.Add(piece); return R.DECK; }
                for (int i = 0; i < R.TRAY_SPOTS; i++)
                {
                    if (R.CanPlace(s, piece, R.TRAY + i) && s[R.S_CHOSEN] >= 0) return R.TRAY + i;
                }
                return R.DECK;
            }
            if (_style == Style.Crew && s[R.S_PHASE] == R.LOADING)
            {
                return R.CanPlace(s, piece, _planCell[piece]) ? _planCell[piece] : R.DOCK;
            }
            bool careful = _skill.StowsWell && !(_style == Style.Follower && s[R.S_PHASE] == R.LOADING);
            int home = R.Get(s, piece, R.F_HOME);
            if (home < R.CELLS && R.CanPlace(s, piece, home)
                && (!careful || R.FaultInCell(s, piece, home) == R.SAFE)) return home;
            int start = _rng.Next(R.CELLS);
            int any = -1;
            for (int i = 0; i < R.CELLS; i++)
            {
                int cell = (start + i) % R.CELLS;
                if (!R.CanPlace(s, piece, cell)) continue;
                any = cell;
                if (!careful || R.FaultInCell(s, piece, cell) == R.SAFE) return cell;
            }
            if (any >= 0) return any;
            return s[R.S_PHASE] == R.LOADING ? R.DOCK : R.DECK;
        }

        private void ActFollower(Client c)
        {
            int[] s = c.View;
            int hint = R.Hint(s);
            if (hint == R.HINT_NOTHING) { Rest(c, 1); return; }
            if (hint >= R.HINT_PIECE) { TryReach(c, hint - R.HINT_PIECE, 0); return; }
            if (hint == R.HINT_LEVER)
            {
                if (c.Id == Clients[0].Id) Send(c, WalkTo(c, AtLever) + 1, 2, 0, 0);
                else Rest(c, 2);
                return;
            }
            if (hint == R.HINT_PRIZES)
            {
                int best = -1;
                for (int i = 0; i < R.PRIZES; i++)
                {
                    int loc = R.Loc(s, R.GOODS + i);
                    if (loc == R.STAND && best < 0) best = i;
                }
                if (best >= 0 && c.Id == Clients[0].Id) Send(c, WalkTo(c, AtRoom) + 2, 3, best, 0);
                else Rest(c, 2);
                return;
            }
            if (hint == R.HINT_BELL)
            {
                if (c.Id == Clients[0].Id) Send(c, WalkTo(c, AtRoom) + 1, 4, 0, 0);
                else Rest(c, 2);
                return;
            }
            int from = hint == R.HINT_DOCK ? R.DOCK : 0;
            int start = _rng.Next(R.GOODS);
            for (int i = 0; i < R.GOODS; i++)
            {
                int p = (start + i) % R.GOODS;
                int loc = R.Loc(s, p);
                if (from == R.DOCK ? loc != R.DOCK : loc >= R.CELLS && loc != R.DECK) continue;
                if (_junk.Contains(p)) continue;
                if (from == R.DOCK && Destination(c, p) == R.DOCK) continue;
                TryReach(c, p, 0);
                return;
            }
            _junk.Clear(); // nothing left to try, so give everything another look
            Rest(c, 1);
        }

        private static bool TrayFull(int[] s)
        {
            int count = 0;
            for (int p = 0; p < R.GOODS; p++)
            {
                if (OnTray(s, p)) count++;
            }
            return count == R.TRAY_SPOTS;
        }

        private static bool OnTray(int[] s, int p)
        {
            return R.Loc(s, p) >= R.TRAY && R.Loc(s, p) < R.TRAY + R.TRAY_SPOTS;
        }

        private static int OnTray(int[] s)
        {
            int best = -1;
            for (int p = 0; p < R.GOODS; p++)
            {
                if (OnTray(s, p) && (best < 0 || R.Worth(s, p) < R.Worth(s, best))) best = p;
            }
            return best;
        }

        private bool TryReach(Client c, int piece, int end)
        {
            if (Claimed(c, piece)) { Rest(c, 1); return false; }
            Reach(c, piece, end);
            return true;
        }

        /// <summary>People say "I've got that one". Most of the time.</summary>
        private bool Claimed(Client c, int piece)
        {
            if (_rng.Next(20) == 0) return false;
            foreach (Client other in Clients)
            {
                if (other != c && other.Reaching == piece && other.ReachDeadline > Now) return true;
            }
            return R.Loc(c.View, piece) == R.HELD;
        }

        private void ActCrew(Client c)
        {
            int[] s = c.View;
            if (s[R.S_ARMED] == 1) { Rest(c, 1); return; }

            // Somebody is standing there holding one end of something.
            if (_skill.Helps)
            {
                for (int p = 0; p < R.GOODS; p++)
                {
                    if (!R.IsLong(p) || R.Loc(s, p) != R.HELD || R.IsShared(s, p)) continue;
                    bool taken = false;
                    foreach (Client other in Clients)
                    {
                        if (other != c && other.Reaching == p && other.ReachDeadline > Now) taken = true;
                    }
                    if (taken) continue;
                    int end = R.Get(s, p, R.F_HOLD_A) == 0 ? 0 : 1;
                    c.Position = AtBay; // near enough: they meet in the middle
                    Reach(c, p, end);
                    return;
                }
            }

            int phase = s[R.S_PHASE];
            if (phase == R.LOADING) ActLoading(c, s);
            else if (phase == R.FLIGHT) ActFlying(c, s);
            else ActTrading(c, s);
        }

        private void ActLoading(Client c, int[] s)
        {
            if (_planFor != s[R.S_CLOCK] / 1000 + s[R.S_SEED])
            {
                _planFor = s[R.S_CLOCK] / 1000 + s[R.S_SEED];
                PlanLoad(s);
                Rest(c, WalkTo(c, AtLever) + 15); // look in the scope, tell everyone
                return;
            }
            bool done = true;
            for (int p = R.GOODS - 1; p >= 0; p--)
            {
                if (_planCell[p] < 0 || R.Loc(s, p) == _planCell[p]) continue;
                done = false;
                if (R.Loc(s, p) == R.HELD || !R.CanPlace(s, p, _planCell[p]) || Claimed(c, p)) continue;
                Reach(c, p, 0);
                return;
            }
            if (done && c.Id == Clients[0].Id) Send(c, WalkTo(c, AtLever) + 1, 2, 0, 0);
            else Rest(c, 1);
        }

        private void ActFlying(Client c, int[] s)
        {
            if (_skill.MindsLoose)
            {
                for (int p = 0; p < R.GOODS; p++)
                {
                    if (R.Get(s, p, R.F_CONDITION) == R.RUINED || R.Fault(s, p) == R.SAFE) continue;
                    if (R.Loc(s, p) != R.DECK && (!_skill.StowsWell || !SafeCellFor(s, p))) continue;
                    if (Claimed(c, p)) continue;
                    Reach(c, p, 0);
                    return;
                }
            }
            Rest(c, 2);
        }

        private static bool SafeCellFor(int[] s, int piece)
        {
            for (int cell = 0; cell < R.CELLS; cell++)
            {
                if (R.CanPlace(s, piece, cell) && R.FaultInCell(s, piece, cell) == R.SAFE) return true;
            }
            return false;
        }

        private void ActTrading(Client c, int[] s)
        {
            bool lead = c.Id == Clients[0].Id;
            for (int p = R.GOODS; p < R.PIECES; p++)
            {
                if (R.Loc(s, p) != R.WON && R.Loc(s, p) != R.DECK) continue;
                if (Claimed(c, p)) { Rest(c, 1); return; }
                Reach(c, p, 0);
                return;
            }

            int chosen = s[R.S_CHOSEN];
            if (chosen < 0)
            {
                if (!lead) { Rest(c, 1); return; }
                PlanDeal(s);
                if (_planPrize >= 0) Send(c, WalkTo(c, AtRoom) + 4, 3, _planPrize, 0);
                else Send(c, WalkTo(c, AtLever) + 1, 2, 0, 0);
                return;
            }

            bool fair = R.Offered(s) >= R.Cost(s, chosen);
            if (fair && (_skill.Weighs || TrayFull(s) || NextPayment(c, s) < 0))
            {
                if (lead) Send(c, WalkTo(c, AtRoom) + 1, 4, 0, 0);
                else Rest(c, 1);
                return;
            }
            int next = TrayFull(s) ? OnTray(s) : NextPayment(c, s);
            if (next >= 0) { TryReach(c, next, 0); return; }
            if (lead && !AnyoneBusyWithGoods(c, s))
            {
                // Out of goods for this one. Put it back; give up if it was the cheapest left.
                PlanDeal(s);
                if (_planPrize < 0 || _planPrize == chosen) Send(c, WalkTo(c, AtLever) + 1, 2, 0, 0);
                else Send(c, WalkTo(c, AtRoom) + 2, 3, _planPrize, 0);
                return;
            }
            Rest(c, 1);
        }

        private bool AnyoneBusyWithGoods(Client c, int[] s)
        {
            for (int p = 0; p < R.GOODS; p++)
            {
                if (R.Loc(s, p) == R.HELD) return true;
            }
            return Clients.Exists(o => o != c && o.Reaching >= 0 && o.ReachDeadline > Now);
        }

        /// <summary>What to put on the pan next: the plan's goods, then anything else if the plan fell short.</summary>
        private int NextPayment(Client c, int[] s)
        {
            int planned = _skill.Weighs ? NextPayment(c, s, true) : -1;
            if (planned >= 0 || AnyoneBusyWithGoods(c, s)) return planned;
            return NextPayment(c, s, false);
        }

        private int NextPayment(Client c, int[] s, bool fromPlan)
        {
            int start = _rng.Next(R.GOODS);
            for (int i = 0; i < R.GOODS; i++)
            {
                int p = (start + i) % R.GOODS;
                int loc = R.Loc(s, p);
                if (loc >= R.CELLS && loc != R.DECK) continue;
                if (fromPlan ? !_planPay.Contains(p) : _junk.Contains(p)) continue;
                if (Claimed(c, p)) continue;
                return p;
            }
            return -1;
        }

        // ---- Plans ----------------------------------------------------------

        /// <summary>Tries a few dozen ways to fill the bay and keeps the best, as a crew talking it over might.</summary>
        private void PlanLoad(int[] s)
        {
            double best = -1;
            int[] trial = (int[])s.Clone();
            int[] cells = new int[R.GOODS];
            for (int attempt = 0; attempt < 120; attempt++)
            {
                for (int p = 0; p < R.GOODS; p++)
                {
                    trial[R.S_HEADER + p * R.FIELDS + R.F_LOC] = R.DOCK;
                    cells[p] = -1;
                }
                List<int> order = new List<int>();
                for (int p = 0; p < R.GOODS; p++) order.Add(p);
                double[] keys = new double[R.GOODS];
                for (int p = 0; p < R.GOODS; p++) keys[p] = -(Guess(s, p) + _rng.NextDouble() * 8);
                order.Sort((x, y) => keys[x].CompareTo(keys[y]));

                double total = 0;
                foreach (int p in order)
                {
                    if (Guess(s, p) <= 0) continue;
                    int start = _rng.Next(R.CELLS);
                    for (int i = 0; i < R.CELLS; i++)
                    {
                        int cell = (start + i) % R.CELLS;
                        if (!R.CanPlace(trial, p, cell)) continue;
                        trial[R.S_HEADER + p * R.FIELDS + R.F_LOC] = cell;
                        if (_skill.StowsWell && !AllSafe(trial))
                        {
                            trial[R.S_HEADER + p * R.FIELDS + R.F_LOC] = R.DOCK;
                            continue;
                        }
                        cells[p] = cell;
                        total += Guess(s, p);
                        break;
                    }
                }
                if (total <= best) continue;
                best = total;
                Array.Copy(cells, _planCell, R.GOODS);
            }
        }

        private static bool AllSafe(int[] s)
        {
            for (int p = 0; p < R.GOODS; p++)
            {
                if (R.Loc(s, p) < R.CELLS && R.Fault(s, p) != R.SAFE) return false;
            }
            return true;
        }

        private double Guess(int[] s, int piece)
        {
            double want = _skill.ReadsScope ? s[R.S_WANT + R.KindOf(piece)] : 2;
            if (!R.IsLong(piece)) return want * 2;
            bool scraped = (Clients.Count < 2 || !_skill.Helps) && R.RuleOn(s, R.R_PARTNER);
            return want * (scraped ? 2.5 : 5);
        }

        /// <summary>What the crew thinks a piece will weigh. Without the scope, everything is middling.</summary>
        private int Believed(int[] s, int piece)
        {
            if (_skill.ReadsScope) return R.Worth(s, piece);
            int worth = 2 * R.Get(s, piece, R.F_CONDITION);
            return R.IsLong(piece) ? worth * 5 / 2 : worth;
        }

        /// <summary>Picks the next prize and what to pay for it with, looking ahead to the ones after.</summary>
        private void PlanDeal(int[] s)
        {
            _planPrize = -1;
            _planPay.Clear();
            List<int> goods = new List<int>();
            for (int p = 0; p < R.GOODS; p++)
            {
                int loc = R.Loc(s, p);
                if ((loc < R.CELLS || loc == R.DECK || OnTray(s, p)) && Believed(s, p) > 0) goods.Add(p);
            }
            List<int> prizes = new List<int>();
            for (int i = 0; i < R.PRIZES; i++)
            {
                int loc = R.Loc(s, R.GOODS + i);
                if (loc == R.STAND || loc == R.PAN) prizes.Add(i);
            }
            int total = 0;
            foreach (int p in goods) total += Believed(s, p);

            if (!_skill.Weighs)
            {
                foreach (int i in prizes)
                {
                    if (R.Cost(s, i) <= total) { _planPrize = i; return; }
                }
                return;
            }

            // Exact: which prizes can be paid for at once, and by which goods.
            int masks = 1 << goods.Count;
            int[] sum = new int[masks];
            for (int m = 1; m < masks; m++)
            {
                int low = 0;
                while ((m & (1 << low)) == 0) low++;
                sum[m] = sum[m & (m - 1)] + Believed(s, goods[low]);
            }
            int bestCount = 0;
            int bestPay = 0;
            for (int set = 1; set < 1 << prizes.Count; set++)
            {
                int count = 0;
                for (int i = 0; i < prizes.Count; i++) count += (set >> i) & 1;
                if (count <= bestCount) continue;
                int first = 0;
                while ((set & (1 << first)) == 0) first++;
                int pay = PayFor(s, prizes, set, goods.Count, masks - 1, sum);
                if (pay == 0) continue;
                bestCount = count;
                bestPay = pay;
                _planPrize = prizes[first];
            }
            for (int i = 0; i < goods.Count; i++)
            {
                if ((bestPay & (1 << i)) != 0) _planPay.Add(goods[i]);
            }
        }

        /// <summary>Goods to pay for the first prize of the set so the rest can still be paid, or 0.</summary>
        private static int PayFor(int[] s, List<int> prizes, int set, int goods, int free, int[] sum)
        {
            int first = 0;
            while ((set & (1 << first)) == 0) first++;
            int rest = set & (set - 1);
            int cost = R.Cost(s, prizes[first]);
            for (int pay = free; pay > 0; pay = (pay - 1) & free)
            {
                if (sum[pay] < cost) continue;
                int count = 0;
                for (int i = 0; i < goods; i++) count += (pay >> i) & 1;
                if (count > R.TRAY_SPOTS) continue;
                if (rest == 0 || PayFor(s, prizes, rest, goods, free & ~pay, sum) != 0) return pay;
            }
            return 0;
        }
    }
}
