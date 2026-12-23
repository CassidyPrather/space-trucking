// Stands the rooms and the scenery up from the lists that art/build.py writes:
// Art/things.json (what stands where, and how it sways) and Art/trader.json (the
// trader's pieces and feelings). To move a boat, move it in the art code.

using System;
using System.Collections.Generic;
using System.IO;
using UnityEditor;
using UnityEngine;

namespace Wirenook.SpaceTrucking.Editor
{
    internal class SetKit
    {
        private const string Art = "Packages/net.wirenook.space-trucking/Art/";

        [Serializable] public class Thing
        {
            public string model, group, room, parent;
            public Vector3 at, turn, sway, bob, spin;
            public float scale, every;
        }

        [Serializable] public class Bulb { public string room; public Vector3 at, tint; public float watts; }
        [Serializable] private class Things { public Thing[] things; public Bulb[] lamps; }
        [Serializable] private class Piece { public string name, parent; public Vector3 at; }
        [Serializable] private class Mood { public string name; public Vector3[] turns, shifts; }
        [Serializable] private class Face { public Piece[] parts; public Mood[] moods; }

        private static readonly string[] Moods = { "idle", "interested", "delighted", "offended", "counting", "asleep", "tap", "beckon", "point", "ring" };

        private readonly Things _all = JsonUtility.FromJson<Things>(File.ReadAllText(Art + "things.json"));
        private readonly List<Transform> _swayers = new List<Transform>();
        private readonly List<Vector3> _turns = new List<Vector3>();
        private readonly List<Vector3> _shifts = new List<Vector3>();
        private readonly List<float> _times = new List<float>();
        private readonly List<Transform> _spinners = new List<Transform>();
        private readonly List<Vector3> _spins = new List<Vector3>();

        public Bulb[] Lamps { get { return _all.lamps; } }

        /// <summary>Everything in a group, under `parent`. Returns it by model name.</summary>
        public Dictionary<string, Transform> Raise(string group, Transform parent, bool still = true)
        {
            Dictionary<string, Transform> made = new Dictionary<string, Transform>();
            Dictionary<string, Thing> known = new Dictionary<string, Thing>();
            foreach (Thing t in _all.things)
            {
                if (t.group != group) continue;
                bool moves = t.every > 0f || t.spin != Vector3.zero || !string.IsNullOrEmpty(t.parent);
                Transform under = parent;
                Vector3 at = t.at;
                if (!string.IsNullOrEmpty(t.parent))
                {
                    under = made[t.parent];
                    // Both were measured from the ship, except where the parent is placed by the game.
                    if (known[t.parent].group != "leviathan") at -= known[t.parent].at;
                }
                Transform thing = ArtKit.Add(under, t.model, t.room, at, 0f, still && !moves && t.room != ArtKit.Moving);
                thing.localRotation = Quaternion.Euler(t.turn);
                thing.localScale = Vector3.one * t.scale;
                made[t.model] = thing;
                known[t.model] = t;
                if (t.every > 0f)
                {
                    _swayers.Add(thing);
                    _turns.Add(t.sway);
                    _shifts.Add(t.bob);
                    _times.Add(t.every);
                }
                if (t.spin != Vector3.zero)
                {
                    // What sways and turns is turned by a holder, or the two would fight.
                    Transform inner = thing;
                    if (t.every > 0f)
                    {
                        inner = new GameObject("Turning").transform;
                        inner.SetParent(thing, false);
                        while (thing.childCount > 1) thing.GetChild(0).SetParent(inner, false);
                    }
                    _spinners.Add(inner);
                    _spins.Add(t.spin);
                }
            }
            if (made.Count == 0) throw new InvalidDataException("things.json has no group " + group);
            return made;
        }

        public void Hand(Scenery to)
        {
            to.swayers = _swayers.ToArray();
            to.swayTurns = _turns.ToArray();
            to.swayShifts = _shifts.ToArray();
            to.swayTimes = _times.ToArray();
            to.spinners = _spinners.ToArray();
            to.spins = _spins.ToArray();
        }

        /// <summary>The trader: about thirty pieces, each hanging from another.</summary>
        public static void Raise(TraderFace face)
        {
            Face all = JsonUtility.FromJson<Face>(File.ReadAllText(Art + "trader.json"));
            int count = all.parts.Length;
            Dictionary<string, Transform> made = new Dictionary<string, Transform>();
            Dictionary<string, Vector3> where = new Dictionary<string, Vector3>();
            List<Transform> fingers = new List<Transform>();
            List<Transform> eyes = new List<Transform>(), lids = new List<Transform>();
            face.parts = new Transform[count];
            for (int i = 0; i < count; i++)
            {
                Piece p = all.parts[i];
                bool hangs = !string.IsNullOrEmpty(p.parent);
                Transform piece = ArtKit.Add(hangs ? made[p.parent] : face.transform, p.name, ArtKit.Moving, hangs ? p.at - where[p.parent] : p.at);
                made[p.name] = piece;
                where[p.name] = p.at;
                face.parts[i] = piece;
                if (p.name.Contains("-eye-")) eyes.Add(piece);
                if (p.name.Contains("-lid-")) lids.Add(piece);
                if (p.name.Contains("-point-") || p.name.Contains("-curl-")) fingers.Add(piece);
            }
            face.eyes = eyes.ToArray();
            face.lids = lids.ToArray();
            face.fingers = fingers.ToArray();
            face.head = made["trader-head"];
            face.body = made["trader-body"];
            face.tail = made["trader-tail"];

            face.turns = new Vector3[count * Moods.Length];
            face.shifts = new Vector3[count * Moods.Length];
            for (int m = 0; m < Moods.Length; m++)
            {
                Mood mood = Array.Find(all.moods, x => x.name == Moods[m]);
                if (mood == null || mood.turns.Length != count) throw new InvalidDataException("trader.json: no feeling called " + Moods[m]);
                Array.Copy(mood.turns, 0, face.turns, m * count, count);
                Array.Copy(mood.shifts, 0, face.shifts, m * count, count);
            }
        }
    }
}
