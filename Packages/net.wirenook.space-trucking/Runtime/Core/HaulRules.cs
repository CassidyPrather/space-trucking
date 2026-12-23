// The whole game, with no engine in it.
//
// One int[] is one haul. Every function here is a pure static method over that
// array, so the same source runs three ways: under `dotnet test`, in Unity's
// Test Runner, and compiled by UdonSharp inside VRChat. The array is what the
// network carries, so a late joiner needs nothing else.
//
// UdonSharp shapes the style. It has no static fields, structs, generics-backed
// collections, exceptions, or `?.`, so constants are `const int`, tables are
// functions, and refusals are return values. See docs/SLICE.md for the design
// these rules implement.

namespace Wirenook.SpaceTrucking
{
    /// <summary>Rules of one haul: load, fly, barter, shelve the prizes.</summary>
    public static class HaulRules
    {
        // ---- Phases -------------------------------------------------------

        public const int LOADING = 0;
        public const int FLIGHT = 1;
        public const int TRADING = 2;
        public const int DONE = 3;

        // ---- Pieces -------------------------------------------------------
        // 0-11 are goods, two of each kind. 12-15 are the trader's prizes.

        public const int GOODS = 12;
        public const int PRIZES = 4;
        public const int PIECES = 16;
        public const int KINDS = 6;

        public const int RATIONS = 0;
        public const int GAS = 1;
        public const int CRYO = 2;
        public const int SEEDLINGS = 3;
        public const int SCRAP = 4;
        public const int IDOL = 5;

        // ---- Places a piece can be ----------------------------------------

        /// <summary>Bay cells: 0-3 along the floor, 4-7 above them.</summary>
        public const int CELLS = 8;
        public const int COLUMNS = 4;

        /// <summary>First of four spots on the crew's pan of the balance.</summary>
        public const int TRAY = 10;
        public const int TRAY_SPOTS = 4;

        /// <summary>First of four cabin shelves, one cut to fit each prize.</summary>
        public const int SHELF = 20;

        public const int DOCK = 30;
        public const int DECK = 31;
        public const int HELD = 32;
        public const int GONE = 33;
        /// <summary>A prize behind the trader's counter.</summary>
        public const int STAND = 34;
        /// <summary>A prize on the trader's pan, being weighed.</summary>
        public const int PAN = 35;
        /// <summary>A prize paid for and waiting to be carried home.</summary>
        public const int WON = 36;

        // ---- State layout -------------------------------------------------

        public const int S_PHASE = 0;
        public const int S_SEED = 1;
        public const int S_FLIGHT_SECONDS = 2;
        /// <summary>Goes up whenever the phase clock must restart from zero.</summary>
        public const int S_CLOCK = 3;
        public const int S_ARMED = 4;
        public const int S_JOLTS = 5;
        /// <summary>Prize on the trader's pan, 0-3, or -1.</summary>
        public const int S_CHOSEN = 6;
        public const int S_RULES = 7;
        public const int S_EVENT = 8;
        public const int S_EVENT_COUNT = 9;
        public const int S_WANT = 10; // six slots, one per kind
        public const int S_HEADER = 16;

        public const int F_LOC = 0;
        public const int F_HOLD_A = 1;
        public const int F_HOLD_B = 2;
        public const int F_CONDITION = 3;
        /// <summary>Where a held piece came from, and so where it goes back to.</summary>
        public const int F_HOME = 4;
        /// <summary>1 once two different people have held it since it was last set down.</summary>
        public const int F_SHARED = 5;
        public const int FIELDS = 6;

        public const int STATE_LENGTH = S_HEADER + PIECES * FIELDS;

        // ---- Rule switches, so a test can take one away ---------------------

        public const int R_WANTS = 1;
        public const int R_STOWAGE = 2;
        public const int R_LOOSE = 4;
        public const int R_PARTNER = 8;
        public const int R_PRICES = 16;
        public const int ALL_RULES = 31;

        // ---- Things worth a noise -------------------------------------------

