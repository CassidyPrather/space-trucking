// Compiled and played alone in ClientSim; nobody has met them in a headset yet.
//
// The trader's feelings. There are no words in this game, so the face and the hands
// say all of it: whose turn it is, whether an offer is close, how the deal went.
// Purely local, like the rest of what you see: it reads the haul and acts it out.
//
// No skeleton. The body is about thirty pieces that hang from one another, and a
// feeling is a turn and a shift for each (written in art/trader.py).

using UdonSharp;
using UnityEngine;
using VRC.SDKBase;

namespace Wirenook.SpaceTrucking
{
    [UdonBehaviourSyncMode(BehaviourSyncMode.None)]
    public class TraderFace : UdonSharpBehaviour
    {
        // The order of the feelings in Art/trader.json. The builder checks it.
        public const int IDLE = 0;
        public const int INTERESTED = 1;
        public const int DELIGHTED = 2;
        public const int OFFENDED = 3;
        public const int COUNTING = 4;
        public const int ASLEEP = 5;
        public const int TAP = 6;
        public const int BECKON = 7;
        public const int POINT = 8;
        public const int RING = 9;

        [Header("Filled in by the scene builder")]
        public Transform[] parts;
        [Tooltip("One run of parts for each feeling: degrees, then metres.")]
        public Vector3[] turns;
        public Vector3[] shifts;
        public Transform head;
        public Transform tail;
        public Transform body;
        public Transform[] eyes;
        public Transform[] lids;
        [Tooltip("Fingers: they drum, wave and beckon.")]
        public Transform[] fingers;
        [Tooltip("What they look at when they are not looking at you.")]
        public Transform pan;
        public Transform tray;

        [Header("Voice")]
        public AudioSource mouth;
        public AudioClip hello;
        public AudioClip[] hums;
        public AudioClip[] counts;
        public AudioClip glad;
        public AudioClip cross;
        public AudioClip snore;

        private const float NEAR = 4.2f;
        private const float NODS_OFF_AFTER = 35f;
        private const float EYE_REACH = 24f;
        private const float HEAD_REACH = 16f;

        private Quaternion[] _turn;
        private Vector3[] _home;
        private Quaternion[] _now;
        private int _headAt, _tailAt, _bodyAt;
        private int[] _eyeAt;
        private int[] _lidAt;
        private int[] _fingerAt;

        private int _usual;
        private int _mood;
        private float _moodUntil;
        private int _then;
        private float _thenFor;
        private float _bored;
        private float _lonely;
        private float _blinkAt;
        private Vector2 _look;
        private Vector2 _aim;
        private Vector3 _target;
        private bool _looking;
        private float _snoreAt;
        private float _glanceUntil;
        private Transform _glance;
        private int _offered = -1;
        private int _chosen = -2;
        private VRCPlayerApi[] _people;

        private void Start()
        {
            int count = parts.Length;
            _home = new Vector3[count];
            _now = new Quaternion[count];
            _turn = new Quaternion[turns.Length];
            for (int i = 0; i < turns.Length; i++) _turn[i] = Quaternion.Euler(turns[i]);
            _eyeAt = new int[eyes.Length];
            _lidAt = new int[lids.Length];
            _fingerAt = new int[fingers.Length];
            for (int i = 0; i < count; i++)
            {
                _home[i] = parts[i].localPosition;
                _now[i] = Quaternion.identity;
                if (parts[i] == head) _headAt = i;
                if (parts[i] == tail) _tailAt = i;
                if (parts[i] == body) _bodyAt = i;
                for (int e = 0; e < eyes.Length; e++) if (parts[i] == eyes[e]) _eyeAt[e] = i;
                for (int l = 0; l < lids.Length; l++) if (parts[i] == lids[l]) _lidAt[l] = i;
                for (int f = 0; f < fingers.Length; f++) if (parts[i] == fingers[f]) _fingerAt[f] = i;
            }
            _people = new VRCPlayerApi[80];
        }

        // ---- What happens to them ---------------------------------------------------

