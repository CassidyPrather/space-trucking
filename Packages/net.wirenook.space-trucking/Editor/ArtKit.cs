// Puts the models from Art/Models into a scene with the right surfaces on them.
//
// A model names its surfaces ("brass", "wood"). A room that carries its own light
// needs its own copy of each, so materials are kept by room under Assets/.

using System;
using System.Collections.Generic;
using System.IO;
using UnityEditor;
using UnityEngine;

namespace Wirenook.SpaceTrucking.Editor
{
    internal static class ArtKit
    {
        private const string Art = "Packages/net.wirenook.space-trucking/Art/";
        private const string Output = "Assets/SpaceTrucking/Materials/";

        /// <summary>For whatever moves, and so takes its light from probes.</summary>
        public const string Moving = "moving";

        [Serializable] private class Surface { public string name; public bool worn; public float r, g, b, metal, smooth; }
        [Serializable] private class Surfaces { public Surface[] surfaces; }

        private static readonly Dictionary<string, Material> Made = new Dictionary<string, Material>();
        private static Dictionary<string, Surface> _known;

        /// <summary>A lamp that metal catches. The brightest four of a room are on every surface in it.</summary>
        public struct Glint { public Vector3 at; public Color tint; public float reach; }

        private static readonly Dictionary<string, List<Glint>> Glints = new Dictionary<string, List<Glint>>();

        public static void Forget() { Made.Clear(); Glints.Clear(); _known = null; }

        public static void Lamp(string room, Vector3 at, Color tint, float strength, float reach)
        {
            if (!Glints.ContainsKey(room)) Glints[room] = new List<Glint>();
            Color c = tint * strength;
            c.a = 1f;
            Glints[room].Add(new Glint { at = at, tint = c, reach = reach });
        }

        private static Glint Catches(string room, int i)
        {
            List<Glint> some;
            return Glints.TryGetValue(room, out some) && i < some.Count ? some[i] : new Glint();
        }

        public static bool Has(string file) { return File.Exists(Art + "Models/" + file + ".fbx"); }

        public static Texture2D Picture(string path) { return AssetDatabase.LoadAssetAtPath<Texture2D>(Art + path); }

        /// <summary>Adds every mesh of a model under `parent`. With `still`, it never moves and may be batched.</summary>
        public static Transform Add(Transform parent, string file, string room, Vector3 at = default(Vector3), float yaw = 0f, bool still = false)
        {
            GameObject source = AssetDatabase.LoadAssetAtPath<GameObject>(Art + "Models/" + file + ".fbx");
            if (source == null) throw new FileNotFoundException("No model " + file + ". Run art/build.py.");
            Transform root = new GameObject(file).transform;
            root.SetParent(parent, false);
            root.localPosition = at;
            root.localRotation = Quaternion.Euler(0f, yaw, 0f);
            foreach (MeshFilter filter in source.GetComponentsInChildren<MeshFilter>(true))
            {
                Transform part = new GameObject(filter.name).transform;
                part.SetParent(root, false);
                Matrix4x4 m = source.transform.worldToLocalMatrix * filter.transform.localToWorldMatrix;
                part.localPosition = m.GetColumn(3);
                part.localRotation = m.rotation;
                part.localScale = m.lossyScale;
                part.gameObject.AddComponent<MeshFilter>().sharedMesh = filter.sharedMesh;
                MeshRenderer renderer = part.gameObject.AddComponent<MeshRenderer>();
                Material[] from = filter.GetComponent<MeshRenderer>().sharedMaterials;
                Material[] to = new Material[from.Length];
                for (int i = 0; i < from.Length; i++) to[i] = Paint(from[i].name, room);
                renderer.sharedMaterials = to;
                renderer.shadowCastingMode = UnityEngine.Rendering.ShadowCastingMode.Off;
                renderer.receiveShadows = false;
                if (still) Settle(part.gameObject);
            }
            return root;
        }

        public static void Settle(GameObject thing)
        {
            GameObjectUtility.SetStaticEditorFlags(thing, StaticEditorFlags.BatchingStatic | StaticEditorFlags.OccludeeStatic
                | StaticEditorFlags.OccluderStatic | StaticEditorFlags.ReflectionProbeStatic);
        }

        /// <summary>One surface in one room's light. Made the first time it is asked for.</summary>
        public static Material Paint(string surface, string room)
        {
            // Blender numbers a name it has seen before.
            int dot = surface.IndexOf('.');
            if (dot > 0) surface = surface.Substring(0, dot);
            string key = room + "/" + surface;
            Material paint;
            if (Made.TryGetValue(key, out paint) && paint != null) return paint;

            Directory.CreateDirectory(Output + room);
            string path = Output + key + ".mat";
            string shader = surface == "glass" ? "Space Trucking/Glass" : surface == "tube" ? "Space Trucking/Tube" : "Space Trucking/Worn";
            paint = AssetDatabase.LoadAssetAtPath<Material>(path);
            if (paint == null)
            {
                paint = new Material(Shader.Find(shader));
                AssetDatabase.CreateAsset(paint, path);
            }
            paint.shader = Shader.Find(shader);
            if (surface == "glass") paint.SetTexture("_Smudge", Picture("Textures/enamel_cream_m.png"));
            else if (surface != "tube") Fill(paint, surface, room);
            EditorUtility.SetDirty(paint);
            Made[key] = paint;
            return paint;
        }

        private static void Fill(Material paint, string surface, string room)
        {
            if (_known == null)
            {
                _known = new Dictionary<string, Surface>();
                foreach (Surface s in JsonUtility.FromJson<Surfaces>(File.ReadAllText(Art + "surfaces.json")).surfaces) _known[s.name] = s;
            }
            Surface known;
            if (!_known.TryGetValue(surface, out known)) throw new KeyNotFoundException("No surface called " + surface);
            paint.SetTexture("_MainTex", Picture("Textures/" + surface + ".png"));
            paint.SetTexture("_MaskTex", Picture("Textures/" + surface + "_m.png"));
            paint.SetTexture("_BumpMap", Picture("Textures/" + surface + "_n.png"));
            // kit.py gives linear colours; a material keeps what an artist would see.
            paint.SetColor("_WornColor", new Color(known.r, known.g, known.b).gamma);
            paint.SetFloat("_WornMetal", known.metal);
            paint.SetFloat("_WornSmooth", known.smooth);
            paint.SetFloat("_Glow", surface == "glow" ? 2.2f : 0f);
            for (int i = 0; i < 4; i++)
            {
                Glint lamp = Catches(room, i);
                paint.SetVector("_Lamp" + i, new Vector4(lamp.at.x, lamp.at.y, lamp.at.z, lamp.reach));
                paint.SetColor("_LampTint" + i, lamp.tint);
            }
            Texture2D light = Picture("Light/" + room + ".exr");
            paint.SetTexture("_Baked", light);
            paint.SetFloat("_HasBake", light == null ? 0f : 1f);
            if (light == null) paint.DisableKeyword("BAKED");
            else paint.EnableKeyword("BAKED");
            paint.enableInstancing = light == null;
        }
    }
}