        public const int E_NONE = 0;
        public const int E_ARMED = 1;
        public const int E_CANCELLED = 2;
        public const int E_LAUNCHED = 3;
        public const int E_JOLT = 4;
        public const int E_ARRIVED = 5;
        public const int E_DEAL = 6;
        public const int E_REFUSED = 7;
        public const int E_SCRAPED = 8;
        public const int E_CAST_OFF = 9;
        public const int E_NEW_HAUL = 10;

        // ---- Why a piece is not riding safely ------------------------------

        public const int SAFE = 0;
        public const int FAULT_LOOSE = 1;
        public const int FAULT_WARM = 2;
        public const int FAULT_TOPPLING = 3;
        public const int FAULT_FROST = 4;

        // ---- Where the beacon points ----------------------------------------

        public const int HINT_NOTHING = 0;
        public const int HINT_DOCK = 1;
        public const int HINT_LEVER = 2;
        /// <summary>Add the piece number: that piece needs hands.</summary>
        public const int HINT_PIECE = 100;
        public const int HINT_PRIZES = 3;
        public const int HINT_BAY = 4;
        public const int HINT_BELL = 5;

        // ---- Tuning -------------------------------------------------------

        public const int SOUND = 2;
        public const int SCUFFED = 1;
        public const int RUINED = 0;
        public const int COUNTDOWN_SECONDS = 5;
        public const int JOLTS_PER_FLIGHT = 3;

        // ---- What things are ------------------------------------------------

        public static bool IsPrize(int piece)
        {
            return piece >= GOODS;
        }

        /// <summary>Kind of a good. Prizes have none; the answer for one is -1.</summary>
        public static int KindOf(int piece)
        {
            return piece < GOODS ? piece / 2 : -1;
        }

        /// <summary>Long goods have a handle at each end and fill two floor cells.</summary>
        public static bool IsLong(int piece)
        {
            int kind = KindOf(piece);
            return kind == SCRAP || kind == IDOL;
        }

        /// <summary>
        /// Only the column against the hull is cold, one cell of it on the floor.
        /// A second long piece therefore costs you a cold place, and a second cold
        /// core costs you a long piece.
        /// </summary>
        public static bool IsColdCell(int cell)
        {
            return cell % COLUMNS == 0;
        }

        public static int Cost(int[] s, int prize)
        {
            if (!RuleOn(s, R_PRICES)) return 1;
            switch (prize)
            {
                case 0: return 6;
                case 1: return 9;
                case 2: return 12;
                default: return 15;
            }
        }

        // ---- State access ---------------------------------------------------

        public static int Get(int[] s, int piece, int field)
        {
            return s[S_HEADER + piece * FIELDS + field];
        }

        private static void Set(int[] s, int piece, int field, int value)
        {
            s[S_HEADER + piece * FIELDS + field] = value;
        }

        public static int Loc(int[] s, int piece)
        {
            return s[S_HEADER + piece * FIELDS + F_LOC];
        }

        public static bool RuleOn(int[] s, int rule)
        {
            return (s[S_RULES] & rule) != 0;
        }

        public static bool IsHolding(int[] s, int piece, int player)
        {
            return player > 0
                && (Get(s, piece, F_HOLD_A) == player || Get(s, piece, F_HOLD_B) == player);
        }

        /// <summary>Two different people have it off the ground.</summary>
        public static bool IsShared(int[] s, int piece)
        {
            int a = Get(s, piece, F_HOLD_A);
            int b = Get(s, piece, F_HOLD_B);
            return a > 0 && b > 0 && a != b;
        }

        /// <summary>Piece standing in a cell, or -1. A long piece answers for both of its cells.</summary>
        public static int PieceInCell(int[] s, int cell)
        {
            for (int p = 0; p < GOODS; p++)
            {
                int loc = Loc(s, p);
                if (loc >= CELLS) continue;
                if (loc == cell) return p;
                if (IsLong(p) && loc + 1 == cell) return p;
            }
            return -1;
        }

        private static int PieceAt(int[] s, int loc)
        {
            for (int p = 0; p < PIECES; p++)
            {
                if (Loc(s, p) == loc) return p;
            }
            return -1;
        }

        // ---- A new haul -----------------------------------------------------

        /// <summary>
        /// Steps a small generator whose products always fit an int: Udon's
        /// arithmetic is not somewhere to depend on overflow.
        /// </summary>
        private static int Roll(int x)
        {
            return (x * 171 + 11213) % 53125;
        }

