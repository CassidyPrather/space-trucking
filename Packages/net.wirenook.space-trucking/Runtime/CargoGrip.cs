// Compiled and played alone in ClientSim with SDK 3.10.7; not yet with two real players.
//
// One thing a hand can close on: a whole crate, or one end of something long.
// It tells the game what the hand did and then does as the game says. When the
// two disagree for longer than a round trip, the hand loses.

using UdonSharp;
using UnityEngine;
using VRC.SDK3.Components;
using VRC.SDKBase;

namespace Wirenook.SpaceTrucking
{
    // The object also carries VRCObjectSync, so this must not sync variables.
    [UdonBehaviourSyncMode(BehaviourSyncMode.NoVariableSync)]
    public class CargoGrip : UdonSharpBehaviour
    {
        public HaulGame game;
        public int piece;
        [Tooltip("0 or 1 on a long piece, 0 otherwise.")]
        public int end;
        [Tooltip("The other handle of a long piece, or none.")]
        public CargoGrip other;
        public VRCPickup pickup;
        public Collider touch;

        private const float ROUND_TRIP = 1.2f;
        private const float GIVE_UP = 2.5f;
        private const float SLIPPED = 0.5f;

        private bool _inMyHand;
        private bool _confirmed;
        private bool _askedAgain;
        private float _grabbedAt;
        private float _droppedAt = -100f;
        private int _droppedTo = HaulRules.DECK;
        private int _restingAt = -1;
        private Vector3 _deckSpot;
        private bool _hasDeckSpot;

        private void Start()
        {
            // A desktop player clicks to take and clicks to drop. A VR player
            // holds on for as long as they mean to.
            VRCPlayerApi me = Networking.LocalPlayer;
            if (!Utilities.IsValid(me)) return;
            pickup.AutoHold = me.IsUserInVR() ? VRC_Pickup.AutoHoldMode.No : VRC_Pickup.AutoHoldMode.Yes;
        }

        public override void OnPickup()
        {
            _inMyHand = true;
            _confirmed = false;
            _askedAgain = false;
            _grabbedAt = Time.time;
            _TakeOtherEnd();
            game._Grab(piece, end);
        }

        public override void OnDrop()
        {
            _inMyHand = false;
            _droppedAt = Time.time;
            Vector3 centre = _BodyCentre();
            _droppedTo = game._DropPlace(piece, _AimPoint(), _Alone());
            _TakeOtherEnd();
            Vector3 spot = game._OnDeck(piece, centre);
            _RememberDeckSpot(spot);
            if (other != null) other._RememberDeckSpot(spot);
            game._LetGo(piece, _droppedTo);
        }

        /// <summary>Whoever moves one end must be the one who moves the loose end too.</summary>
        private void _TakeOtherEnd()
        {
            if (other == null || other._IsHeld()) return;
            Networking.SetOwner(Networking.LocalPlayer, other.gameObject);
        }

        public void _RememberDeckSpot(Vector3 spot)
        {
            _deckSpot = spot;
            _hasDeckSpot = true;
        }

        public bool _IsHeld()
        {
            return pickup.IsHeld;
        }

        public bool _InMyHand()
        {
            return _inMyHand;
        }

        private bool _ReallyInMyHand()
        {
            if (!pickup.IsHeld) return false;
            VRCPlayerApi holder = pickup.currentPlayer;
            return Utilities.IsValid(holder) && holder.isLocal;
        }

        public void _OpenHand()
        {
            if (_inMyHand) pickup.Drop();
        }

        /// <summary>Middle of the whole piece, whichever end this is.</summary>
        public Vector3 _BodyCentre()
        {
            if (other == null) return transform.position;
            return (transform.position + other.transform.position) * 0.5f;
        }

        /// <summary>Whether this hand has a long piece to itself.</summary>
        public bool _Alone()
        {
            return other != null && !other._IsHeld() && !game.practicePartner;
        }

