// Takes the same pictures of the world every time, into Logs/pictures.

using System.IO;
using UnityEditor;
using UnityEngine;

namespace Wirenook.SpaceTrucking.DevTools
{
    internal static class Pictures
    {
        private struct View { public string name; public Vector3 from, to; public float fov; }

        // Metres, in the scene. Eyes at 1.6.
        private static readonly View[] Views =
        {
            At("cabin-front", new Vector3(-0.25f, 1.6f, 2.9f), new Vector3(0.2f, 1.35f, 0f), 74),
            At("cabin-left", new Vector3(1.0f, 1.6f, 2.6f), new Vector3(-1.5f, 1.2f, 1.2f), 74),
            At("cabin-right", new Vector3(-1.1f, 1.6f, 2.4f), new Vector3(1.5f, 1.1f, 1.6f), 74),
            At("scope", new Vector3(-0.85f, 1.5f, 0.75f), new Vector3(-0.85f, 1.42f, 0.1f), 60),
            At("bay", new Vector3(0.7f, 1.6f, 3.6f), new Vector3(-0.6f, 1.2f, 7.6f), 78),
            At("bay-back", new Vector3(0.5f, 1.6f, 7.6f), new Vector3(-0.2f, 1.2f, 0f), 74),
            At("quay", new Vector3(0.0f, 1.6f, 7.7f), new Vector3(0f, 1.45f, 13f), 78),
            At("quay-end", new Vector3(0.35f, 1.6f, 12.6f), new Vector3(0f, 1.75f, 8f), 78),
            At("quay-left", new Vector3(1.0f, 1.6f, 10.9f), new Vector3(-3.0f, 1.15f, 9.9f), 78),
            At("quay-right", new Vector3(-1.2f, 1.6f, 10.0f), new Vector3(3.0f, 1.2f, 11.0f), 78),
            At("crates", new Vector3(-1.45f, 1.45f, 9.6f), new Vector3(-2.1f, 0.8f, 9.9f), 70),
            At("window", new Vector3(-0.4f, 1.55f, 5.5f), new Vector3(1.6f, 1.45f, 5.6f), 74),
        };

        private static readonly View[] Away =
        {
            At("den", new Vector3(0.0f, 1.6f, 8.2f), new Vector3(-0.1f, 1.25f, 13f), 78),
            At("trader", new Vector3(-0.35f, 1.55f, 11.75f), new Vector3(-0.60f, 1.35f, 13f), 60),
            At("den-left", new Vector3(1.4f, 1.6f, 10.6f), new Vector3(-2.4f, 1.3f, 11.4f), 74),
            At("den-right", new Vector3(-1.5f, 1.6f, 10.4f), new Vector3(2.4f, 1.3f, 11.6f), 74),
            At("flight-bow", new Vector3(0.4f, 1.6f, 1.1f), new Vector3(0.5f, 1.6f, -2f), 78),
            At("flight-bay", new Vector3(-0.3f, 1.55f, 5.5f), new Vector3(3f, 1.45f, 5.6f), 74),
        };

        private static View At(string name, Vector3 from, Vector3 to, float fov)
        {
            return new View { name = name, from = from, to = to, fov = fov };
        }

        [MenuItem("Tools/Space Trucking/Dev/Build, then take pictures")]
        private static void BuildAndTake()
        {
            System.Type builder = System.Type.GetType("Wirenook.SpaceTrucking.Editor.WorldBuilder, Wirenook.SpaceTrucking.Editor");
            object trouble = builder.GetMethod("Build", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Static).Invoke(null, null);
            if (trouble != null) Debug.LogError(trouble);
            else Take();
        }

        /// <summary>Shows one of the rooms that share a berth, and hides the other.</summary>
        private static void Berth(bool quay)
        {
            HaulView view = Object.FindObjectOfType<HaulView>();
            view.quay.SetActive(quay);
            view.scenery.harbour.SetActive(quay);
            view.trader.SetActive(!quay);
            view.scenery.flight.SetActive(!quay);
            float open = quay ? 0.86f : 0.86f;
            view.doorPort.localPosition = Vector3.left * open;
            view.doorStarboard.localPosition = Vector3.right * open;
            view.sky.SetFloat("_Blend", quay ? 0f : 1f);
        }