        public static int[] NewState(int seed, int flightSeconds, int rules)
        {
            int[] s = new int[STATE_LENGTH];
            s[S_FLIGHT_SECONDS] = flightSeconds;
            s[S_RULES] = rules;
            Deal(s, seed);
            return s;
        }

        /// <summary>Puts every piece at its start and draws what the trader is after.</summary>
        private static void Deal(int[] s, int seed)
        {
            seed = seed % 53125;
            if (seed < 0) seed += 53125;
            s[S_SEED] = seed;
            s[S_PHASE] = LOADING;
            s[S_CLOCK]++;
            s[S_ARMED] = 0;
            s[S_JOLTS] = 0;
            s[S_CHOSEN] = -1;

            for (int p = 0; p < PIECES; p++)
            {
                int start = IsPrize(p) ? STAND : DOCK;
                Set(s, p, F_LOC, start);
                Set(s, p, F_HOLD_A, 0);
                Set(s, p, F_HOLD_B, 0);
                Set(s, p, F_CONDITION, SOUND);
                Set(s, p, F_HOME, start);
                Set(s, p, F_SHARED, 0);
            }

            // Two loved, two liked, one shrugged at, one refused: shuffled.
            for (int k = 0; k < KINDS; k++) s[S_WANT + k] = StartingWant(k);
            int x = Roll(Roll(seed));
            for (int k = KINDS - 1; k > 0; k--)
            {
                x = Roll(x);
                int j = (x / 7) % (k + 1);
                int swap = s[S_WANT + k];
                s[S_WANT + k] = s[S_WANT + j];
                s[S_WANT + j] = swap;
            }
            if (!RuleOn(s, R_WANTS))
            {
                for (int k = 0; k < KINDS; k++) s[S_WANT + k] = 2;
            }
        }

        private static int StartingWant(int slot)
        {
            switch (slot)
            {
                case 0: return 3;
                case 1: return 3;
                case 2: return 2;
                case 3: return 2;
                case 4: return 1;
                default: return 0;
            }
        }

        // ---- Hands ----------------------------------------------------------

        /// <summary>
        /// A player closes a hand on a piece. The first to ask gets it; everyone
        /// else is refused and their hand is opened again. <paramref name="end"/>
        /// picks the handle of a long piece and is ignored otherwise.
        /// </summary>
        public static bool Grab(int[] s, int piece, int end, int player)
        {
            if (player <= 0 || piece < 0 || piece >= PIECES) return false;
            int loc = Loc(s, piece);
            if (loc == GONE || loc == STAND || loc == PAN) return false;
            if (loc == DOCK && s[S_PHASE] != LOADING) return false;

            int field = IsLong(piece) && end == 1 ? F_HOLD_B : F_HOLD_A;
            int holder = Get(s, piece, field);
            if (holder != 0) return holder == player;

            if (loc != HELD)
            {
                Set(s, piece, F_HOME, loc);
                Set(s, piece, F_LOC, HELD);
                Set(s, piece, F_SHARED, 0);
            }
            Set(s, piece, field, player);
            if (IsShared(s, piece)) Set(s, piece, F_SHARED, 1);
            return true;
        }

        /// <summary>Whether a piece may be set down there. Bad stowage is allowed; it just costs you.</summary>
        public static bool CanPlace(int[] s, int piece, int dest)
        {
            if (dest == DECK) return true;
            if (dest == DOCK) return !IsPrize(piece) && s[S_PHASE] == LOADING;
            if (dest >= SHELF && dest < SHELF + PRIZES) return dest - SHELF == piece - GOODS;
            if (IsPrize(piece)) return false;
            if (dest >= TRAY && dest < TRAY + TRAY_SPOTS)
            {
                return s[S_PHASE] == TRADING && PieceAt(s, dest) < 0;
            }
            if (dest < 0 || dest >= CELLS) return false;
            if (PieceInCell(s, dest) >= 0) return false;
            if (!IsLong(piece)) return true;
            return dest < COLUMNS - 1 && PieceInCell(s, dest + 1) < 0;
        }

