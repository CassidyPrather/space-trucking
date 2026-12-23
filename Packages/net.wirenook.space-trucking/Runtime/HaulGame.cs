// Compiled and played alone in ClientSim with SDK 3.10.7. Not yet tried with two
// real players; see docs/PLAYTEST.md.
//
// The one networked object. Whoever owns it owns the haul: other clients send
// it requests, it asks HaulRules, and the resulting array goes back out by
// manual sync. Nothing here decides anything about the game.

using UdonSharp;
using UnityEngine;
using VRC.SDK3.UdonNetworkCalling;
using VRC.SDKBase;
using VRC.Udon.Common.Interfaces;

namespace Wirenook.SpaceTrucking
{
    [UdonBehaviourSyncMode(BehaviourSyncMode.Manual)]
    public class HaulGame : UdonSharpBehaviour
    {
        [Tooltip("How long the flight takes. The real game wants 300 to 1800; the slice uses 90.")]
        public int flightSeconds = 90;

        [Tooltip("Testing alone: an invisible partner takes the other end of anything long.")]
        public bool practicePartner;

        [Header("Filled in by the scene builder")]
        public HaulView view;
        public Transform doorway;
        public Transform[] cells;
        public Transform[] tray;
        public Transform[] shelves;
        public Transform[] dock;
        public Transform[] stands;
        public Transform pan;

        // An uninitialised synced array stops the whole behaviour from syncing.
        [UdonSynced] private int[] _state = new int[0];
        [UdonSynced] private double _clockStart;

        private const int PRACTICE_PARTNER = 1000000;
        private const float SNAP_BY_HAND = 0.55f;
        private const float SNAP_BY_GAZE = 0.45f;
        private const float GAZE_REACH = 3f;

        private int _ticks;

        private void Start()
        {
            SendCustomEventDelayedSeconds(nameof(_Tick), 0.5f);
        }

        // ---- What everyone may ask -----------------------------------------

        public void _Grab(int piece, int end)
        {
            SendCustomNetworkEvent(NetworkEventTarget.Owner, nameof(AskGrab), piece, end, _Me());
        }

        public void _LetGo(int piece, int dest)
        {
            SendCustomNetworkEvent(NetworkEventTarget.Owner, nameof(AskLetGo), piece, dest, _Me());
        }

        /// <summary>A button was pressed: 0 the lever, 1 the bell, 2 a prize.</summary>
        public void _Press(int action, int argument)
        {
            SendCustomNetworkEvent(NetworkEventTarget.Owner, nameof(AskPress), action, argument);
        }

        [NetworkCallable(20)]
        public void AskGrab(int piece, int end, int player)
        {
            if (!_Deciding()) return;
            int clock = _state[HaulRules.S_CLOCK];
            if (!HaulRules.Grab(_state, piece, end, player)) return;
            if (practicePartner && HaulRules.IsLong(piece))
            {
                HaulRules.Grab(_state, piece, 1 - end, PRACTICE_PARTNER);
            }
            _Publish(clock);
        }

        [NetworkCallable(20)]
        public void AskLetGo(int piece, int dest, int player)
        {
            if (!_Deciding()) return;
            int clock = _state[HaulRules.S_CLOCK];
            int landed = HaulRules.LetGo(_state, piece, player, dest);
            if (landed < 0) return;
            if (landed == HaulRules.HELD) HaulRules.LetGo(_state, piece, PRACTICE_PARTNER, dest);
            _Publish(clock);
        }

        [NetworkCallable(10)]
        public void AskPress(int action, int argument)
        {
            if (!_Deciding()) return;
            int clock = _state[HaulRules.S_CLOCK];
            if (action == 0) HaulRules.PullLever(_state);
            else if (action == 1) HaulRules.RingBell(_state);
            else if (action == 2) HaulRules.ChoosePrize(_state, argument);
            _Publish(clock); // even a refused bell is worth hearing
        }

        // ---- What the owner does ---------------------------------------------

        /// <summary>
        /// Runs on every client and acts on one, so the haul carries on when its
        /// owner leaves and somebody else inherits it.
        /// </summary>
        public void _Tick()
        {
            SendCustomEventDelayedSeconds(nameof(_Tick), 0.5f);
            _ticks++;
            if (!Networking.IsOwner(gameObject)) return;

            if (!_Loaded())
            {
                // Give the network a moment to say there is already a haul.
                if (_ticks < 4 || !Networking.IsNetworkSettled) return;
                _state = HaulRules.NewState(Random.Range(0, 53125), flightSeconds, HaulRules.ALL_RULES);
                _Publish(-1);
                return;
            }

            // Somebody still loading in can miss a send, so say it again now and then.
            if (_ticks % 20 == 0) RequestSerialization();

            int clock = _state[HaulRules.S_CLOCK];
            bool changed = _ReleaseGhosts();
            if (HaulRules.Tick(_state, _Elapsed())) changed = true;
            if (changed) _Publish(clock);
        }