        /// <summary>The haul changed. Work out how they feel about it.</summary>
        public void _Read(int[] s)
        {
            int chosen = s[HaulRules.S_CHOSEN];
            int offered = HaulRules.Offered(s);
            _usual = chosen < 0 ? IDLE : INTERESTED;
            if (chosen != _chosen)
            {
                if (chosen >= 0)
                {
                    _Glance(pan, 1.6f);
                    if (_chosen > -2) _Say(hums[Random.Range(0, hums.Length)]);
                }
                _bored = 0f;
            }
            else if (offered != _offered && _offered >= 0)
            {
                // Something came or went on the pallets: look it over.
                _Glance(tray, 2.2f);
                _Feel(COUNTING, 2.2f);
                _Say(counts[Random.Range(0, counts.Length)]);
            }
            _chosen = chosen;
            _offered = offered;
        }

        /// <summary>Something happened out loud.</summary>
        public void _Hear(int what)
        {
            if (what == HaulRules.E_DEAL)
            {
                _Feel(RING, 0.7f);
                _then = DELIGHTED;
                _thenFor = 5.5f;
                _Say(glad);
            }
            else if (what == HaulRules.E_REFUSED)
            {
                _Feel(OFFENDED, 4.5f);
                _Say(cross);
            }
            else if (what == HaulRules.E_ARRIVED)
            {
                _Feel(BECKON, 4f);
                _Say(hello);
            }
        }

        public void _Feel(int mood, float seconds)
        {
            _mood = mood;
            _moodUntil = Time.time + seconds;
            _then = -1;
            _bored = 0f;
            _lonely = 0f;
        }

        private void _Say(AudioClip what)
        {
            mouth.Stop();
            mouth.clip = what;
            mouth.Play();
        }

        private void _Glance(Transform at, float seconds)
        {
            _glance = at;
            _glanceUntil = Time.time + seconds;
        }

        // ---- Every frame -----------------------------------------------------------------

        private void Update()
        {
            if (_now == null) return;
            float dt = Time.deltaTime;

            Vector3 face = Vector3.zero;
            bool company = _NearestFace(ref face);
            _Pass(company, dt);

            int count = parts.Length;
            int row = _mood * count;
            bool asleep = _mood == ASLEEP;
            float quick = 1f - Mathf.Exp(-dt * (asleep ? 1.4f : _mood == OFFENDED || _mood == RING ? 11f : 6.5f));

            _Watch(company, face, asleep, dt);

            float breath = Mathf.Sin(Time.time * (asleep ? 1.1f : 1.9f));
            for (int i = 0; i < count; i++)
            {
                _now[i] = Quaternion.Slerp(_now[i], _turn[row + i], quick);
                Quaternion turn = _now[i];
                if (i == _headAt) turn = turn * Quaternion.Euler(_look.y * 0.35f, _look.x * 0.6f, breath * 0.8f);
                else if (i == _tailAt) turn = turn * Quaternion.Euler(Mathf.Sin(Time.time * 1.3f) * 5f, 0f, Mathf.Sin(Time.time * (_mood == DELIGHTED ? 11f : 2.1f)) * (asleep ? 2f : 11f));
                parts[i].localRotation = turn;
                Vector3 at = _home[i] + shifts[row + i];
                if (i == _bodyAt) at.y += breath * (asleep ? 0.010f : 0.004f);
                parts[i].localPosition = Vector3.Lerp(parts[i].localPosition, at, quick);
            }

            // Eyes: the feeling says how they are set, the person says where they point.
            if (!asleep)
            {
                for (int e = 0; e < _eyeAt.Length; e++)
                {
                    if (_mood == OFFENDED || !_looking) _aim = Vector2.Lerp(_aim, Vector2.zero, quick * 0.5f);
                    else
                    {
                        // Each eye aims for itself, so up close they cross a little.
                        Vector2 want = _Bearing(head.InverseTransformDirection(_target - eyes[e].position));
                        want.x = Mathf.Clamp(want.x, -EYE_REACH, EYE_REACH);
                        want.y = Mathf.Clamp(want.y, -EYE_REACH, HEAD_REACH);
                        _aim = want;
                    }
                    // While offended they will not look at you.
                    Quaternion set = _mood == OFFENDED ? _now[_eyeAt[e]] : Quaternion.Euler(_aim.y, _aim.x, 0f);
                    eyes[e].localRotation = Quaternion.Slerp(eyes[e].localRotation, set, 1f - Mathf.Exp(-dt * 18f));
                }
            }

            if (Time.time > _blinkAt + 0.16f) _blinkAt = Time.time + Random.Range(1.6f, 5.5f);
            if (Time.time > _blinkAt)
            {
                for (int l = 0; l < _lidAt.Length; l++) lids[l].localRotation = Quaternion.Euler(-52f, 0f, 0f);
            }

            if (_mood == TAP || _mood == DELIGHTED || _mood == BECKON) _Fidget();
        }