        /// <summary>The point that decides where the piece would go.</summary>
        public Vector3 _AimPoint()
        {
            return _Alone() ? transform.position : _BodyCentre();
        }

        /// <summary>Called several times a second: bring the object into line with the haul.</summary>
        public void _Settle(int[] s)
        {
            int loc = HaulRules.Loc(s, piece);
            int me = game._Me();
            bool mine = HaulRules.Get(s, piece, end == 1 ? HaulRules.F_HOLD_B : HaulRules.F_HOLD_A) == me;

            // Once lifted, it no longer lies where a jolt would throw it from.
            if (loc == HaulRules.HELD) _restingAt = -1;

            // Ownership can take a grip out of a hand without OnDrop saying so.
            if (_inMyHand && Time.time - _grabbedAt > SLIPPED && !_ReallyInMyHand()) OnDrop();

            if (_inMyHand)
            {
                if (mine)
                {
                    _confirmed = true;
                    // Somebody who reached for it in the same instant, or for the other
                    // end, may have ended up owning it. Only an owner's movements are synced.
                    if (!Networking.IsOwner(gameObject)) Networking.SetOwner(Networking.LocalPlayer, gameObject);
                    return;
                }
                float held = Time.time - _grabbedAt;
                // Once it was mine and now it is not: a partner set it down.
                if (_confirmed || held > GIVE_UP)
                {
                    pickup.Drop();
                }
                else if (held > ROUND_TRIP && !_askedAgain)
                {
                    // The request may have gone to an owner who had just left.
                    _askedAgain = true;
                    game._Grab(piece, end);
                }
                return;
            }

            if (mine && Time.time - _droppedAt > ROUND_TRIP)
            {
                _droppedAt = Time.time;
                game._LetGo(piece, _droppedTo);
                return;
            }

            bool offered = _Offered(s, loc);
            if (pickup.pickupable != offered) pickup.pickupable = offered;
            if (touch.enabled != offered) touch.enabled = offered;

            if (loc == HaulRules.HELD || pickup.IsHeld || !Networking.IsOwner(gameObject)) return;
            _Rest(s, loc);
        }

        /// <summary>Whether a hand may close on this now.</summary>
        private bool _Offered(int[] s, int loc)
        {
            if (loc == HaulRules.GONE || loc == HaulRules.STAND || loc == HaulRules.PAN) return false;
            if (loc == HaulRules.DOCK && s[HaulRules.S_PHASE] != HaulRules.LOADING) return false;
            return HaulRules.Get(s, piece, end == 1 ? HaulRules.F_HOLD_B : HaulRules.F_HOLD_A) == 0;
        }

        private void _Rest(int[] s, int loc)
        {
            Vector3 centre;
            Quaternion facing;
            Transform anchor = game._Anchor(piece, loc);
            if (anchor != null)
            {
                centre = game._Centre(piece, loc);
                facing = anchor.rotation;
                _hasDeckSpot = false;
            }
            else if (loc == HaulRules.DECK)
            {
                if (_restingAt >= 0 && _restingAt < HaulRules.CELLS)
                {
                    _RememberDeckSpot(game._ThrownFrom(piece, _restingAt));
                }
                else if (!_hasDeckSpot)
                {
                    // Inherited from somebody else: leave it where they left it.
                    _RememberDeckSpot(game._OnDeck(piece, _BodyCentre()));
                }
                centre = _deckSpot;
                facing = game.cells[0].rotation;
            }
            else
            {
                return; // traded away; the view has already hidden it
            }
            _restingAt = loc;

            Vector3 at = centre;
            if (other != null) at = centre + facing * Vector3.right * (end == 1 ? ShipLayout.HANDLE_REACH : -ShipLayout.HANDLE_REACH);
            if (Vector3.Distance(transform.position, at) < 0.005f && Quaternion.Angle(transform.rotation, facing) < 1f) return;
            transform.SetPositionAndRotation(at, facing);
        }
    }
}