        /// <summary>Frees whatever is held by players who are no longer here.</summary>
        private bool _ReleaseGhosts()
        {
            bool changed = false;
            for (int p = 0; p < HaulRules.PIECES; p++)
            {
                if (_IsGhost(HaulRules.Get(_state, p, HaulRules.F_HOLD_A)))
                {
                    changed = HaulRules.PlayerLeft(_state, HaulRules.Get(_state, p, HaulRules.F_HOLD_A)) || changed;
                }
                if (_IsGhost(HaulRules.Get(_state, p, HaulRules.F_HOLD_B)))
                {
                    changed = HaulRules.PlayerLeft(_state, HaulRules.Get(_state, p, HaulRules.F_HOLD_B)) || changed;
                }
            }
            return changed;
        }

        private bool _IsGhost(int player)
        {
            if (player == 0 || player == PRACTICE_PARTNER) return false;
            return !Utilities.IsValid(VRCPlayerApi.GetPlayerById(player));
        }

        private void _Publish(int clockBefore)
        {
            if (_state[HaulRules.S_CLOCK] != clockBefore)
            {
                _clockStart = Networking.GetServerTimeInSeconds();
            }
            RequestSerialization();
            view._Show(_state);
        }

        public override void OnDeserialization()
        {
            if (_Loaded()) view._Show(_state);
        }

        // ---- What everyone may know --------------------------------------------

        public bool _Loaded()
        {
            return _state != null && _state.Length == HaulRules.STATE_LENGTH;
        }

        public int[] _State()
        {
            return _state;
        }

        /// <summary>Seconds since the phase clock last restarted.</summary>
        public int _Elapsed()
        {
            return Mathf.Max(0, Mathf.FloorToInt(_ElapsedExactly()));
        }

        public float _ElapsedExactly()
        {
            return (float)Networking.CalculateServerDeltaTime(Networking.GetServerTimeInSeconds(), _clockStart);
        }

        public int _Me()
        {
            VRCPlayerApi me = Networking.LocalPlayer;
            return Utilities.IsValid(me) ? me.playerId : 0;
        }

        private bool _Deciding()
        {
            return Networking.IsOwner(gameObject) && _Loaded();
        }

        // ---- Places ---------------------------------------------------------------

        /// <summary>Where a piece belongs when it is somewhere definite. Null for the deck or a hand.</summary>
        public Transform _Anchor(int piece, int loc)
        {
            if (loc < HaulRules.CELLS) return cells[loc];
            if (loc >= HaulRules.TRAY && loc < HaulRules.TRAY + HaulRules.TRAY_SPOTS) return tray[loc - HaulRules.TRAY];
            if (loc >= HaulRules.SHELF && loc < HaulRules.SHELF + HaulRules.PRIZES) return shelves[loc - HaulRules.SHELF];
            if (loc == HaulRules.DOCK && piece < HaulRules.GOODS) return dock[piece];
            if (loc == HaulRules.STAND && piece >= HaulRules.GOODS) return stands[piece - HaulRules.GOODS];
            if (loc == HaulRules.PAN || loc == HaulRules.WON) return pan;
            return null;
        }

        /// <summary>Middle of the piece when it rests there. A long piece spans its cell and the next.</summary>
        public Vector3 _Centre(int piece, int loc)
        {
            Transform anchor = _Anchor(piece, loc);
            if (anchor == null) return transform.position;
            if (loc < HaulRules.CELLS && HaulRules.IsLong(piece))
            {
                return anchor.position + anchor.right * (ShipLayout.CELL_PITCH * 0.5f);
            }
            return anchor.position;
        }

