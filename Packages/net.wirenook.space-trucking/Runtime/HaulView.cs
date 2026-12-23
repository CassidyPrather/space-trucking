// Compiled and played alone in ClientSim with SDK 3.10.7; not yet with two real players.
//
// Everything you see that is not a hand on a crate. Purely local: it reads the
// haul and shows it, so every client can redraw from the same array. No state
// is told by colour alone and nothing is told in words.

using UdonSharp;
using UnityEngine;
using VRC.SDKBase;

namespace Wirenook.SpaceTrucking
{
    [UdonBehaviourSyncMode(BehaviourSyncMode.None)]
    public class HaulView : UdonSharpBehaviour
    {
        [Header("Filled in by the scene builder")]
        public HaulGame game;
        public CargoGrip[] grips;

        [Header("Pieces, by number")]
        public GameObject[] bodies;
        public GameObject[] scuffs;
        public GameObject[] ruins;

        [Header("Rooms")]
        public GameObject quay;
        public GameObject trader;
        public GameObject shutter;
        public Transform aboard;

        [Header("Bay")]
        [Tooltip("Shown at a cell that suits what you are carrying.")]
        public GameObject[] cellGood;
        [Tooltip("Shown at a cell where a piece will come to harm.")]
        public GameObject[] cellBad;
        [Tooltip("Outline of where the thing in your hand would go.")]
        public Transform ghostCrate;
        public Transform ghostLong;

        [Header("Cabin")]
        public Transform lever;
        public GameObject[] countdown;
        public Transform shipMarker;
        public Transform trackStart;
        public Transform trackEnd;
        public Transform[] scopeKinds;
        public Transform scopeCue;
        public Transform lamp;
        public Transform stars;

        [Header("Trader")]
        public Transform beam;
        public GameObject bellCue;
        public HaulButton leverButton;
        public HaulButton bellButton;
        public HaulButton[] prizeButtons;

        [Header("Beacon")]
        public Transform beacon;
        public Transform atDock;
        public Transform atPrizes;
        public Transform atBay;

        [Header("Sound")]
        public AudioSource thud;
        public AudioSource chime;
        public AudioSource clunk;

        private const float SETTLE_EVERY = 0.15f;

        private int[] _seen;
        private int _phase = -1;
        private int _eventCount = -1;
        private float _nextSettle;
        private float _swing;
        private bool _lookedInScope;
        private Vector3 _beaconAt;
        private bool _beaconOn;
        private int _carrying = -1;

        // ---- Before there is a haul ----------------------------------------------

        private void Start()
        {
            // Both rooms start switched on so that everything in them wakes up. Two
            // frames later one of them has to go, or they show through each other.
            SendCustomEventDelayedFrames(nameof(_HideTrader), 2);
        }

        public void _HideTrader()
        {
            if (_seen == null) trader.SetActive(false);
        }

        // ---- The haul changed -------------------------------------------------

        public void _Show(int[] s)
        {
            _seen = s;
            int phase = s[HaulRules.S_PHASE];
            if (phase != _phase)
            {
                bool first = _phase < 0;
                _phase = phase;
                quay.SetActive(phase == HaulRules.LOADING);
                trader.SetActive(phase == HaulRules.TRADING);
                shutter.SetActive(phase == HaulRules.FLIGHT || phase == HaulRules.DONE);
                stars.gameObject.SetActive(phase == HaulRules.FLIGHT);
                // The room behind the door has gone. Teleporting inside a network
                // update can shove an avatar through walls, so wait a frame.
                if (!first && shutter.activeSelf) SendCustomEventDelayedFrames(nameof(_ComeAboard), 1);
            }

            for (int p = 0; p < HaulRules.PIECES; p++) _ShowPiece(s, p);
            _ShowBay(s);
            _ShowScope(s);
            _ShowBeacon(s);

            leverButton._Allow(HaulRules.LeverMoves(s));
            bellButton._Allow(phase == HaulRules.TRADING);
            for (int i = 0; i < HaulRules.PRIZES; i++)
            {
                int loc = HaulRules.Loc(s, HaulRules.GOODS + i);
                prizeButtons[i]._Allow(phase == HaulRules.TRADING && (loc == HaulRules.STAND || loc == HaulRules.PAN));
            }
            int chosen = s[HaulRules.S_CHOSEN];
            bellCue.SetActive(chosen >= 0 && HaulRules.Offered(s) >= HaulRules.Cost(s, chosen));

            int count = s[HaulRules.S_EVENT_COUNT];
            if (_eventCount >= 0 && count != _eventCount) _Hear(s[HaulRules.S_EVENT]);
            _eventCount = count;
        }

