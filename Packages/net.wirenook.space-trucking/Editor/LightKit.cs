// Light for whatever moves: avatars, crates, the trader. The rooms bring their own
// light in pictures (art/light.py); this bakes probes from lamps in the same places.

using System.Collections.Generic;
using System.IO;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.Rendering.PostProcessing;

namespace Wirenook.SpaceTrucking.Editor
{
    internal static class LightKit
    {
        private static readonly List<Vector3> Spots = new List<Vector3>();

        public static void Forget() { Spots.Clear(); }

        public static Light Lamp(Transform parent, Vector3 at, Color colour, float strength, float range)
        {
            Light light = new GameObject("Baked lamp").AddComponent<Light>();
            light.transform.SetParent(parent, false);
            light.transform.localPosition = at;
            light.type = LightType.Point;
            light.color = colour;
            light.intensity = strength;
            light.range = range;
            light.lightmapBakeType = LightmapBakeType.Baked;
            light.shadows = LightShadows.Soft;
            return light;
        }

        /// <summary>A block of probes, evenly spread between two corners.</summary>
        public static void Probes(Vector3 from, Vector3 to, int across, int up, int along)
        {
            for (int x = 0; x < across; x++)
            for (int y = 0; y < up; y++)
            for (int z = 0; z < along; z++)
            {
                Spots.Add(new Vector3(Mathf.Lerp(from.x, to.x, x / (across - 1f)), Mathf.Lerp(from.y, to.y, y / (up - 1f)),
                    Mathf.Lerp(from.z, to.z, z / (along - 1f))));
            }
        }

        public static ReflectionProbe Mirror(Transform parent, string name, Vector3 at, Vector3 low, Vector3 high)
        {
            ReflectionProbe probe = new GameObject(name).AddComponent<ReflectionProbe>();
            probe.transform.SetParent(parent, false);
            probe.transform.localPosition = at;
            probe.mode = ReflectionProbeMode.Baked;
            probe.resolution = 128;
            probe.hdr = true;
            probe.boxProjection = true;
            probe.size = high - low;
            probe.center = (high + low) / 2 - at;
            probe.blendDistance = 0.3f;
            probe.nearClipPlane = 0.05f;
            probe.farClipPlane = 200f;
            return probe;
        }

        /// <summary>
        /// The camera's own touch: lamps bleed a little, and darks stay dark. Anyone can turn
        /// it off in VRChat's own settings, so nothing may depend on it.
        /// </summary>
        public static void Lens(GameObject eye, Transform world, string path)
        {
            const int layer = 4; // Water: VRChat leaves it alone, and nothing here is wet
            PostProcessLayer look = eye.AddComponent<PostProcessLayer>();
            look.volumeTrigger = eye.transform;
            look.volumeLayer = 1 << layer;
            string[] found = AssetDatabase.FindAssets("t:PostProcessResources");
            if (found.Length > 0) look.Init(AssetDatabase.LoadAssetAtPath<PostProcessResources>(AssetDatabase.GUIDToAssetPath(found[0])));

            PostProcessProfile profile = AssetDatabase.LoadAssetAtPath<PostProcessProfile>(path);
            if (profile == null)
            {
                profile = ScriptableObject.CreateInstance<PostProcessProfile>();
                AssetDatabase.CreateAsset(profile, path);
                foreach (PostProcessEffectSettings part in new PostProcessEffectSettings[] { profile.AddSettings<Bloom>(), profile.AddSettings<ColorGrading>() })
                {
                    AssetDatabase.AddObjectToAsset(part, profile);
                }
            }
            Bloom bloom = profile.GetSetting<Bloom>();
            bloom.enabled.Override(true);
            bloom.intensity.Override(1.6f);
            bloom.threshold.Override(1.0f);
            bloom.softKnee.Override(0.55f);
            bloom.diffusion.Override(5.5f);
            bloom.color.Override(new Color(1f, 0.90f, 0.78f));
            bloom.fastMode.Override(true);
            ColorGrading grade = profile.GetSetting<ColorGrading>();
            grade.enabled.Override(true);
            grade.gradingMode.Override(GradingMode.HighDefinitionRange);
            grade.tonemapper.Override(Tonemapper.None);
            grade.contrast.Override(7f);
            grade.saturation.Override(4f);
            EditorUtility.SetDirty(bloom);
            EditorUtility.SetDirty(grade);
            EditorUtility.SetDirty(profile);

            PostProcessVolume volume = new GameObject("Lens").AddComponent<PostProcessVolume>();
            volume.gameObject.layer = layer;
            volume.transform.SetParent(world, false);
            volume.isGlobal = true;
            volume.priority = 1;
            volume.sharedProfile = profile;
        }

        /// <summary>
        /// Bakes with plain boxes standing in for the rooms: the colliders, which are where the
        /// walls are. The scene must have been saved, because the bake is kept beside it.
        /// </summary>
        public static void Bake()
        {
            LightProbeGroup group = new GameObject("Light probes").AddComponent<LightProbeGroup>();
            group.probePositions = Spots.ToArray();

            Material grey = new Material(Shader.Find("Standard")) { color = new Color(0.42f, 0.36f, 0.30f) };
            GameObject stand = new GameObject("Stand-ins");
            foreach (BoxCollider wall in Object.FindObjectsOfType<BoxCollider>())
            {
                if (wall.isTrigger || wall.gameObject.layer != 0 || wall.name == "Window" || wall.name == "Keep out" || wall.name.StartsWith("Rail")) continue;
                GameObject box = GameObject.CreatePrimitive(PrimitiveType.Cube);
                Object.DestroyImmediate(box.GetComponent<Collider>());
                box.transform.SetParent(stand.transform, false);
                box.transform.SetPositionAndRotation(wall.transform.TransformPoint(wall.center), wall.transform.rotation);
                box.transform.localScale = Vector3.Scale(wall.size, wall.transform.lossyScale);
                MeshRenderer renderer = box.GetComponent<MeshRenderer>();
                renderer.sharedMaterial = grey;
                GameObjectUtility.SetStaticEditorFlags(box, StaticEditorFlags.ContributeGI);
                renderer.receiveGI = ReceiveGI.LightProbes;
            }

            LightingSettings settings = new LightingSettings
            {
                name = "Space Trucking", lightmapper = LightingSettings.Lightmapper.ProgressiveCPU, bakedGI = true, realtimeGI = false,
                directSampleCount = 32, indirectSampleCount = 256, environmentSampleCount = 128, maxBounces = 3, mixedBakeMode = MixedLightingMode.IndirectOnly
            };
            Lightmapping.lightingSettings = settings;
            Lightmapping.giWorkflowMode = Lightmapping.GIWorkflowMode.OnDemand;
            EditorSceneManager.SaveOpenScenes();
            Lightmapping.Bake();
            Object.DestroyImmediate(stand);
        }
    }
}