        /// <summary>
        /// A player opens a hand. Returns where the piece ended up: a place,
        /// HELD if somebody still has the other end, or -1 if it was not theirs.
        /// A place that will not take the piece means the deck.
        /// </summary>
        public static int LetGo(int[] s, int piece, int player, int dest)
        {
            if (piece < 0 || piece >= PIECES || !IsHolding(s, piece, player)) return -1;
            if (!CanPlace(s, piece, dest)) dest = DECK;

            // One end slipping is not a set-down. The other carrier still has it.
            if (IsShared(s, piece) && dest == DECK)
            {
                if (Get(s, piece, F_HOLD_A) == player) Set(s, piece, F_HOLD_A, 0);
                else Set(s, piece, F_HOLD_B, 0);
                return HELD;
            }

            // Carrying a long piece alone means dragging it, and dragging scrapes.
            // It never ruins the piece, so somebody alone still has a haul.
            if (IsLong(piece) && RuleOn(s, R_PARTNER)
                && Get(s, piece, F_SHARED) == 0
                && Get(s, piece, F_CONDITION) == SOUND)
            {
                Set(s, piece, F_CONDITION, SCUFFED);
                Announce(s, E_SCRAPED);
            }
            SetDown(s, piece, dest);
            return dest;
        }

        private static void SetDown(int[] s, int piece, int dest)
        {
            Set(s, piece, F_LOC, dest);
            Set(s, piece, F_HOLD_A, 0);
            Set(s, piece, F_HOLD_B, 0);
            Set(s, piece, F_SHARED, 0);
        }

        /// <summary>
        /// Somebody left the instance. What they held goes back where it came
        /// from, or onto the deck if that place has been taken.
        /// </summary>
        public static bool PlayerLeft(int[] s, int player)
        {
            if (player <= 0) return false;
            bool changed = false;
            for (int p = 0; p < PIECES; p++)
            {
                if (!IsHolding(s, p, player)) continue;
                changed = true;
                if (IsShared(s, p))
                {
                    if (Get(s, p, F_HOLD_A) == player) Set(s, p, F_HOLD_A, 0);
                    else Set(s, p, F_HOLD_B, 0);
                    continue;
                }
                int home = Get(s, p, F_HOME);
                SetDown(s, p, CanPlace(s, p, home) ? home : DECK);
            }
            return changed;
        }

        // ---- Riding safely --------------------------------------------------

        /// <summary>Why this piece will be hurt by the next jolt, or SAFE.</summary>
        public static int Fault(int[] s, int piece)
        {
            if (IsPrize(piece)) return SAFE;
            int loc = Loc(s, piece);
            if (loc == DECK) return FAULT_LOOSE;
            if (loc >= CELLS) return SAFE; // in somebody's arms, or not aboard
            return FaultInCell(s, piece, loc);
        }

        /// <summary>The fault this piece would have in a cell. Drives the lamps while it is carried.</summary>
        public static int FaultInCell(int[] s, int piece, int cell)
        {
            if (!RuleOn(s, R_STOWAGE)) return SAFE;
            int kind = KindOf(piece);
            if (kind == CRYO && !IsColdCell(cell)) return FAULT_WARM;
            if (kind == GAS && cell >= COLUMNS) return FAULT_TOPPLING;
            if (kind == SEEDLINGS && KindBeside(s, piece, cell, CRYO)) return FAULT_FROST;
            return SAFE;
        }

        private static bool KindBeside(int[] s, int piece, int cell, int kind)
        {
            int column = cell % COLUMNS;
            int over = cell < COLUMNS ? cell + COLUMNS : cell - COLUMNS;
            if (KindInCell(s, piece, over, kind)) return true;
            if (column > 0 && KindInCell(s, piece, cell - 1, kind)) return true;
            return column < COLUMNS - 1 && KindInCell(s, piece, cell + 1, kind);
        }

        private static bool KindInCell(int[] s, int except, int cell, int kind)
        {
            int p = PieceInCell(s, cell);
            return p >= 0 && p != except && KindOf(p) == kind;
        }

        // ---- The lever and the clock ----------------------------------------

