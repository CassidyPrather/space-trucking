// Compiled and played alone in ClientSim; nobody has flown it in a headset yet.
//
// Everything that moves without being asked: lamps that swing, boats at their
// moorings, and what drifts past the windows on the way. Purely local. The ship
// itself never moves: the sky, and what is in it, moves past the ship.

using UdonSharp;
using UnityEngine;

namespace Wirenook.SpaceTrucking
{
    [UdonBehaviourSyncMode(BehaviourSyncMode.None)]
    public class Scenery : UdonSharpBehaviour
    {
        [Header("Filled in by the scene builder")]
        [Tooltip("Things that swing and bob: degrees each way, metres each way, seconds there and back.")]
        public Transform[] swayers;
        public Vector3[] swayTurns;
        public Vector3[] swayShifts;
        public float[] swayTimes;
        [Tooltip("Things that turn: degrees a second.")]
        public Transform[] spinners;
        public Vector3[] spins;

        [Header("In flight")]
        public GameObject flight;
        [Tooltip("Slides towards the stern and wraps. Its copies stand one loop apart.")]
        public Transform loop;
        public float loopLength = 40f;
        public Transform leviathan;
        public Vector3 leviathanFrom;
        public Vector3 leviathanTo;
        public Transform behind;
        public Transform ahead;

        [Header("At the quay")]
        public GameObject harbour;

        private const float SPEED = 3.2f;

        private Vector3[] _homes;
        private Quaternion[] _rests;
        private float _travelled;
        private float _speed;
        private float _flown;
        private float _shake;
        private Vector3 _aheadAt;
        private Vector3 _behindAt;

        private void Start()
        {
            _homes = new Vector3[swayers.Length];
            _rests = new Quaternion[swayers.Length];
            for (int i = 0; i < swayers.Length; i++)
            {
                _homes[i] = swayers[i].localPosition;
                _rests[i] = swayers[i].localRotation;
            }
            _aheadAt = ahead.localPosition;
            _behindAt = behind.localPosition;
        }

        /// <summary>0 moored, 1 under way; and how much of the way is behind us.</summary>
        public void _Sail(float underWay, float flown)
        {
            _speed = underWay;
            _flown = flown;
        }

        /// <summary>Whatever hangs swings harder for a while.</summary>
        public void _Shake() { _shake = 1f; }

        private void Update()
        {
            if (_homes == null) return;
            float now = Time.time;
            _shake = Mathf.Max(0f, _shake - Time.deltaTime * 0.22f);
            float more = 1f + _shake * 2.2f;
            for (int i = 0; i < swayers.Length; i++)
            {
                Transform thing = swayers[i];
                if (!thing.gameObject.activeInHierarchy) continue;
                // Out of step with one another, and never quite the same twice.
                float t = now * 6.283f / swayTimes[i] + i * 1.7f;
                float a = Mathf.Sin(t), b = Mathf.Sin(t * 0.83f + 1.1f);
                Vector3 turn = swayTurns[i] * more;
                thing.localRotation = _rests[i] * Quaternion.Euler(turn.x * a, turn.y * a, turn.z * b);
                thing.localPosition = _homes[i] + swayShifts[i] * b;
            }
            for (int i = 0; i < spinners.Length; i++)
            {
                if (spinners[i].gameObject.activeInHierarchy) spinners[i].Rotate(spins[i] * Time.deltaTime, Space.Self);
            }

            if (!flight.activeSelf) return;
            _travelled += Time.deltaTime * SPEED * _speed;
            Vector3 at = loop.localPosition;
            at.z = Mathf.Repeat(_travelled, loopLength);
            loop.localPosition = at;

            float middle = Mathf.Clamp01((_flown - 0.30f) / 0.45f);
            leviathan.gameObject.SetActive(middle > 0f && middle < 1f);
            leviathan.localPosition = Vector3.Lerp(leviathanFrom, leviathanTo, middle);

            float left = Mathf.Clamp01(1f - _flown * 3f);
            behind.gameObject.SetActive(left > 0.02f);
            behind.localScale = Vector3.one * Mathf.Lerp(0.15f, 1f, left);
            behind.localPosition = _behindAt * (2f - left);
            float near = Mathf.Clamp01(_flown * 3f - 2f);
            ahead.gameObject.SetActive(near > 0f);
            ahead.localScale = Vector3.one * Mathf.Lerp(0.1f, 1f, near * near);
            ahead.localPosition = _aheadAt;
        }
    }
}