        [MenuItem("Tools/Space Trucking/Dev/Take pictures")]
        public static void Take()
        {
            Directory.CreateDirectory("Logs/pictures");
            Berth(false);
            foreach (View view in Away) Take(view.name, view.from, view.to, view.fov, "Ship");
            Berth(true);
            foreach (View view in Views) Take(view.name, view.from, view.to, view.fov, "Ship");
            HaulView all = Object.FindObjectOfType<HaulView>();
            all.trader.SetActive(true);
            all.scenery.flight.SetActive(true);
            all.doorPort.localPosition = all.doorStarboard.localPosition = Vector3.zero;
            Debug.Log("Pictures taken");
        }

        private static void Take(string name, Vector3 from, Vector3 to, float fov, string space)
        {
            GameObject room = GameObject.Find(space);
            Transform frame = room != null ? room.transform : null;
            if (frame != null) { from = frame.TransformPoint(from); to = frame.TransformPoint(to); }
            Shoot(name, from, Quaternion.LookRotation(to - from), fov);
        }

        public static void Shoot(string name, Vector3 at, Quaternion facing, float fov)
        {
            Camera eye = new GameObject("Picture camera").AddComponent<Camera>();
            eye.transform.SetPositionAndRotation(at, facing);
            eye.fieldOfView = fov * 0.72f;
            eye.nearClipPlane = 0.02f;
            eye.farClipPlane = 400f;
            eye.allowHDR = true;
            eye.clearFlags = CameraClearFlags.Skybox;
            Camera game = Camera.main;
            if (game != null && game.GetComponent<UnityEngine.Rendering.PostProcessing.PostProcessLayer>() != null)
            {
                UnityEditorInternal.ComponentUtility.CopyComponent(game.GetComponent<UnityEngine.Rendering.PostProcessing.PostProcessLayer>());
                UnityEditorInternal.ComponentUtility.PasteComponentAsNew(eye.gameObject);
                eye.GetComponent<UnityEngine.Rendering.PostProcessing.PostProcessLayer>().volumeTrigger = eye.transform;
            }
            RenderTexture page = new RenderTexture(1280, 800, 24, RenderTextureFormat.ARGB32, RenderTextureReadWrite.sRGB) { antiAliasing = 4 };
            eye.targetTexture = page;
            eye.Render();
            Plane[] sides = GeometryUtility.CalculateFrustumPlanes(eye);
            int triangles = 0, pieces = 0;
            System.Collections.Generic.HashSet<Material> paints = new System.Collections.Generic.HashSet<Material>();
            foreach (MeshRenderer thing in Object.FindObjectsOfType<MeshRenderer>())
            {
                if (!GeometryUtility.TestPlanesAABB(sides, thing.bounds)) continue;
                Mesh mesh = thing.GetComponent<MeshFilter>().sharedMesh;
                for (int i = 0; i < mesh.subMeshCount; i++) triangles += (int)mesh.GetIndexCount(i) / 3;
                pieces += mesh.subMeshCount;
                foreach (Material paint in thing.sharedMaterials) paints.Add(paint);
            }
            Debug.Log("In view, " + name + ": " + triangles / 1000 + "k triangles, " + pieces + " pieces, " + paints.Count + " materials");
            RenderTexture.active = page;
            Texture2D sheet = new Texture2D(page.width, page.height, TextureFormat.RGB24, false);
            sheet.ReadPixels(new Rect(0, 0, page.width, page.height), 0, 0);
            sheet.Apply();
            File.WriteAllBytes("Logs/pictures/" + name + ".jpg", sheet.EncodeToJPG(88));
            RenderTexture.active = null;
            Object.DestroyImmediate(sheet);
            Object.DestroyImmediate(eye.gameObject);
            page.Release();
        }
    }
}