        /// <summary>
        /// The place a carried piece would go if let go now, or -1. In VR that is
        /// the place nearest the piece. On a desktop the piece hangs in front of
        /// your face and cannot be lowered to the floor row, so there it is the
        /// place nearest the middle of the screen. Somebody dragging a long piece
        /// alone is asked only to bring the end they hold: the other end is
        /// trailing behind them and they cannot aim it.
        /// </summary>
        public int _PlaceUnder(int piece, Vector3 centre, bool byOneEnd)
        {
            if (!_Loaded()) return -1;
            VRCPlayerApi me = Networking.LocalPlayer;
            bool byHand = me.IsUserInVR();
            Vector3 eye = Vector3.zero;
            Vector3 gaze = Vector3.forward;
            if (!byHand)
            {
                VRCPlayerApi.TrackingData head = me.GetTrackingData(VRCPlayerApi.TrackingDataType.Head);
                eye = head.position;
                gaze = head.rotation * Vector3.forward;
            }

            bool prize = HaulRules.IsPrize(piece);
            int best = -1;
            float nearest = byHand ? SNAP_BY_HAND : SNAP_BY_GAZE;
            int places = HaulRules.CELLS + HaulRules.TRAY_SPOTS;
            int count = prize ? HaulRules.PRIZES : places;
            for (int i = 0; i < count; i++)
            {
                int loc = i;
                if (prize) loc = HaulRules.SHELF + i;
                else if (i >= HaulRules.CELLS) loc = HaulRules.TRAY + i - HaulRules.CELLS;

                Vector3 spot = _Centre(piece, loc);
                float distance;
                if (byHand)
                {
                    distance = Vector3.Distance(centre, spot);
                    if (byOneEnd) distance = _FromPlaceEnd(_Anchor(piece, loc), centre, spot, distance);
                }
                else
                {
                    float along = Vector3.Dot(spot - eye, gaze);
                    if (along < 0f || along > GAZE_REACH) continue;
                    distance = Vector3.Distance(eye + gaze * along, spot);
                }
                // Measuring is cheap and asking the rules is not, so measure first.
                if (distance >= nearest || !HaulRules.CanPlace(_state, piece, loc)) continue;
                nearest = distance;
                best = loc;
            }
            return best;
        }

        /// <summary>How far a hand is from the nearer end of a long place, with a nudge towards its middle.</summary>
        private float _FromPlaceEnd(Transform anchor, Vector3 hand, Vector3 spot, float toMiddle)
        {
            Vector3 reach = anchor.right * ShipLayout.HANDLE_REACH;
            float one = Vector3.Distance(hand, spot - reach);
            float two = Vector3.Distance(hand, spot + reach);
            return Mathf.Min(one, two) + toMiddle * 0.1f;
        }

        /// <summary>
        /// Where a dropped piece goes. Missing every place on the far side of the
        /// door sends it back where it came from, because that room will leave.
        /// </summary>
        public int _DropPlace(int piece, Vector3 centre, bool byOneEnd)
        {
            int place = _PlaceUnder(piece, centre, byOneEnd);
            if (place >= 0) return place;
            if (!_BeyondDoor(centre) || !_Loaded()) return HaulRules.DECK;
            if (HaulRules.CanPlace(_state, piece, HaulRules.DOCK)) return HaulRules.DOCK;
            int home = HaulRules.Get(_state, piece, HaulRules.F_HOME);
            return HaulRules.CanPlace(_state, piece, home) ? home : HaulRules.DECK;
        }

        public bool _BeyondDoor(Vector3 point)
        {
            return doorway.InverseTransformPoint(point).z > 0f;
        }

        /// <summary>The nearest bit of open aisle, for something set down in the bay.</summary>
        public Vector3 _OnDeck(int piece, Vector3 centre)
        {
            Vector3 p = transform.InverseTransformPoint(centre);
            bool prize = HaulRules.IsPrize(piece);
            float minZ = prize ? 0.8f : ShipLayout.DECK_MIN_Z; // a prize may rest in the cabin
            p.x = Mathf.Clamp(p.x, ShipLayout.DECK_MIN_X, ShipLayout.DECK_MAX_X);
            p.y = (HaulRules.IsLong(piece) ? ShipLayout.LONG_GIRTH : ShipLayout.CRATE) * 0.5f;
            p.z = Mathf.Clamp(p.z, minZ, ShipLayout.DECK_MAX_Z);
            return transform.TransformPoint(p);
        }

        /// <summary>Where a jolt throws a piece out of a cell: straight across the aisle, the same for everyone.</summary>
        public Vector3 _ThrownFrom(int piece, int cell)
        {
            Vector3 centre = _Centre(piece, cell < HaulRules.CELLS ? cell : 0);
            return _OnDeck(piece, centre + transform.right * 1.1f);
        }
    }
}
