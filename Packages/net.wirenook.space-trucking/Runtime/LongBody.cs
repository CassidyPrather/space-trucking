// Compiled and played alone in ClientSim with SDK 3.10.7; not yet with two real players.
//
// The visible part of a long piece. The two handles are the networked objects;
// this hangs the body between them on every client. With one handle held, the
// other end trails along the floor. With two, it lies between the carriers.

using UdonSharp;
using UnityEngine;
using VRC.SDKBase;

namespace Wirenook.SpaceTrucking
{
    [UdonBehaviourSyncMode(BehaviourSyncMode.None)]
    public class LongBody : UdonSharpBehaviour
    {
        public HaulGame game;
        public CargoGrip near;
        public CargoGrip far;

        // Two people never walk in step, so the piece stretches between them well
        // past its real length before anyone loses their end. It must stay stretched
        // for a moment, too: each carrier sees the other a little late, and a turn
        // or a hitch can put them metres apart for a frame.
        private const float SLIPS_AT = 2.2f;
        private const float SLIPS_AFTER = 0.6f;

        private float _stretched;

        private void LateUpdate()
        {
            bool nearHeld = near._IsHeld();
            bool farHeld = far._IsHeld();
            if (nearHeld && !farHeld) _Trail(near.transform, far.transform);
            else if (farHeld && !nearHeld) _Trail(far.transform, near.transform);

            Vector3 a = near.transform.position;
            Vector3 b = far.transform.position;
            Vector3 along = b - a;
            if (along.magnitude < 0.05f) return;

            if (nearHeld && farHeld && along.magnitude > SLIPS_AT) _stretched += Time.deltaTime;
            else _stretched = 0f;
            if (_stretched > SLIPS_AFTER)
            {
                _stretched = 0f;
                near._OpenHand();
                far._OpenHand();
            }
            // Models lie along x, like the anchors they rest on.
            Quaternion facing = Quaternion.LookRotation(along) * Quaternion.Euler(0f, -90f, 0f);
            transform.SetPositionAndRotation((a + b) * 0.5f, facing);
        }

        private void _Trail(Transform held, Transform loose)
        {
            if (!Networking.IsOwner(loose.gameObject)) return;
            float length = ShipLayout.HANDLE_REACH * 2f;
            Vector3 lead = held.position;
            Vector3 end = loose.position;
            float floor = game.transform.position.y + ShipLayout.LONG_GIRTH * 0.5f;
            end.y = game.practicePartner ? lead.y : floor;
            Vector3 gap = end - lead;
            if (gap.magnitude < 0.05f) gap = Vector3.right;
            end = lead + gap.normalized * length;
            if (!game.practicePartner && end.y < floor) end.y = floor;
            loose.position = end;
        }
    }
}