        private void _ShowPiece(int[] s, int p)
        {
            int loc = HaulRules.Loc(s, p);
            bool there = loc != HaulRules.GONE;
            if (loc == HaulRules.DOCK) there = _phase == HaulRules.LOADING;
            if (loc == HaulRules.STAND || loc == HaulRules.PAN || loc == HaulRules.WON) there = _phase == HaulRules.TRADING;
            if (bodies[p].activeSelf != there) bodies[p].SetActive(there);
            if (p >= HaulRules.GOODS) return;
            int condition = HaulRules.Get(s, p, HaulRules.F_CONDITION);
            scuffs[p].SetActive(condition < HaulRules.SOUND);
            ruins[p].SetActive(condition == HaulRules.RUINED);
        }

        /// <summary>
        /// While you carry something, each cell says whether it suits that thing.
        /// The rest of the time a cell only speaks up about trouble.
        /// </summary>
        private void _ShowBay(int[] s)
        {
            bool carryingGoods = _carrying >= 0 && _carrying < HaulRules.GOODS;
            for (int c = 0; c < HaulRules.CELLS; c++)
            {
                bool good = false;
                bool bad = false;
                int occupant = HaulRules.PieceInCell(s, c);
                if (occupant >= 0)
                {
                    bad = HaulRules.Fault(s, occupant) != HaulRules.SAFE;
                }
                else if (carryingGoods && HaulRules.CanPlace(s, _carrying, c))
                {
                    good = HaulRules.FaultInCell(s, _carrying, c) == HaulRules.SAFE;
                    bad = !good;
                }
                if (cellGood[c].activeSelf != good) cellGood[c].SetActive(good);
                if (cellBad[c].activeSelf != bad) cellBad[c].SetActive(bad);
            }
        }

        /// <summary>
        /// The trader's puppet theatre: the more a kind is wanted, the higher it
        /// stands. What nobody wants lies on its back on the floor.
        /// </summary>
        private void _ShowScope(int[] s)
        {
            for (int k = 0; k < HaulRules.KINDS; k++)
            {
                int want = s[HaulRules.S_WANT + k];
                Vector3 at = scopeKinds[k].localPosition;
                at.y = want * 0.15f;
                scopeKinds[k].localPosition = at;
                scopeKinds[k].localRotation = Quaternion.Euler(want == 0 ? 80f : 0f, 0f, 0f);
            }
        }

        private void _ShowBeacon(int[] s)
        {
            int hint = HaulRules.Hint(s);
            _beaconOn = hint != HaulRules.HINT_NOTHING;
            if (hint == HaulRules.HINT_DOCK) _beaconAt = atDock.position;
            else if (hint == HaulRules.HINT_LEVER) _beaconAt = lever.position;
            else if (hint == HaulRules.HINT_PRIZES) _beaconAt = atPrizes.position;
            else if (hint == HaulRules.HINT_BAY) _beaconAt = atBay.position;
            else if (hint == HaulRules.HINT_BELL) _beaconAt = bellButton.transform.position;
            else if (hint >= HaulRules.HINT_PIECE)
            {
                // Follow the thing itself: it may still be sliding into place.
                _beaconAt = bodies[hint - HaulRules.HINT_PIECE].transform.position;
            }
            beacon.gameObject.SetActive(_beaconOn);
        }

        private void _Hear(int what)
        {
            if (what == HaulRules.E_JOLT || what == HaulRules.E_ARRIVED || what == HaulRules.E_LAUNCHED)
            {
                thud.Play();
                _swing = 1f;
                for (int i = 0; i < grips.Length; i++)
                {
                    if (grips[i]._InMyHand()) grips[i].pickup.GenerateHapticEvent(0.4f, 1f, 0.5f);
                }
            }
            else if (what == HaulRules.E_DEAL)
            {
                chime.Play();
            }
            else
            {
                clunk.Play();
            }
        }

        public void _ComeAboard()
        {
            VRCPlayerApi me = Networking.LocalPlayer;
            if (!Utilities.IsValid(me) || !game._BeyondDoor(me.GetPosition())) return;
            me.TeleportTo(aboard.position, me.GetRotation());
        }