        /// <summary>
        /// Whether the lever will move. It is stiff with an empty hold, so nobody
        /// starts a flight by curiosity, and while a prize you paid for is still
        /// on the trader's side.
        /// </summary>
        public static bool LeverMoves(int[] s)
        {
            int phase = s[S_PHASE];
            if (s[S_ARMED] == 1) return true;
            if (phase == FLIGHT) return false;
            if (phase == LOADING) return GoodsStowed(s) > 0;
            if (phase == TRADING)
            {
                for (int p = GOODS; p < PIECES; p++)
                {
                    if (Loc(s, p) == WON) return false;
                }
            }
            return true;
        }

        public static int GoodsStowed(int[] s)
        {
            int count = 0;
            for (int p = 0; p < GOODS; p++)
            {
                if (Loc(s, p) < CELLS) count++;
            }
            return count;
        }

        /// <summary>Starts the countdown, or stops one already running.</summary>
        public static bool PullLever(int[] s)
        {
            if (!LeverMoves(s)) return false;
            bool wasArmed = s[S_ARMED] == 1;
            s[S_ARMED] = wasArmed ? 0 : 1;
            s[S_CLOCK]++;
            Announce(s, wasArmed ? E_CANCELLED : E_ARMED);
            return true;
        }

        /// <summary>
        /// Moves time on. <paramref name="seconds"/> counts from the last change
        /// of S_CLOCK. Skipping straight to a late second gives the same haul as
        /// arriving there step by step, so a new owner can pick up mid-flight.
        /// </summary>
        public static bool Tick(int[] s, int seconds)
        {
            if (s[S_ARMED] == 1)
            {
                // Somebody undid the reason it could move. Let it spring back.
                s[S_ARMED] = 0;
                bool stillMoves = LeverMoves(s);
                if (!stillMoves)
                {
                    s[S_CLOCK]++;
                    Announce(s, E_CANCELLED);
                    return true;
                }
                if (seconds < COUNTDOWN_SECONDS)
                {
                    s[S_ARMED] = 1;
                    return false;
                }
                FinishPull(s);
                return true;
            }

            if (s[S_PHASE] != FLIGHT) return false;
            bool changed = false;
            int flight = s[S_FLIGHT_SECONDS];
            while (s[S_JOLTS] < JOLTS_PER_FLIGHT
                && seconds * (JOLTS_PER_FLIGHT + 1) >= flight * (s[S_JOLTS] + 1))
            {
                Jolt(s);
                changed = true;
            }
            if (seconds >= flight)
            {
                HurtTheLoose(s);
                s[S_PHASE] = TRADING;
                s[S_CLOCK]++;
                Announce(s, E_ARRIVED);
                changed = true;
            }
            return changed;
        }

        private static void FinishPull(int[] s)
        {
            if (s[S_PHASE] == LOADING)
            {
                // Whatever is in someone's arms comes along, wherever it began.
                for (int p = 0; p < GOODS; p++)
                {
                    if (Loc(s, p) == HELD && Get(s, p, F_HOME) == DOCK) Set(s, p, F_HOME, DECK);
                }
                s[S_PHASE] = FLIGHT;
                s[S_JOLTS] = 0;
                s[S_CLOCK]++;
                Announce(s, E_LAUNCHED);
            }
            else if (s[S_PHASE] == TRADING)
            {
                // Goods left on the balance stay behind, as a present.
                for (int p = 0; p < GOODS; p++)
                {
                    int loc = Loc(s, p);
                    if (loc >= TRAY && loc < TRAY + TRAY_SPOTS) Set(s, p, F_LOC, GONE);
                }
                if (s[S_CHOSEN] >= 0) Set(s, GOODS + s[S_CHOSEN], F_LOC, STAND);
                s[S_CHOSEN] = -1;
                s[S_PHASE] = DONE;
                s[S_CLOCK]++;
                Announce(s, E_CAST_OFF);
            }
            else
            {
                Deal(s, Roll(s[S_SEED] + 1));
                Announce(s, E_NEW_HAUL);
            }
        }

