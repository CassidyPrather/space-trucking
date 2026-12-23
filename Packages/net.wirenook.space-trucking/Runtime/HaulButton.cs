// UNVERIFIED: written without Unity or the VRChat SDK to compile against.

using UdonSharp;
using UnityEngine;

namespace Wirenook.SpaceTrucking
{
    /// <summary>Something you press: the lever, the bell, or a prize behind the counter.</summary>
    [UdonBehaviourSyncMode(BehaviourSyncMode.None)]
    public class HaulButton : UdonSharpBehaviour
    {
        public HaulGame game;
        [Tooltip("0 the lever, 1 the bell, 2 a prize.")]
        public int action;
        [Tooltip("Which prize, 0 to 3.")]
        public int argument;

        public override void Interact()
        {
            game._Press(action, argument);
        }

        public void _Allow(bool allowed)
        {
            DisableInteractive = !allowed;
        }
    }
}
