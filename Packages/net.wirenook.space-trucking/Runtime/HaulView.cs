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
        [Tooltip("What only a good in one piece has. Empty where there is nothing to lose.")]
        public GameObject[] wholes;

        [Header("Rooms")]
        public GameObject quay;
        public GameObject trader;
        public GameObject shutter;
        public Transform aboard;
        public Transform doorPort;
        public Transform doorStarboard;
        public Transform doorBell;
        public Material sky;
        public Scenery scenery;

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
        public Transform cabinLamp;
        [Tooltip("The round screen on the dash.")]
        public MeshRenderer tube;

        [Header("Trader")]
        public Transform beam;
        public Transform[] dishes;
        public Transform bellTop;
        public TraderFace face;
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
        [Tooltip("These go wherever something is picked up or put down.")]
        public AudioSource[] hands;
        public AudioClip[] lifts;
        public AudioClip[] stows;
        public AudioClip[] stowLongs;
        public AudioSource hull;
        public AudioClip jolt;
        public AudioClip launch;
        public AudioClip arrive;
        public AudioClip shipsBell;
        public AudioSource door;
        public AudioClip doorShut;
        public AudioClip doorOpen;
        public AudioSource dash;
        public AudioClip leverThrown;
        public AudioClip tick;
        public AudioSource counter;
        public AudioClip bell;
        public AudioClip deal;
        [Tooltip("Runs all the time, and is heard under way.")]
        public AudioSource engine;

        private const float SETTLE_EVERY = 0.15f;

        private int[] _seen;
        private int _phase = -1;
        private int _eventCount = -1;
        private float _nextSettle;
        private float _swing;
        private float _pressed;
        private float _flown;
        private Vector3 _bellAt;
        private int[] _places;
        private int _nextHand;
        private int _lit;
        private bool _wasShut;
        private float _shut;
        private float _underWay;
        private float _dim;
        private int _dimId;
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
            _dimId = VRCShader.PropertyToID("_UdonShipDim");
            VRCShader.SetGlobalFloat(_dimId, 0f);
            _bellAt = bellTop.localPosition;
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
                scenery.harbour.SetActive(phase == HaulRules.LOADING);
                scenery.flight.SetActive(phase != HaulRules.LOADING);
                if (phase != HaulRules.FLIGHT || first) quay.SetActive(phase == HaulRules.LOADING);
                // Let the doors shut on it before it goes.
                else SendCustomEventDelayedSeconds(nameof(_ClearQuay), 0.6f);
                trader.SetActive(phase == HaulRules.TRADING);
                shutter.SetActive(phase == HaulRules.FLIGHT || phase == HaulRules.DONE);
                // The room behind the door has gone. Teleporting inside a network
                // update can shove an avatar through walls, so wait a frame.
                if (!first && shutter.activeSelf) SendCustomEventDelayedFrames(nameof(_ComeAboard), 1);
            }

            for (int p = 0; p < HaulRules.PIECES; p++) _ShowPiece(s, p);
            _HearPieces(s);
            _ShowBay(s);
            _ShowScope(s);
            _ShowBeacon(s);
            face._Read(s);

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

        public void _ClearQuay()
        {
            if (_phase != HaulRules.LOADING) quay.SetActive(false);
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
            wholes[p].SetActive(condition != HaulRules.RUINED);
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
            face._Hear(what);
            if (what == HaulRules.E_JOLT || what == HaulRules.E_ARRIVED || what == HaulRules.E_LAUNCHED)
            {
                _swing = 1f;
                scenery._Shake();
                if (what == HaulRules.E_JOLT) _dim = 1f;
                hull.PlayOneShot(what == HaulRules.E_JOLT ? jolt : what == HaulRules.E_LAUNCHED ? launch : arrive);
                if (what == HaulRules.E_ARRIVED) hull.PlayOneShot(shipsBell, 0.8f);
                for (int i = 0; i < grips.Length; i++)
                {
                    if (grips[i]._InMyHand()) grips[i].pickup.GenerateHapticEvent(0.4f, 1f, 0.5f);
                }
            }
            else if (what == HaulRules.E_ARMED || what == HaulRules.E_CANCELLED)
            {
                dash.PlayOneShot(leverThrown);
            }
            else if (what == HaulRules.E_DEAL || what == HaulRules.E_REFUSED)
            {
                _pressed = 1f;
                counter.PlayOneShot(what == HaulRules.E_DEAL ? deal : bell);
            }
            else if (what == HaulRules.E_SCRAPED)
            {
                hull.PlayOneShot(stowLongs[0], 0.7f);
            }
        }

        /// <summary>Something was picked up or put down: say so, from where it is.</summary>
        private void _HearPieces(int[] s)
        {
            bool first = _places == null;
            if (first) _places = new int[HaulRules.PIECES];
            for (int p = 0; p < HaulRules.PIECES; p++)
            {
                int now = HaulRules.Loc(s, p);
                int before = _places[p];
                _places[p] = now;
                if (first || now == before || now == HaulRules.GONE) continue;
                bool lifted = now == HaulRules.HELD;
                if (!lifted && before != HaulRules.HELD && now != HaulRules.DECK) continue;
                AudioSource hand = hands[_nextHand];
                _nextHand = (_nextHand + 1) % hands.Length;
                hand.transform.position = bodies[p].transform.position;
                AudioClip[] takes = lifted ? lifts : HaulRules.IsLong(p) ? stowLongs : stows;
                hand.PlayOneShot(takes[Random.Range(0, takes.Length)]);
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
            int lit = 0;
            for (int i = 0; i < countdown.Length; i++)
            {
                bool on = armed && seconds >= i;
                countdown[i].SetActive(on);
                if (on) lit++;
            }
            if (lit > _lit) dash.PlayOneShot(tick);
            _lit = lit;

            float flown = 0f;
            if (_phase == HaulRules.FLIGHT) flown = Mathf.Clamp01(seconds / _seen[HaulRules.S_FLIGHT_SECONDS]);
            else if (_phase != HaulRules.LOADING) flown = 1f;
            shipMarker.position = Vector3.Lerp(trackStart.position, trackEnd.position, flown);
            tube.material.SetFloat("_Flown", flown);
            _flown = flown;
        }

        private void _MoveThings()
        {
            float ease = Mathf.Min(1f, Time.deltaTime * 4f);

            float pulled = _seen[HaulRules.S_ARMED] == 1 ? 50f : -20f;
            lever.localRotation = Quaternion.Slerp(lever.localRotation, Quaternion.Euler(pulled, 0f, 0f), ease);

            // The crew's side goes down as the offer grows. Level is fair.
            float lean = _seen[HaulRules.S_CHOSEN] < 0 ? 0f : HaulRules.Lean(_seen) * 0.2f;
            beam.localRotation = Quaternion.Slerp(beam.localRotation, Quaternion.Euler(0f, 0f, lean), ease * 0.6f);
            // The dishes hang: they stay level, and swing a little while the arm moves.
            float level = -beam.localEulerAngles.z;
            for (int i = 0; i < dishes.Length; i++)
            {
                dishes[i].localRotation = Quaternion.Euler(Mathf.Sin(Time.time * 1.7f + i * 2f) * 1.5f, 0f, level + Mathf.Sin(Time.time * 1.3f + i) * 1.5f);
            }
            _pressed = Mathf.Max(0f, _pressed - Time.deltaTime * 5f);
            bellTop.localPosition = _bellAt + Vector3.down * (0.012f * _pressed);

            // A jolt is seen in whatever hangs, and never in the floor: moving the
            // room round someone in a headset makes them ill.
            _swing = Mathf.Max(0f, _swing - Time.deltaTime * 0.28f);
            float sway = _swing * _swing;
            float drift = Mathf.Sin(Time.time * 0.7f) * 1.2f * _underWay;
            lamp.localRotation = Quaternion.Euler(Mathf.Sin(Time.time * 5.1f) * 24f * sway + drift, 0f, Mathf.Sin(Time.time * 4.3f) * 9f * sway);
            cabinLamp.localRotation = Quaternion.Euler(Mathf.Sin(Time.time * 5.6f + 1f) * 19f * sway + drift, 0f, Mathf.Sin(Time.time * 4.7f) * 8f * sway);
            doorBell.localRotation = Quaternion.Euler(Mathf.Sin(Time.time * 17f) * 28f * sway, 0f, 0f);

            // The lights stutter for half a second and come back.
            if (_dim > 0f)
            {
                _dim = Mathf.Max(0f, _dim - Time.deltaTime * 1.6f);
                bool out_ = _dim > 0f && Mathf.Sin(_dim * 41f) > 0.1f;
                VRCShader.SetGlobalFloat(_dimId, out_ ? 0.55f * _dim + 0.15f : 0f);
            }

            bool closed = shutter.activeSelf;
            if (closed != _wasShut) door.PlayOneShot(closed ? doorShut : doorOpen);
            _wasShut = closed;
            _shut = Mathf.MoveTowards(_shut, closed ? 0f : 1f, Time.deltaTime * (closed ? 2.4f : 0.9f));
            float open = _shut * _shut * (3f - 2f * _shut) * (ShipLayout.DOOR_HALF_WIDTH - 0.04f);
            doorPort.localPosition = new Vector3(-open, 0f, 0f);
            doorStarboard.localPosition = new Vector3(open, 0f, 0f);

            _underWay = Mathf.MoveTowards(_underWay, _phase == HaulRules.FLIGHT ? 1f : 0f, Time.deltaTime * 0.3f);
            sky.SetFloat("_Blend", _underWay);
            tube.material.SetFloat("_Speed", _underWay);
            scenery._Sail(_underWay, _flown);
            engine.volume = _underWay * 0.8f;
            engine.pitch = 0.75f + _underWay * 0.25f;

            if (_beaconOn)
            {
                beacon.position = _beaconAt + Vector3.up * (0.45f + Mathf.Sin(Time.time * 3f) * 0.05f);
                beacon.Rotate(0f, 90f * Time.deltaTime, 0f);
            }

            if (!_lookedInScope) _CueScope();
        }

        /// <summary>The scope beckons until this player has had their face in it.</summary>
        private void _CueScope()
        {
            // The eye blinks: mostly open, shut for a moment.
            float beat = Mathf.Repeat(Time.time, 2.6f);
            float lid = beat < 0.24f ? Mathf.Abs(beat - 0.12f) / 0.12f : 1f;
            scopeCue.localScale = new Vector3(1f, Mathf.Max(0.08f, lid), 1f);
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