        /// <summary>Hurts whatever is riding badly, then shakes one good piece out onto the deck.</summary>
        private static void Jolt(int[] s)
        {
            HurtTheLoose(s);
            s[S_JOLTS]++;
            if (RuleOn(s, R_LOOSE))
            {
                int stowed = GoodsStowed(s);
                if (stowed > 0)
                {
                    int x = Roll(Roll(s[S_SEED] + s[S_JOLTS] * 977));
                    int pick = (x / 5) % stowed;
                    for (int p = 0; p < GOODS; p++)
                    {
                        if (Loc(s, p) >= CELLS) continue;
                        if (pick == 0)
                        {
                            Set(s, p, F_HOME, Loc(s, p));
                            Set(s, p, F_LOC, DECK);
                            break;
                        }
                        pick--;
                    }
                }
            }
            Announce(s, E_JOLT);
        }

        private static void HurtTheLoose(int[] s)
        {
            // Read every fault before changing anything, so order cannot matter.
            int[] faults = new int[GOODS];
            for (int p = 0; p < GOODS; p++) faults[p] = Fault(s, p);
            for (int p = 0; p < GOODS; p++)
            {
                int condition = Get(s, p, F_CONDITION);
                if (faults[p] != SAFE && condition > RUINED) Set(s, p, F_CONDITION, condition - 1);
            }
        }

        // ---- The balance ----------------------------------------------------

        /// <summary>What one piece weighs on the trader's balance. Desire, not mass.</summary>
        public static int Worth(int[] s, int piece)
        {
            if (IsPrize(piece)) return 0;
            int worth = s[S_WANT + KindOf(piece)] * Get(s, piece, F_CONDITION);
            // A long piece is worth two and a half ordinary ones: it fills two
            // cells and wants two people.
            return IsLong(piece) ? worth * 5 / 2 : worth;
        }

        public static int Offered(int[] s)
        {
            int total = 0;
            for (int p = 0; p < GOODS; p++)
            {
                int loc = Loc(s, p);
                if (loc >= TRAY && loc < TRAY + TRAY_SPOTS) total += Worth(s, p);
            }
            return total;
        }

        /// <summary>
        /// Lean of the balance: -100 with nothing offered, 0 when fair, and up to
        /// 100 when the crew is giving goods away. Adding goods never lowers it.
        /// </summary>
        public static int Lean(int[] s)
        {
            int chosen = s[S_CHOSEN];
            if (chosen < 0) return 0;
            int cost = Cost(s, chosen);
            int lean = (Offered(s) - cost) * 100 / cost;
            return lean > 100 ? 100 : lean;
        }

        /// <summary>
        /// Points at a prize behind the counter; pointing again puts it back. The
        /// trader's pan holds one thing, so a prize already won must leave first.
        /// </summary>
        public static bool ChoosePrize(int[] s, int prize)
        {
            if (s[S_PHASE] != TRADING || prize < 0 || prize >= PRIZES) return false;
            int loc = Loc(s, GOODS + prize);
            if (loc != STAND && loc != PAN) return false;
            if (PieceAt(s, WON) >= 0) return false;
            int chosen = s[S_CHOSEN];
            if (chosen >= 0) Set(s, GOODS + chosen, F_LOC, STAND);
            if (chosen == prize)
            {
                s[S_CHOSEN] = -1;
                return true;
            }
            Set(s, GOODS + prize, F_LOC, PAN);
            s[S_CHOSEN] = prize;
            return true;
        }

        /// <summary>Offers the deal. Everything on the pan is the trader's now, overpaid or not.</summary>
        public static bool RingBell(int[] s)
        {
            if (s[S_PHASE] != TRADING) return false;
            int chosen = s[S_CHOSEN];
            if (chosen < 0 || Offered(s) < Cost(s, chosen))
            {
                Announce(s, E_REFUSED);
                return false;
            }
            for (int p = 0; p < GOODS; p++)
            {
                int loc = Loc(s, p);
                if (loc >= TRAY && loc < TRAY + TRAY_SPOTS) Set(s, p, F_LOC, GONE);
            }
            Set(s, GOODS + chosen, F_LOC, WON);
            Set(s, GOODS + chosen, F_HOME, WON);
            s[S_CHOSEN] = -1;
            Announce(s, E_DEAL);
            return true;
        }

        /// <summary>Prizes aboard. Not shown as a number anywhere: it is what stands on the shelves.</summary>
        public static int PrizesAboard(int[] s)
        {
            int count = 0;
            for (int p = GOODS; p < PIECES; p++)
            {
                int loc = Loc(s, p);
                if (loc == DECK || loc == HELD || (loc >= SHELF && loc < SHELF + PRIZES)) count++;
            }
            return count;
        }