        /// <summary>Moods wear off, and time passes when nobody does anything.</summary>
        private void _Pass(bool company, float dt)
        {
            _bored += dt;
            _lonely = company ? 0f : _lonely + dt;
            if (_mood == ASLEEP)
            {
                if (company)
                {
                    _Feel(INTERESTED, 2.5f);
                    _Say(hello);
                }
                else if (Time.time > _snoreAt)
                {
                    _snoreAt = Time.time + 5.4f;
                    _Say(snore);
                }
                return;
            }
            if (Time.time < _moodUntil) return;
            if (_then >= 0 && _thenFor > 0f)
            {
                int next = _then;
                _Feel(next, _thenFor);
                _thenFor = 0f;
                return;
            }
            if (_lonely > NODS_OFF_AFTER)
            {
                _mood = ASLEEP;
                return;
            }
            _mood = _usual;
            if (_bored > 11f && company)
            {
                float which = Random.value;
                if (_usual == IDLE) _Feel(which < 0.45f ? BECKON : which < 0.8f ? POINT : TAP, 2.6f);
                else _Feel(TAP, 3f);
            }
        }

        /// <summary>Fingers drum, wave or beckon, on top of the pose, one after another.</summary>
        private void _Fidget()
        {
            float pace = _mood == TAP ? 15f : 8f;
            float reach = _mood == TAP ? 9f : 15f;
            for (int f = 0; f < fingers.Length; f++)
            {
                float beat = Mathf.Sin(Time.time * pace - f * 0.9f);
                fingers[f].localRotation = _now[_fingerAt[f]] * Quaternion.Euler(beat * reach, 0f, 0f);
            }
        }

        private void _Watch(bool company, Vector3 face, bool asleep, float dt)
        {
            Vector2 want = Vector2.zero;
            bool glancing = _glance != null && Time.time < _glanceUntil;
            _looking = !asleep && (company || glancing);
            if (_looking)
            {
                _target = glancing ? _glance.position : face;
                want = _Bearing(transform.InverseTransformDirection(_target - head.position));
            }
            want.x = Mathf.Clamp(want.x, -EYE_REACH, EYE_REACH);
            want.y = Mathf.Clamp(want.y, -EYE_REACH, HEAD_REACH);
            // The head follows the eyes, late.
            float ease = 1f - Mathf.Exp(-dt * 5f);
            _look = Vector2.Lerp(_look, want, ease);
        }

        /// <summary>Degrees to turn (x) and to raise (y) something that faces -z.</summary>
        private Vector2 _Bearing(Vector3 way)
        {
            return new Vector2(Mathf.Atan2(-way.x, -way.z), Mathf.Atan2(way.y, Mathf.Sqrt(way.x * way.x + way.z * way.z))) * Mathf.Rad2Deg;
        }

        private bool _NearestFace(ref Vector3 face)
        {
            int count = VRCPlayerApi.GetPlayerCount();
            if (count > _people.Length) count = _people.Length;
            VRCPlayerApi.GetPlayers(_people);
            float best = NEAR;
            bool found = false;
            for (int i = 0; i < count; i++)
            {
                if (!Utilities.IsValid(_people[i])) continue;
                Vector3 at = _people[i].GetTrackingData(VRCPlayerApi.TrackingDataType.Head).position;
                float far = Vector3.Distance(at, head.position);
                if (far >= best) continue;
                best = far;
                face = at;
                found = true;
            }
            return found;
        }
    }
}