        // ---- Every frame -----------------------------------------------------------

        private void Update()
        {
            if (_seen == null) return;

            if (Time.time >= _nextSettle)
            {
                _nextSettle = Time.time + SETTLE_EVERY;
                _seen = game._State();
                int carrying = -1;
                for (int i = 0; i < grips.Length; i++)
                {
                    grips[i]._Settle(_seen);
                    if (grips[i]._InMyHand()) carrying = i;
                }
                _PointAtPlace(carrying);
                int piece = carrying < 0 ? -1 : grips[carrying].piece;
                if (piece != _carrying)
                {
                    _carrying = piece;
                    _ShowBay(_seen);
                }
                _ShowBeacon(_seen);
                _ShowClock();
            }

            _MoveThings();
        }

        private void _PointAtPlace(int carrying)
        {
            int place = -1;
            int piece = -1;
            if (carrying >= 0)
            {
                piece = grips[carrying].piece;
                place = game._PlaceUnder(piece, grips[carrying]._AimPoint(), grips[carrying]._Alone());
            }
            bool isLong = piece >= 0 && HaulRules.IsLong(piece);
            ghostCrate.gameObject.SetActive(place >= 0 && !isLong);
            ghostLong.gameObject.SetActive(place >= 0 && isLong);
            if (place < 0) return;
            Transform ghost = isLong ? ghostLong : ghostCrate;
            ghost.SetPositionAndRotation(game._Centre(piece, place), game._Anchor(piece, place).rotation);
        }

        private void _ShowClock()
        {
            float seconds = game._ElapsedExactly();
            bool armed = _seen[HaulRules.S_ARMED] == 1;
            for (int i = 0; i < countdown.Length; i++) countdown[i].SetActive(armed && seconds >= i);

            float flown = 0f;
            if (_phase == HaulRules.FLIGHT) flown = Mathf.Clamp01(seconds / _seen[HaulRules.S_FLIGHT_SECONDS]);
            else if (_phase != HaulRules.LOADING) flown = 1f;
            shipMarker.position = Vector3.Lerp(trackStart.position, trackEnd.position, flown);
        }

        private void _MoveThings()
        {
            float ease = Mathf.Min(1f, Time.deltaTime * 4f);

            float pulled = _seen[HaulRules.S_ARMED] == 1 ? 50f : -20f;
            lever.localRotation = Quaternion.Slerp(lever.localRotation, Quaternion.Euler(pulled, 0f, 0f), ease);

            // The crew's side goes down as the offer grows. Level is fair.
            float lean = _seen[HaulRules.S_CHOSEN] < 0 ? 0f : HaulRules.Lean(_seen) * 0.2f;
            beam.localRotation = Quaternion.Slerp(beam.localRotation, Quaternion.Euler(0f, 0f, lean), ease);

            // A jolt is seen in the hanging lamp and never in the floor: moving the
            // room round someone in a headset makes them ill.
            _swing = Mathf.Max(0f, _swing - Time.deltaTime * 0.4f);
            lamp.localRotation = Quaternion.Euler(Mathf.Sin(Time.time * 7f) * 25f * _swing, 0f, 0f);

            if (_beaconOn)
            {
                beacon.position = _beaconAt + Vector3.up * (0.45f + Mathf.Sin(Time.time * 3f) * 0.05f);
                beacon.Rotate(0f, 90f * Time.deltaTime, 0f);
            }

            if (_phase == HaulRules.FLIGHT)
            {
                Vector3 at = stars.localPosition;
                at.z = Mathf.Repeat(Time.time * 2f, 6f);
                stars.localPosition = at;
            }

            if (!_lookedInScope) _CueScope();
        }

        /// <summary>The scope beckons until this player has had their face in it.</summary>
        private void _CueScope()
        {
            float grow = 1f + Mathf.Sin(Time.time * 4f) * 0.25f;
            scopeCue.localScale = new Vector3(grow, grow, 1f);
            VRCPlayerApi me = Networking.LocalPlayer;
            if (!Utilities.IsValid(me)) return;
            Vector3 head = me.GetTrackingData(VRCPlayerApi.TrackingDataType.Head).position;
            head.y = scopeCue.position.y;
            if (Vector3.Distance(head, scopeCue.position) > 0.8f) return;
            _lookedInScope = true;
            scopeCue.gameObject.SetActive(false);
        }
    }
}