        // ---- The beacon -----------------------------------------------------

        /// <summary>
        /// The one next thing to do, for somebody who has never seen this before.
        /// Following it blindly finishes a haul but does not play it well.
        /// </summary>
        public static int Hint(int[] s)
        {
            int phase = s[S_PHASE];
            if (s[S_ARMED] == 1) return HINT_NOTHING;

            if (phase == LOADING)
            {
                bool moreToLoad = false;
                for (int p = 0; p < GOODS; p++)
                {
                    int loc = Loc(s, p);
                    if (loc == DECK && HasCell(s, p, false)) return HINT_PIECE + p;
                    if (loc == DOCK && !moreToLoad) moreToLoad = HasCell(s, p, false);
                }
                return moreToLoad ? HINT_DOCK : HINT_LEVER;
            }

            if (phase == FLIGHT)
            {
                for (int p = 0; p < GOODS; p++)
                {
                    if (Get(s, p, F_CONDITION) == RUINED || Fault(s, p) == SAFE) continue;
                    if (HasCell(s, p, true)) return HINT_PIECE + p;
                }
                return HINT_NOTHING;
            }

            if (phase == TRADING)
            {
                int left = 0;
                for (int p = GOODS; p < PIECES; p++)
                {
                    int loc = Loc(s, p);
                    if (loc == WON || loc == DECK) return HINT_PIECE + p;
                    if (loc == STAND || loc == PAN) left++;
                }
                if (left == 0) return HINT_LEVER;
                int chosen = s[S_CHOSEN];
                int goods = WorthAboard(s);
                if (chosen < 0) return goods >= CheapestLeft(s) ? HINT_PRIZES : HINT_LEVER;
                int offered = Offered(s);
                if (offered >= Cost(s, chosen)) return HINT_BELL;
                int least = LeastOnFullTray(s);
                if (least >= 0) return HINT_PIECE + least;
                if (offered + goods >= Cost(s, chosen)) return HINT_BAY;
                return offered + goods >= CheapestLeft(s) ? HINT_PRIZES : HINT_LEVER;
            }

            for (int p = GOODS; p < PIECES; p++)
            {
                if (Loc(s, p) == DECK) return HINT_PIECE + p;
            }
            return HINT_LEVER;
        }

        /// <summary>Whether a free cell will take the piece, and if asked, take it safely.</summary>
        private static bool HasCell(int[] s, int piece, bool safely)
        {
            for (int c = 0; c < CELLS; c++)
            {
                if (!CanPlace(s, piece, c)) continue;
                if (!safely || FaultInCell(s, piece, c) == SAFE) return true;
            }
            return false;
        }

        /// <summary>Total worth of the goods still aboard and not yet on the balance.</summary>
        public static int WorthAboard(int[] s)
        {
            int total = 0;
            for (int p = 0; p < GOODS; p++)
            {
                int loc = Loc(s, p);
                if (loc < CELLS || loc == DECK || loc == HELD) total += Worth(s, p);
            }
            return total;
        }

        /// <summary>The good doing least on the balance, if no spot is left for a better one. Otherwise -1.</summary>
        private static int LeastOnFullTray(int[] s)
        {
            int count = 0;
            int least = -1;
            for (int p = 0; p < GOODS; p++)
            {
                int loc = Loc(s, p);
                if (loc < TRAY || loc >= TRAY + TRAY_SPOTS) continue;
                count++;
                if (least < 0 || Worth(s, p) < Worth(s, least)) least = p;
            }
            return count == TRAY_SPOTS ? least : -1;
        }

        private static int CheapestLeft(int[] s)
        {
            int best = 1000;
            for (int i = 0; i < PRIZES; i++)
            {
                int loc = Loc(s, GOODS + i);
                if ((loc == STAND || loc == PAN) && Cost(s, i) < best) best = Cost(s, i);
            }
            return best;
        }

        private static void Announce(int[] s, int what)
        {
            s[S_EVENT] = what;
            s[S_EVENT_COUNT]++;
        }
    }
}
