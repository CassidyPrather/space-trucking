// Compiled and played alone in ClientSim with SDK 3.10.7; not yet with two real players.
//
// Builds the whole grey-box world from code: Tools > Space Trucking > Build
// grey-box scene. Run it again after any change to ShipLayout; it rebuilds from
// nothing, so never hand-edit the scene it makes.

using System;
using System.Collections.Generic;
using System.IO;
using System.Reflection;
using UdonSharp;
using UdonSharp.Compiler;
using UdonSharpEditor;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEditorInternal;
using UnityEngine;
using VRC.SDK3.Components;
using L = Wirenook.SpaceTrucking.ShipLayout;
using R = Wirenook.SpaceTrucking.HaulRules;

namespace Wirenook.SpaceTrucking.Editor
{
    public static class GreyBoxBuilder
    {
        private const string Runtime = "Packages/net.wirenook.space-trucking/Runtime/";
        private const string Output = "Assets/SpaceTrucking/";
        private const string ScenePath = Output + "SpaceTrucking.unity";
        private const string Menu = "Tools/Space Trucking/";

        private const int PickupLayer = 13;

        private static readonly Type[] Behaviours =
        {
            typeof(HaulGame), typeof(CargoGrip), typeof(LongBody), typeof(HaulButton), typeof(HaulView)
        };

        // ---- Entry points ------------------------------------------------------

        [MenuItem(Menu + "Build grey-box scene", false, 0)]
        public static void BuildFromMenu()
        {
            if (EditorApplication.isPlaying)
            {
                EditorUtility.DisplayDialog("Space Trucking", "Leave Play mode first.", "OK");
                return;
            }
            if (!EditorSceneManager.SaveCurrentModifiedScenesIfUserWantsTo()) return;
            string trouble = Build();
            EditorUtility.DisplayDialog("Space Trucking",
                trouble == null ? "Built " + ScenePath + ". Press Play to try it." : trouble, "OK");
        }

        /// <summary>
        /// For an unattended editor: -batchmode -executeMethod
        /// Wirenook.SpaceTrucking.Editor.GreyBoxBuilder.BuildFromCommandLine -quit
        /// </summary>
        public static void BuildFromCommandLine()
        {
            string trouble = Build();
            if (trouble == null) return;
            Debug.LogError("[Space Trucking] " + trouble);
            EditorApplication.Exit(1);
        }

        [MenuItem(Menu + "Practice partner (testing alone)", false, 20)]
        private static void TogglePracticePartner()
        {
            HaulGame game = UnityEngine.Object.FindObjectOfType<HaulGame>();
            if (game == null) return;
            Undo.RecordObject(game, "Practice partner");
            game.practicePartner = !game.practicePartner;
            UdonSharpEditorUtility.CopyProxyToUdon(game);
            EditorUtility.SetDirty(game);
            EditorSceneManager.MarkSceneDirty(game.gameObject.scene);
            Debug.Log("[Space Trucking] Practice partner is " + (game.practicePartner ? "ON" : "off"));
        }

        [MenuItem(Menu + "Practice partner (testing alone)", true)]
        private static bool TogglePracticePartnerChecked()
        {
            HaulGame game = UnityEngine.Object.FindObjectOfType<HaulGame>();
            UnityEditor.Menu.SetChecked(Menu + "Practice partner (testing alone)", game != null && game.practicePartner);
            return game != null && !EditorApplication.isPlaying;
        }

        /// <summary>Returns what went wrong, or null.</summary>
        private static string Build()
        {
            string trouble = PrepareUdon();
            if (trouble != null) return trouble;
            SetUpLayers();
            Directory.CreateDirectory(Output + "Materials");
            Directory.CreateDirectory(Output + "Sounds");
            AssetDatabase.Refresh();

            UnityEngine.SceneManagement.Scene scene =
                EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Single);
            new Yard().Raise();
            List<string> gaps = MissingReferences();
            foreach (string gap in gaps) Debug.LogError("[Space Trucking] Not wired: " + gap);

            EditorSceneManager.SaveScene(scene, ScenePath);
            AssetDatabase.SaveAssets();
            if (gaps.Count > 0) return gaps.Count + " references are missing. The Console lists them.";
            Debug.Log("[Space Trucking] Grey box built: " + ScenePath);
            return null;
        }

        // ---- UdonSharp -----------------------------------------------------------

        /// <summary>
        /// UdonSharp needs an asset beside each behaviour and one for the assembly.
        /// They are made here because their format belongs to the installed SDK.
        /// </summary>
        private static string PrepareUdon()
        {
            string assembly = Runtime + "Wirenook.SpaceTrucking.Runtime.asset";
            if (AssetDatabase.LoadAssetAtPath<UdonSharpAssemblyDefinition>(assembly) == null)
            {
                UdonSharpAssemblyDefinition definition = ScriptableObject.CreateInstance<UdonSharpAssemblyDefinition>();
                definition.sourceAssembly = AssetDatabase.LoadAssetAtPath<AssemblyDefinitionAsset>(
                    Runtime + "Wirenook.SpaceTrucking.Runtime.asmdef");
                if (definition.sourceAssembly == null) return "The Runtime asmdef is missing.";
                AssetDatabase.CreateAsset(definition, assembly);
            }

            foreach (Type type in Behaviours)
            {
                string path = Runtime + type.Name + ".asset";
                UdonSharpProgramAsset program = AssetDatabase.LoadAssetAtPath<UdonSharpProgramAsset>(path);
                if (program == null)
                {
                    MonoScript script = AssetDatabase.LoadAssetAtPath<MonoScript>(Runtime + type.Name + ".cs");
                    if (script == null) return type.Name + ".cs is missing.";
                    program = ScriptableObject.CreateInstance<UdonSharpProgramAsset>();
                    program.sourceCsScript = script;
                    AssetDatabase.CreateAsset(program, path);
                }
                // UdonSharp's upgrader stamps new assets on the next editor update, too
                // late for this build: CopyProxyToUdon throws on an unstamped one.
                program.ScriptVersion = UdonSharpProgramVersion.CurrentVersion;
            }
            AssetDatabase.SaveAssets();
            AssetDatabase.Refresh();

            UdonSharpCompilerV1.CompileSync();
            return UdonSharpProgramAsset.AnyUdonSharpScriptHasError()
                ? "UdonSharp could not compile. The Console says where."
                : null;
        }

        /// <summary>The SDK's own layer names and collision matrix, without opening its control panel.</summary>
        private static void SetUpLayers()
        {
            Type sdk = FindType("UpdateLayers");
            foreach (string step in new[] { "SetupEditorLayers", "SetupCollisionLayerMatrix" })
            {
                MethodInfo method = sdk == null ? null
                    : sdk.GetMethod(step, BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Static);
                if (method != null && method.GetParameters().Length == 0)
                {
                    method.Invoke(null, null);
                    continue;
                }
                Debug.LogWarning("[Space Trucking] Could not run the SDK's " + step
                    + ". If its Control Panel offers to set up layers, let it, or crates will shove players.");
            }
        }

        // ---- Checks -----------------------------------------------------------------

        /// <summary>Every public reference on every behaviour must be filled in, bar the ones that may be empty.</summary>
        private static List<string> MissingReferences()
        {
            List<string> gaps = new List<string>();
            foreach (UdonSharpBehaviour behaviour in UnityEngine.Object.FindObjectsOfType<UdonSharpBehaviour>(true))
            {
                foreach (FieldInfo field in behaviour.GetType().GetFields(BindingFlags.Public | BindingFlags.Instance))
                {
                    string name = behaviour.name + "." + behaviour.GetType().Name + "." + field.Name;
                    if (field.DeclaringType != behaviour.GetType()) continue;
                    if (field.Name == "other" && !R.IsLong(((CargoGrip)behaviour).piece)) continue;
                    object value = field.GetValue(behaviour);
                    if (typeof(UnityEngine.Object).IsAssignableFrom(field.FieldType))
                    {
                        if (value as UnityEngine.Object == null) gaps.Add(name);
                    }
                    else if (value is UnityEngine.Object[] many)
                    {
                        if (many.Length == 0) gaps.Add(name + " is empty");
                        for (int i = 0; i < many.Length; i++)
                        {
                            if (many[i] == null) gaps.Add(name + "[" + i + "]");
                        }
                    }
                }
            }
            return gaps;
        }

        internal static Type FindType(string name)
        {
            foreach (Assembly assembly in AppDomain.CurrentDomain.GetAssemblies())
            {
                Type type = assembly.GetType(name);
                if (type != null) return type;
            }
            return null;
        }

        /// <summary>
        /// Sets a field or property whose exact name depends on the SDK version. A
        /// miss is a warning rather than a compile error.
        /// </summary>
        internal static void Put(object target, object value, params string[] names)
        {
            foreach (string name in names)
            {
                PropertyInfo property = target.GetType().GetProperty(name);
                if (property != null && property.CanWrite)
                {
                    property.SetValue(target, value);
                    return;
                }
                FieldInfo field = target.GetType().GetField(name);
                if (field != null)
                {
                    field.SetValue(target, value);
                    return;
                }
            }
            Debug.LogWarning("[Space Trucking] " + target.GetType().Name + " has no " + names[0] + "; left as it was.");
        }

        // ---- The shapes -----------------------------------------------------------------

        /// <summary>Holds everything half-built while one scene goes up.</summary>
        private class Yard
        {
            private Material _hull, _floor, _rack, _dark, _white, _amber, _cold, _glow, _trouble, _quay, _den;
            private Material _brick, _bottle, _ice, _leaf, _rust, _gilt, _prize;

            private Transform _ship;
            private HaulGame _game;
            private HaulView _view;
            private readonly List<CargoGrip> _grips = new List<CargoGrip>();

            public void Raise()
            {
                MixPaint();
                _ship = new GameObject("Ship").transform;

                GameObject haul = new GameObject("Haul");
                haul.transform.SetParent(_ship, false);
                _game = haul.AddUdonSharpComponent<HaulGame>();
                GameObject eyes = new GameObject("View");
                eyes.transform.SetParent(_ship, false);
                _view = eyes.AddUdonSharpComponent<HaulView>();
                _game.view = _view;
                _view.game = _game;

                BuildHull();
                BuildCabin();
                BuildRack();
                BuildQuay();
                BuildTrader();
                BuildCargo();
                BuildSounds();
                BuildBeacon();
                BuildWorld();

                _view.grips = _grips.ToArray();
                foreach (UdonSharpBehaviour b in UnityEngine.Object.FindObjectsOfType<UdonSharpBehaviour>(true))
                {
                    UdonSharpEditorUtility.CopyProxyToUdon(b);
                    EditorUtility.SetDirty(b);
                }
            }

            // One plain palette. Amber means one thing only: put your hand here.
            private void MixPaint()
            {
                _hull = Paint("Hull", 0.50f, 0.52f, 0.54f);
                _floor = Paint("Floor", 0.30f, 0.31f, 0.33f);
                _rack = Paint("Rack", 0.68f, 0.69f, 0.70f);
                _dark = Paint("Dark", 0.10f, 0.10f, 0.12f);
                _white = Paint("White", 0.92f, 0.92f, 0.90f);
                _amber = Paint("Amber", 1.00f, 0.65f, 0.10f);
                _cold = Paint("Cold", 0.62f, 0.80f, 0.90f);
                _glow = Paint("Glow", 0.95f, 0.97f, 1.00f, 1.0f);
                _trouble = Paint("Trouble", 0.75f, 0.16f, 0.12f, 0.5f);
                _quay = Paint("Quay", 0.58f, 0.54f, 0.47f);
                _den = Paint("Den", 0.38f, 0.33f, 0.40f);
                _brick = Paint("Rations", 0.66f, 0.42f, 0.33f);
                _bottle = Paint("Gas", 0.45f, 0.55f, 0.40f);
                _ice = Paint("Cryo", 0.45f, 0.68f, 0.86f);
                _leaf = Paint("Seedlings", 0.36f, 0.60f, 0.32f);
                _rust = Paint("Scrap", 0.47f, 0.40f, 0.36f);
                _gilt = Paint("Idol", 0.80f, 0.68f, 0.36f);
                _prize = Paint("Prize", 0.72f, 0.46f, 0.66f);
            }

            private static Material Paint(string name, float r, float g, float b, float glow = 0f)
            {
                string path = Output + "Materials/" + name + ".mat";
                Material paint = AssetDatabase.LoadAssetAtPath<Material>(path);
                if (paint == null)
                {
                    paint = new Material(Shader.Find("Standard"));
                    AssetDatabase.CreateAsset(paint, path);
                }
                Color colour = new Color(r, g, b);
                paint.color = colour;
                paint.SetFloat("_Glossiness", 0.1f);
                if (glow > 0f)
                {
                    paint.EnableKeyword("_EMISSION");
                    paint.SetColor("_EmissionColor", colour * glow);
                }
                EditorUtility.SetDirty(paint);
                return paint;
            }

            private static GameObject Shape(PrimitiveType type, Transform parent, string name,
                Vector3 at, Vector3 size, Material paint, bool solid)
            {
                GameObject shape = GameObject.CreatePrimitive(type);
                shape.name = name;
                shape.transform.SetParent(parent, false);
                shape.transform.localPosition = at;
                shape.transform.localScale = size;
                shape.GetComponent<Renderer>().sharedMaterial = paint;
                if (!solid) UnityEngine.Object.DestroyImmediate(shape.GetComponent<Collider>());
                return shape;
            }

            private static GameObject Box(Transform parent, string name, Vector3 at, Vector3 size, Material paint, bool solid = false)
            {
                return Shape(PrimitiveType.Cube, parent, name, at, size, paint, solid);
            }

            private static GameObject Ball(Transform parent, string name, Vector3 at, float size, Material paint)
            {
                return Shape(PrimitiveType.Sphere, parent, name, at, Vector3.one * size, paint, false);
            }

            /// <summary>An upright cylinder. Unity's is two units tall, hence the half.</summary>
            private static GameObject Post(Transform parent, string name, Vector3 at, float width, float height, Material paint)
            {
                return Shape(PrimitiveType.Cylinder, parent, name, at, new Vector3(width, height * 0.5f, width), paint, false);
            }

            private static Transform Spot(Transform parent, string name, Vector3 at, float yaw = 0f)
            {
                Transform spot = new GameObject(name).transform;
                spot.SetParent(parent, false);
                spot.localPosition = at;
                spot.localRotation = Quaternion.Euler(0f, yaw, 0f);
                return spot;
            }

            /// <summary>
            /// Stops people walking into shelves. The planks themselves are not solid: a
            /// standing player looks down at the lower shelf past the edge of the upper one,
            /// and anything solid there stops their hand. This sits behind the goods instead.
            /// </summary>
            private static void KeepOut(Transform parent, float shelfX, float z, float length)
            {
                float behind = shelfX + Mathf.Sign(shelfX) * 0.14f;
                BoxCollider stop = Spot(parent, "Keep out", new Vector3(behind, 0.7f, z)).gameObject.AddComponent<BoxCollider>();
                stop.size = new Vector3(0.24f, 1.4f, length);
            }

            /// <summary>The twelve edges of a box, for outlines you can see through.</summary>
            private static void Edges(Transform parent, Vector3 size, float thick, Material paint)
            {
                for (int a = -1; a <= 1; a += 2)
                {
                    for (int b = -1; b <= 1; b += 2)
                    {
                        Box(parent, "x", new Vector3(0, a * size.y / 2, b * size.z / 2), new Vector3(size.x, thick, thick), paint);
                        Box(parent, "y", new Vector3(a * size.x / 2, 0, b * size.z / 2), new Vector3(thick, size.y, thick), paint);
                        Box(parent, "z", new Vector3(a * size.x / 2, b * size.y / 2, 0), new Vector3(thick, thick, size.z), paint);
                    }
                }
            }

            private static void Lamp(Transform parent, Vector3 at, float range, float strength)
            {
                Light light = new GameObject("Light").AddComponent<Light>();
                light.transform.SetParent(parent, false);
                light.transform.localPosition = at;
                light.type = LightType.Point;
                light.range = range;
                light.intensity = strength;
                light.shadows = LightShadows.None;
            }

            // ---- Hull ----------------------------------------------------------------

            private void BuildHull()
            {
                Transform hull = Spot(_ship, "Hull", Vector3.zero);
                float w = 2 * L.HALF_WIDTH;
                float mid = L.BAY_END / 2;
                float h = L.HEIGHT;
                Box(hull, "Floor", new Vector3(0, -0.05f, mid), new Vector3(w + 0.2f, 0.1f, L.BAY_END), _floor, true);
                Box(hull, "Ceiling", new Vector3(0, h + 0.05f, mid), new Vector3(w + 0.2f, 0.1f, L.BAY_END), _hull, true);
                Box(hull, "Wall left", new Vector3(-L.HALF_WIDTH - 0.05f, h / 2, mid), new Vector3(0.1f, h, L.BAY_END), _hull, true);
                Box(hull, "Wall front", new Vector3(0, h / 2, -0.05f), new Vector3(w + 0.2f, h, 0.1f), _hull, true);

                // The right wall has a window along the bay, at a height for both eyes.
                float x = L.HALF_WIDTH + 0.05f;
                const float from = 4.3f, to = 7.1f, sill = 1.0f, head = 1.9f;
                Box(hull, "Wall right fore", new Vector3(x, h / 2, from / 2), new Vector3(0.1f, h, from), _hull, true);
                Box(hull, "Wall right aft", new Vector3(x, h / 2, (to + L.BAY_END) / 2), new Vector3(0.1f, h, L.BAY_END - to), _hull, true);
                Box(hull, "Wall right sill", new Vector3(x, sill / 2, (from + to) / 2), new Vector3(0.1f, sill, to - from), _hull, true);
                Box(hull, "Wall right head", new Vector3(x, (head + h) / 2, (from + to) / 2), new Vector3(0.1f, h - head, to - from), _hull, true);
                BoxCollider glass = Spot(hull, "Window", new Vector3(x, (sill + head) / 2, (from + to) / 2)).gameObject.AddComponent<BoxCollider>();
                glass.size = new Vector3(0.1f, head - sill, to - from);

                Transform stars = Spot(_ship, "Stars", new Vector3(4f, 0, 0));
                System.Random sky = new System.Random(1);
                for (int i = 0; i < 24; i++)
                {
                    // Twice, six metres apart, so the loop has no seam.
                    Vector3 at = new Vector3((float)sky.NextDouble() * 3f, (float)sky.NextDouble() * 4f - 0.5f, (float)sky.NextDouble() * 6f);
                    for (int copy = -1; copy <= 1; copy++) Box(stars, "Star", at + Vector3.forward * (copy * 6f), Vector3.one * 0.03f, _glow);
                }
                _view.stars = stars;

                // A frame between cabin and bay, open enough for two and a crate.
                Box(hull, "Rib left", new Vector3(-L.HALF_WIDTH + 0.1f, h / 2, L.CABIN_END), new Vector3(0.2f, h, 0.15f), _rack, true);
                Box(hull, "Rib right", new Vector3(L.HALF_WIDTH - 0.1f, h / 2, L.CABIN_END), new Vector3(0.2f, h, 0.15f), _rack, true);

                BuildDoorWall(hull, "Aft", _hull, L.HALF_WIDTH);
                _game.doorway = Spot(_ship, "Doorway", new Vector3(0, 0, L.BAY_END + 0.1f));
                GameObject shutter = Box(_ship, "Shutter", new Vector3(0, L.DOOR_HEIGHT / 2, L.BAY_END + 0.05f),
                    new Vector3(2 * L.DOOR_HALF_WIDTH, L.DOOR_HEIGHT, 0.08f), _dark, true);
                shutter.SetActive(false);
                _view.shutter = shutter;
                _view.aboard = Spot(_ship, "Aboard", new Vector3(0.35f, 0, 6.2f), 180f);

                Transform lamp = Spot(_ship, "Hanging lamp", new Vector3(0.3f, h, 5.6f));
                Box(lamp, "Cord", new Vector3(0, -0.12f, 0), new Vector3(0.02f, 0.24f, 0.02f), _dark);
                Post(lamp, "Shade", new Vector3(0, -0.28f, 0), 0.3f, 0.1f, _white);
                Lamp(lamp, new Vector3(0, -0.4f, 0), 6f, 1.3f);
                _view.lamp = lamp;
            }

            private void BuildDoorWall(Transform parent, string name, Material paint, float halfWidth)
            {
                float side = halfWidth + 0.1f - L.DOOR_HALF_WIDTH;
                float x = L.DOOR_HALF_WIDTH + side / 2;
                float z = L.BAY_END + 0.05f;
                Box(parent, name + " wall left", new Vector3(-x, L.HEIGHT / 2, z), new Vector3(side, L.HEIGHT, 0.1f), paint, true);
                Box(parent, name + " wall right", new Vector3(x, L.HEIGHT / 2, z), new Vector3(side, L.HEIGHT, 0.1f), paint, true);
                Box(parent, name + " lintel", new Vector3(0, (L.DOOR_HEIGHT + L.HEIGHT) / 2, z),
                    new Vector3(2 * L.DOOR_HALF_WIDTH, L.HEIGHT - L.DOOR_HEIGHT, 0.1f), paint, true);
            }

            // ---- Cabin ----------------------------------------------------------------

            private void BuildCabin()
            {
                Transform cabin = Spot(_ship, "Cabin", Vector3.zero);
                Lamp(cabin, new Vector3(0, 2.2f, 1.6f), 5f, 1.1f);
                BuildScope(cabin);
                BuildLever(cabin);
                BuildTrack(cabin);

                _game.shelves = new Transform[R.PRIZES];
                for (int i = 0; i < R.PRIZES; i++)
                {
                    Vector3 at = new Vector3(L.SHELF_X, L.SHELF_Y, L.ShelfZ(i));
                    _game.shelves[i] = Spot(cabin, "Shelf " + i, at, -90f);
                    Box(cabin, "Bracket", at + new Vector3(0.02f, -0.2f, 0), new Vector3(0.32f, 0.03f, 0.42f), _rack);
                    // A flat black gap in the shape of the thing that belongs there.
                    Transform gap = Spot(cabin, "Gap " + i, new Vector3(L.HALF_WIDTH - 0.02f, L.SHELF_Y, L.ShelfZ(i)), -90f);
                    PrizeModel(gap, i, _dark, _dark);
                    gap.localScale = new Vector3(1.1f, 1.1f, 0.05f);
                }
            }

            private void BuildScope(Transform cabin)
            {
                Transform booth = Spot(cabin, "Scope", new Vector3(L.SCOPE_X, 0, 0));
                float h = L.SCOPE_TOP - L.SCOPE_BOTTOM;
                float midY = (L.SCOPE_TOP + L.SCOPE_BOTTOM) / 2;
                float d = L.SCOPE_DEPTH;
                float x = L.SCOPE_HALF_WIDTH;
                Box(booth, "Cheek left", new Vector3(-x, midY, d / 2), new Vector3(0.04f, h, d), _dark, true);
                Box(booth, "Cheek right", new Vector3(x, midY, d / 2), new Vector3(0.04f, h, d), _dark, true);
                Box(booth, "Desk", new Vector3(0, L.SCOPE_BOTTOM - 0.02f, d / 2), new Vector3(2 * x, 0.04f, d), _dark, true);
                Box(booth, "Lid", new Vector3(0, L.SCOPE_TOP + 0.02f, d / 2), new Vector3(2 * x, 0.04f, d), _dark, true);
                Box(booth, "Back", new Vector3(0, midY, 0.02f), new Vector3(2 * x, h, 0.02f), _den);
                Box(booth, "Leg", new Vector3(0, L.SCOPE_BOTTOM / 2, 0.12f), new Vector3(0.2f, L.SCOPE_BOTTOM, 0.2f), _rack, true);
                Lamp(booth, new Vector3(0, L.SCOPE_TOP - 0.1f, d * 0.6f), 1.0f, 0.8f);

                // Rungs to read the heights against, and the trader's eyes at the top.
                Transform stage = Spot(booth, "Stage", new Vector3(0, L.SCOPE_BOTTOM + 0.09f, 0.16f));
                for (int step = 0; step <= 3; step++)
                {
                    Box(stage, "Rung", new Vector3(0, step * 0.15f - 0.075f, -0.09f), new Vector3(2 * x - 0.06f, 0.012f, 0.03f), _white);
                }
                Ball(stage, "Eye", new Vector3(-0.07f, 0.60f, -0.06f), 0.09f, _glow);
                Ball(stage, "Eye", new Vector3(0.07f, 0.60f, -0.06f), 0.09f, _glow);
                Ball(stage, "Pupil", new Vector3(-0.07f, 0.585f, -0.01f), 0.04f, _dark);
                Ball(stage, "Pupil", new Vector3(0.07f, 0.585f, -0.01f), 0.04f, _dark);

                _view.scopeKinds = new Transform[R.KINDS];
                for (int k = 0; k < R.KINDS; k++)
                {
                    Transform puppet = Spot(stage, "Puppet " + k, new Vector3(-0.32f + k * 0.128f, 0, 0));
                    Transform model = Spot(puppet, "Model", Vector3.zero, k >= R.SCRAP ? 60f : 0f);
                    GoodModel(model, k);
                    model.localScale = Vector3.one * (k >= R.SCRAP ? 0.14f : 0.24f);
                    _view.scopeKinds[k] = puppet;
                }

                Transform cue = Spot(booth, "Look here", new Vector3(0, L.SCOPE_TOP + 0.18f, d + 0.02f));
                Shape(PrimitiveType.Sphere, cue, "White", Vector3.zero, new Vector3(0.26f, 0.14f, 0.03f), _glow, false);
                Shape(PrimitiveType.Sphere, cue, "Pupil", new Vector3(0, 0, 0.015f), new Vector3(0.09f, 0.09f, 0.03f), _dark, false);
                _view.scopeCue = cue;
            }

            private void BuildLever(Transform cabin)
            {
                Transform stand = Spot(cabin, "Lever", new Vector3(L.LEVER_X, 0, L.LEVER_Z));
                Box(stand, "Pedestal", new Vector3(0, 0.36f, 0), new Vector3(0.28f, 0.72f, 0.28f), _rack, true);
                Transform press = Spot(stand, "Press", new Vector3(0, L.LEVER_Y - 0.05f, 0));
                press.gameObject.AddComponent<BoxCollider>().size = new Vector3(0.3f, 0.5f, 0.45f);
                _view.leverButton = Button(press.gameObject, 0, 0);

                Transform pivot = Spot(stand, "Pivot", new Vector3(0, L.LEVER_Y - 0.28f, 0));
                Box(pivot, "Shaft", new Vector3(0, 0.14f, 0), new Vector3(0.04f, 0.28f, 0.04f), _dark);
                Ball(pivot, "Knob", new Vector3(0, 0.30f, 0), 0.12f, _amber);
                _view.lever = pivot;

                _view.countdown = new GameObject[R.COUNTDOWN_SECONDS];
                for (int i = 0; i < R.COUNTDOWN_SECONDS; i++)
                {
                    Vector3 at = new Vector3(L.LEVER_X - 0.24f + i * 0.12f, 1.52f, 0.02f);
                    Ball(cabin, "Socket", at, 0.07f, _dark);
                    GameObject bulb = Ball(cabin, "Bulb " + i, at + Vector3.forward * 0.02f, 0.08f, _glow);
                    bulb.SetActive(false);
                    _view.countdown[i] = bulb;
                }
            }

            /// <summary>The flight as a bead on a wire, with a bump where each jolt will come.</summary>
            private void BuildTrack(Transform cabin)
            {
                const float y = 1.95f, z = 0.05f, from = -0.2f, to = 1.35f;
                Box(cabin, "Wire", new Vector3((from + to) / 2, y, z), new Vector3(to - from, 0.015f, 0.015f), _rack);
                Ball(cabin, "Origin", new Vector3(from, y, z), 0.12f, _quay);
                Ball(cabin, "Destination", new Vector3(to, y, z), 0.18f, _den);
                for (int i = 1; i <= R.JOLTS_PER_FLIGHT; i++)
                {
                    float x = Mathf.Lerp(from, to, i / (R.JOLTS_PER_FLIGHT + 1f));
                    GameObject bump = Box(cabin, "Bump " + i, new Vector3(x, y, z), new Vector3(0.07f, 0.07f, 0.03f), _trouble);
                    bump.transform.localRotation = Quaternion.Euler(0, 0, 45f);
                }
                _view.trackStart = Spot(cabin, "Track start", new Vector3(from, y, z + 0.05f));
                _view.trackEnd = Spot(cabin, "Track end", new Vector3(to, y, z + 0.05f));
                Transform bead = Spot(cabin, "Ship bead", new Vector3(from, y, z + 0.05f));
                Box(bead, "Body", Vector3.zero, new Vector3(0.11f, 0.05f, 0.04f), _white);
                Box(bead, "Fin", new Vector3(-0.04f, 0.04f, 0), new Vector3(0.03f, 0.05f, 0.03f), _white);
                _view.shipMarker = bead;
            }

            // ---- Bay --------------------------------------------------------------------

            private void BuildRack()
            {
                Transform rack = Spot(_ship, "Rack", Vector3.zero);
                _game.cells = new Transform[R.CELLS];
                _view.cellGood = new GameObject[R.CELLS];
                _view.cellBad = new GameObject[R.CELLS];
                float length = R.COLUMNS * L.CELL_PITCH;
                float midZ = (L.CellZ(0) + L.CellZ(R.COLUMNS - 1)) / 2;
                foreach (int row in new[] { 0, R.COLUMNS })
                {
                    float top = L.CellY(row) - L.CRATE / 2;
                    Box(rack, "Plank", new Vector3(L.CellX(), top - 0.03f, midZ), new Vector3(L.RACK_DEPTH, 0.04f, length), _rack);
                }
                KeepOut(rack, L.CellX(), midZ, length);
                for (int i = 0; i <= R.COLUMNS; i++)
                {
                    // Uprights at the back only: a long piece has to lie across two cells.
                    float z = L.CellZ(0) + L.CELL_PITCH / 2 - i * L.CELL_PITCH;
                    Box(rack, "Upright", new Vector3(-L.HALF_WIDTH + 0.02f, 0.65f, z), new Vector3(0.04f, 1.3f, 0.05f), _rack);
                }
                // The cold end: pale fins from floor to top, a shape as well as a colour.
                for (int i = 0; i < 6; i++)
                {
                    Box(rack, "Fin", new Vector3(-L.HALF_WIDTH + 0.04f, 0.72f, L.CellZ(0) - 0.25f + i * 0.1f), new Vector3(0.08f, 1.2f, 0.03f), _cold);
                }
                Box(rack, "Cold plate", new Vector3(L.CellX(), 0.72f, L.CellZ(0) + L.CELL_PITCH / 2 + 0.02f), new Vector3(L.RACK_DEPTH, 1.2f, 0.03f), _cold);

                float front = L.CellX() + L.RACK_DEPTH / 2 + 0.02f;
                for (int c = 0; c < R.CELLS; c++)
                {
                    Vector3 at = new Vector3(L.CellX(), L.CellY(c), L.CellZ(c));
                    _game.cells[c] = Spot(rack, "Cell " + c, at, 90f);

                    GameObject good = Spot(rack, "Good " + c, new Vector3(front, at.y, at.z)).gameObject;
                    const float r = 0.24f, t = 0.025f;
                    Box(good.transform, "Top", new Vector3(0, r, 0), new Vector3(t, t, 2 * r), _glow);
                    Box(good.transform, "Bottom", new Vector3(0, -r, 0), new Vector3(t, t, 2 * r), _glow);
                    Box(good.transform, "Side", new Vector3(0, 0, r), new Vector3(t, 2 * r, t), _glow);
                    Box(good.transform, "Side", new Vector3(0, 0, -r), new Vector3(t, 2 * r, t), _glow);
                    good.SetActive(false);
                    _view.cellGood[c] = good;

                    GameObject bad = Spot(rack, "Bad " + c, new Vector3(front, at.y, at.z)).gameObject;
                    foreach (float tilt in new[] { 45f, -45f })
                    {
                        Box(bad.transform, "Bar", Vector3.zero, new Vector3(t, 0.5f, 0.05f), _trouble)
                            .transform.localRotation = Quaternion.Euler(tilt, 0, 0);
                    }
                    bad.SetActive(false);
                    _view.cellBad[c] = bad;
                }

                Transform crate = Spot(_ship, "Ghost crate", Vector3.zero);
                Edges(crate, Vector3.one * (L.CRATE + 0.04f), 0.015f, _glow);
                Transform beam = Spot(_ship, "Ghost long", Vector3.zero);
                Edges(beam, new Vector3(L.LONG_LENGTH + 0.04f, L.LONG_GIRTH + 0.04f, L.LONG_GIRTH + 0.04f), 0.015f, _glow);
                crate.gameObject.SetActive(false);
                beam.gameObject.SetActive(false);
                _view.ghostCrate = crate;
                _view.ghostLong = beam;
            }

            // ---- Rooms that call ------------------------------------------------------------

            private Transform BuildRoom(string name, Material paint)
            {
                Transform room = Spot(_ship, name, Vector3.zero);
                float w = 2 * L.ROOM_HALF_WIDTH;
                float from = L.BAY_END + 0.1f;
                float length = L.ROOM_END - from;
                float mid = (L.ROOM_END + from) / 2;
                float h = L.HEIGHT;
                Box(room, "Floor", new Vector3(0, -0.05f, mid), new Vector3(w + 0.2f, 0.1f, length), _floor, true);
                Box(room, "Ceiling", new Vector3(0, h + 0.05f, mid), new Vector3(w + 0.2f, 0.1f, length), paint, true);
                Box(room, "Wall left", new Vector3(-L.ROOM_HALF_WIDTH - 0.05f, h / 2, mid), new Vector3(0.1f, h, length), paint, true);
                Box(room, "Wall right", new Vector3(L.ROOM_HALF_WIDTH + 0.05f, h / 2, mid), new Vector3(0.1f, h, length), paint, true);
                Box(room, "Wall far", new Vector3(0, h / 2, L.ROOM_END + 0.05f), new Vector3(w + 0.2f, h, 0.1f), paint, true);
                // The room is wider than the ship, so close the corners beside the door.
                float side = L.ROOM_HALF_WIDTH - L.HALF_WIDTH;
                foreach (int s in new[] { -1, 1 })
                {
                    Box(room, "Shoulder", new Vector3(s * (L.HALF_WIDTH + 0.1f + side / 2), h / 2, from - 0.05f), new Vector3(side, h, 0.1f), paint, true);
                }
                Lamp(room, new Vector3(0, 2.2f, mid - 1.2f), 6f, 1.1f);
                Lamp(room, new Vector3(0, 2.2f, mid + 1.4f), 6f, 1.1f);
                return room;
            }

            private void BuildQuay()
            {
                Transform quay = BuildRoom("Quay", _quay);
                _view.quay = quay.gameObject;
                _view.atDock = Spot(_ship, "Beacon at dock", new Vector3(0, 1.3f, 9.6f));

                // Outside the quay's own object: the anchors must outlive it.
                _game.dock = new Transform[R.GOODS];
                Transform places = Spot(_ship, "Dock places", Vector3.zero);
                for (int p = 0; p < R.GOODS; p++)
                {
                    bool isLong = R.IsLong(p);
                    Vector3 at = new Vector3(L.DockX(p), L.DockY(p), L.DockZ(p));
                    _game.dock[p] = Spot(places, "Dock " + p, at, isLong ? 90f : 0f);
                    float under = (isLong ? L.LONG_GIRTH : L.CRATE) / 2 + 0.03f;
                    float length = isLong ? L.LONG_LENGTH + 0.1f : L.CELL_PITCH;
                    Box(quay, "Plank", at + Vector3.down * under, new Vector3(0.5f, 0.04f, length), _rack);
                    KeepOut(quay, at.x, at.z, length);
                }
            }

            private void BuildTrader()
            {
                Transform den = BuildRoom("Trader", _den);
                _view.trader = den.gameObject;
                Transform places = Spot(_ship, "Trader places", Vector3.zero);

                _game.tray = new Transform[R.TRAY_SPOTS];
                for (int i = 0; i < R.TRAY_SPOTS; i++)
                {
                    float z = L.TrayZ(i);
                    Box(den, "Pallet", new Vector3(0, L.PALLET_TOP / 2, z), new Vector3(2 * L.PALLET_HALF_WIDTH, L.PALLET_TOP, L.PALLET_DEPTH), _rack, true);
                    Box(den, "Mark", new Vector3(0, L.PALLET_TOP + 0.005f, z), new Vector3(0.44f, 0.01f, 0.44f), _white);
                    _game.tray[i] = Spot(places, "Tray " + i, new Vector3(0, L.TrayY(), z));
                }

                float depth = L.ROOM_END - L.COUNTER_FRONT;
                Box(den, "Counter", new Vector3(0, L.COUNTER_TOP / 2, L.COUNTER_FRONT + depth / 2),
                    new Vector3(2 * L.ROOM_HALF_WIDTH, L.COUNTER_TOP, depth), _rack, true);

                _game.stands = new Transform[R.PRIZES];
                _view.prizeButtons = new HaulButton[R.PRIZES];
                for (int i = 0; i < R.PRIZES; i++)
                {
                    Vector3 at = new Vector3(L.StandX(i), L.PAN_Y, 12.85f);
                    _game.stands[i] = Spot(places, "Stand " + i, at, 180f);
                    Post(den, "Plinth", new Vector3(at.x, L.COUNTER_TOP + 0.02f, at.z), 0.34f, 0.04f, _amber);
                    Transform press = Spot(den, "Pick prize " + i, at);
                    press.gameObject.AddComponent<BoxCollider>().size = Vector3.one * 0.42f;
                    _view.prizeButtons[i] = Button(press.gameObject, 2, i);
                }
                _game.pan = Spot(places, "Pan", new Vector3(0, L.PAN_Y, L.PAN_Z), 180f);
                Post(den, "Pan plate", new Vector3(0, L.COUNTER_TOP + 0.02f, L.PAN_Z), 0.44f, 0.04f, _white);
                _view.atPrizes = Spot(_ship, "Beacon at prizes", new Vector3(1.45f, 1.2f, 12.7f));
                _view.atBay = Spot(_ship, "Beacon at bay", new Vector3(-0.9f, 1.3f, 6.2f));

                BuildBalance(den);

                Transform bell = Spot(den, "Bell", new Vector3(L.BELL_X, L.BELL_Y, 12.62f));
                bell.gameObject.AddComponent<BoxCollider>().size = new Vector3(0.24f, 0.36f, 0.24f);
                Post(bell, "Base", new Vector3(0, -0.16f, 0), 0.22f, 0.04f, _dark);
                Ball(bell, "Dome", new Vector3(0, -0.10f, 0), 0.18f, _white);
                Ball(bell, "Button", new Vector3(0, 0.02f, 0), 0.07f, _amber);
                _view.bellButton = Button(bell.gameObject, 1, 0);
                GameObject ring = Spot(den, "Bell ready", bell.localPosition + Vector3.up * 0.02f).gameObject;
                Edges(ring.transform, new Vector3(0.3f, 0.36f, 0.3f), 0.02f, _glow);
                ring.SetActive(false);
                _view.bellCue = ring;

                // Somebody is home.
                Box(den, "Trader hood", new Vector3(-0.62f, 1.15f, 13.0f), new Vector3(0.42f, 0.7f, 0.25f), _dark);
                Ball(den, "Trader eye", new Vector3(-0.70f, 1.30f, 12.87f), 0.10f, _glow);
                Ball(den, "Trader eye", new Vector3(-0.54f, 1.30f, 12.87f), 0.10f, _glow);
            }

            /// <summary>Your offer on the left, their prize on the right. Level is a fair price.</summary>
            private void BuildBalance(Transform den)
            {
                Vector3 top = new Vector3(0, 1.95f, 13.0f);
                Box(den, "Column", new Vector3(0, 1.38f, 13.05f), new Vector3(0.06f, 1.16f, 0.06f), _white);
                Box(den, "Level mark left", top + new Vector3(-0.78f, 0, 0.12f), new Vector3(0.14f, 0.02f, 0.02f), _glow);
                Box(den, "Level mark right", top + new Vector3(0.78f, 0, 0.12f), new Vector3(0.14f, 0.02f, 0.02f), _glow);
                Transform beam = Spot(den, "Beam", top);
                Box(beam, "Arm", Vector3.zero, new Vector3(1.4f, 0.05f, 0.05f), _white);
                foreach (int side in new[] { -1, 1 })
                {
                    Box(beam, "String", new Vector3(side * 0.66f, -0.14f, 0), new Vector3(0.01f, 0.28f, 0.01f), _white);
                    Post(beam, "Dish", new Vector3(side * 0.66f, -0.29f, 0), 0.32f, 0.02f, _white);
                }
                Box(beam, "Your crate", new Vector3(-0.66f, -0.21f, 0), Vector3.one * 0.13f, _brick);
                Ball(beam, "Their prize", new Vector3(0.66f, -0.21f, 0), 0.14f, _prize);
                _view.beam = beam;
            }

            // ---- Cargo -------------------------------------------------------------------------

            private void BuildCargo()
            {
                Transform cargo = Spot(_ship, "Cargo", Vector3.zero);
                _view.bodies = new GameObject[R.PIECES];
                _view.scuffs = new GameObject[R.GOODS];
                _view.ruins = new GameObject[R.GOODS];
                string[] kinds = { "Rations", "Gas", "Cryo", "Seedlings", "Scrap", "Idol" };

                for (int p = 0; p < R.PIECES; p++)
                {
                    bool prize = R.IsPrize(p);
                    string name = prize ? "Prize " + (p - R.GOODS) : kinds[R.KindOf(p)] + " " + p % 2;
                    Transform start = prize ? _game.stands[p - R.GOODS] : _game.dock[p];
                    if (R.IsLong(p)) BuildLong(cargo, p, name, start);
                    else BuildCrate(cargo, p, name, start);
                }
            }

            private void BuildCrate(Transform cargo, int p, string name, Transform start)
            {
                bool prize = R.IsPrize(p);
                CargoGrip grip = Grip(cargo, name, p, 0, start.position, start.rotation, Vector3.one * (L.CRATE + 0.02f));
                Transform model = Spot(grip.transform, "Model", Vector3.zero);
                if (prize)
                {
                    PrizeModel(model, p - R.GOODS, _prize, _white);
                }
                else
                {
                    GoodModel(model, R.KindOf(p));
                    Damage(model, p, new Vector3(L.CRATE, L.CRATE, L.CRATE));
                    foreach (int side in new[] { -1, 1 })
                    {
                        Box(model, "Handle", new Vector3(side * 0.205f, 0.06f, 0), new Vector3(0.03f, 0.05f, 0.18f), _amber);
                    }
                }
                _view.bodies[p] = model.gameObject;
            }

            private void BuildLong(Transform cargo, int p, string name, Transform start)
            {
                // Slightly fatter than the piece, so a hand finds the end without aiming.
                Vector3 touch = new Vector3(0.46f, 0.42f, 0.42f);
                CargoGrip near = Grip(cargo, name + " near end", p, 0, start.position - start.right * L.HANDLE_REACH, start.rotation, touch);
                CargoGrip far = Grip(cargo, name + " far end", p, 1, start.position + start.right * L.HANDLE_REACH, start.rotation, touch);
                near.other = far;
                far.other = near;

                Transform body = Spot(cargo, name, start.position);
                body.rotation = start.rotation;
                GoodModel(body, R.KindOf(p));
                Damage(body, p, new Vector3(L.LONG_LENGTH, L.LONG_GIRTH, L.LONG_GIRTH));
                foreach (int side in new[] { -1, 1 })
                {
                    Transform hoop = Spot(body, "Handle", new Vector3(side * L.HANDLE_REACH, 0, 0));
                    foreach (int z in new[] { -1, 1 })
                    {
                        Box(hoop, "Bar", new Vector3(0, 0, z * 0.20f), new Vector3(0.16f, 0.05f, 0.04f), _amber);
                    }
                }
                LongBody follow = body.gameObject.AddUdonSharpComponent<LongBody>();
                follow.game = _game;
                follow.near = near;
                follow.far = far;
                _view.bodies[p] = body.gameObject;
            }

            private CargoGrip Grip(Transform parent, string name, int piece, int end, Vector3 at, Quaternion facing, Vector3 size)
            {
                GameObject thing = new GameObject(name);
                thing.layer = PickupLayer;
                thing.transform.SetParent(parent, false);
                thing.transform.SetPositionAndRotation(at, facing);
                BoxCollider touch = thing.AddComponent<BoxCollider>();
                touch.size = size;
                touch.isTrigger = true; // nothing should ever bump into cargo
                Rigidbody body = thing.AddComponent<Rigidbody>();
                body.isKinematic = true;
                body.useGravity = false;

                VRCPickup pickup = thing.AddComponent<VRCPickup>();
                Put(pickup, true, "pickupable");
                Put(pickup, true, "DisallowTheft");
                Put(pickup, 1.2f, "proximity");
                // An empty label shows a default one. A space shows nothing.
                Put(pickup, " ", "InteractionText");
                Put(pickup, 0f, "ThrowVelocityBoostScale");
                VRCObjectSync sync = thing.AddComponent<VRCObjectSync>();
                Put(sync, false, "AllowCollisionOwnershipTransfer");

                CargoGrip grip = thing.AddUdonSharpComponent<CargoGrip>();
                grip.game = _game;
                grip.piece = piece;
                grip.end = end;
                grip.pickup = pickup;
                grip.touch = touch;
                _grips.Add(grip);
                return grip;
            }

            private HaulButton Button(GameObject thing, int action, int argument)
            {
                HaulButton button = thing.AddUdonSharpComponent<HaulButton>();
                button.game = _game;
                button.action = action;
                button.argument = argument;
                object udon = UdonSharpEditorUtility.GetBackingUdonBehaviour(button);
                Put(udon, " ", "interactText", "InteractionText");
                Put(udon, 1.8f, "proximity");
                return button;
            }

            /// <summary>Gashes for scuffed, crossed planks for ruined: both read in greyscale.</summary>
            private void Damage(Transform model, int p, Vector3 size)
            {
                GameObject scuff = Spot(model, "Scuffed", Vector3.zero).gameObject;
                for (int i = 0; i < 3; i++)
                {
                    GameObject gash = Box(scuff.transform, "Gash", new Vector3((i - 1) * size.x * 0.28f, size.y * 0.1f * (i - 1), 0),
                        new Vector3(0.03f, size.y * 0.75f, size.z * 1.06f), _dark);
                    gash.transform.localRotation = Quaternion.Euler(0, 0, 25f);
                }
                GameObject ruin = Spot(model, "Ruined", Vector3.zero).gameObject;
                foreach (int side in new[] { -1, 1 })
                {
                    float angle = Mathf.Atan2(size.y, size.x) * Mathf.Rad2Deg * side;
                    float reach = Mathf.Sqrt(size.x * size.x + size.y * size.y) * 1.1f;
                    GameObject plank = Box(ruin.transform, "Plank", Vector3.zero, new Vector3(reach, 0.08f, size.z * 1.15f), _dark);
                    plank.transform.localRotation = Quaternion.Euler(0, 0, angle);
                }
                scuff.SetActive(false);
                ruin.SetActive(false);
                _view.scuffs[p] = scuff;
                _view.ruins[p] = ruin;
            }

            /// <summary>Six silhouettes you could tell apart in the dark. Long ones lie along x.</summary>
            private void GoodModel(Transform m, int kind)
            {
                switch (kind)
                {
                    case R.RATIONS:
                        for (int i = 0; i < 3; i++)
                        {
                            Box(m, "Brick", new Vector3(0, -0.13f + i * 0.13f, 0), new Vector3(0.38f, 0.115f, i % 2 == 0 ? 0.38f : 0.30f), _brick);
                        }
                        break;
                    case R.GAS:
                        Post(m, "Bottle", new Vector3(0, -0.04f, 0), 0.26f, 0.32f, _bottle);
                        Ball(m, "Shoulder", new Vector3(0, 0.12f, 0), 0.26f, _bottle);
                        Post(m, "Valve", new Vector3(0, 0.26f, 0), 0.07f, 0.08f, _dark);
                        break;
                    case R.CRYO:
                        Ball(m, "Core", Vector3.zero, 0.30f, _ice);
                        Edges(m, Vector3.one * 0.36f, 0.03f, _white);
                        break;
                    case R.SEEDLINGS:
                        Box(m, "Tray", new Vector3(0, -0.15f, 0), new Vector3(0.38f, 0.10f, 0.38f), _rust);
                        for (int i = 0; i < 5; i++)
                        {
                            Vector3 at = new Vector3((i % 2 == 0 ? -1 : 1) * 0.11f, 0, (i / 2 - 1) * 0.12f);
                            float tall = 0.16f + (i * 7 % 3) * 0.05f;
                            Post(m, "Stem", at + Vector3.up * (tall / 2 - 0.10f), 0.025f, tall, _leaf);
                            Ball(m, "Leaf", at + Vector3.up * (tall - 0.09f), 0.11f, _leaf);
                        }
                        break;
                    case R.SCRAP:
                        Box(m, "Girder", new Vector3(0, -0.09f, 0.03f), new Vector3(1.28f, 0.12f, 0.12f), _rust);
                        Box(m, "Pipe", new Vector3(-0.04f, 0.04f, -0.08f), new Vector3(1.10f, 0.08f, 0.08f), _hull)
                            .transform.localRotation = Quaternion.Euler(0, 4f, 3f);
                        Box(m, "Plate", new Vector3(0.12f, 0.03f, 0.05f), new Vector3(0.70f, 0.03f, 0.28f), _rust)
                            .transform.localRotation = Quaternion.Euler(14f, -6f, 0);
                        Box(m, "Offcut", new Vector3(-0.30f, 0.11f, 0.04f), new Vector3(0.34f, 0.10f, 0.10f), _hull)
                            .transform.localRotation = Quaternion.Euler(0, 25f, 0);
                        break;
                    case R.IDOL:
                        // Somebody important, lying on their back.
                        Box(m, "Body", new Vector3(0.10f, 0, 0), new Vector3(0.80f, 0.26f, 0.30f), _gilt);
                        Ball(m, "Head", new Vector3(-0.48f, 0.02f, 0), 0.30f, _gilt);
                        Box(m, "Plinth", new Vector3(0.57f, 0, 0), new Vector3(0.14f, 0.33f, 0.33f), _gilt);
                        Box(m, "Folded arms", new Vector3(-0.05f, 0.15f, 0), new Vector3(0.12f, 0.06f, 0.32f), _gilt);
                        break;
                }
            }

            private static void PrizeModel(Transform m, int prize, Material main, Material trim)
            {
                switch (prize)
                {
                    case 0: // a marble on a dish
                        Post(m, "Dish", new Vector3(0, -0.16f, 0), 0.24f, 0.05f, trim);
                        Ball(m, "Marble", new Vector3(0, -0.02f, 0), 0.22f, main);
                        break;
                    case 1: // a small ziggurat
                        for (int i = 0; i < 3; i++)
                        {
                            float w = 0.32f - i * 0.10f;
                            Box(m, "Step", new Vector3(0, -0.13f + i * 0.11f, 0), new Vector3(w, 0.10f, w), i % 2 == 0 ? main : trim);
                        }
                        break;
                    case 2: // a duck
                        Shape(PrimitiveType.Sphere, m, "Body", new Vector3(0, -0.08f, 0), new Vector3(0.34f, 0.20f, 0.22f), main, false);
                        Ball(m, "Head", new Vector3(0.11f, 0.08f, 0), 0.16f, main);
                        Box(m, "Bill", new Vector3(0.21f, 0.07f, 0), new Vector3(0.08f, 0.03f, 0.08f), trim);
                        break;
                    default: // a clock, stopped
                        Box(m, "Case", new Vector3(0, -0.06f, 0), new Vector3(0.18f, 0.28f, 0.12f), main);
                        // Unrotated on purpose: the shelf outline flattens this model, and a
                        // turned part would shear.
                        Shape(PrimitiveType.Sphere, m, "Face", new Vector3(0, 0.12f, 0), new Vector3(0.26f, 0.26f, 0.10f), trim, false);
                        break;
                }
            }

            // ---- Sound, beacon and world -------------------------------------------------------------

            /// <summary>
            /// Three placeholder noises, because a jolt nobody notices is not a jolt.
            /// They are here to be thrown away.
            /// </summary>
            private void BuildSounds()
            {
                _view.thud = Sound("Thud", new Vector3(0, 1f, 5.6f), 0.5f, (t, n) => Mathf.Sin(t * 330f * Mathf.Exp(-t * 4f)) * Mathf.Exp(-t * 9f) + n * 0.4f * Mathf.Exp(-t * 25f));
                _view.chime = Sound("Chime", new Vector3(L.BELL_X, 1f, 12.6f), 1.2f, (t, n) => (Mathf.Sin(t * 7540f) + 0.5f * Mathf.Sin(t * 20800f)) * 0.5f * Mathf.Exp(-t * 4f));
                _view.clunk = Sound("Clunk", new Vector3(0.5f, 1f, 1f), 0.15f, (t, n) => n * 0.7f * Mathf.Exp(-t * 45f));
            }

            private AudioSource Sound(string name, Vector3 at, float seconds, Func<float, float, float> wave)
            {
                const int rate = 22050;
                string path = Output + "Sounds/" + name + ".wav";
                int count = (int)(seconds * rate);
                System.Random noise = new System.Random(name.Length);
                using (BinaryWriter file = new BinaryWriter(File.Create(path)))
                {
                    file.Write(System.Text.Encoding.ASCII.GetBytes("RIFF"));
                    file.Write(36 + count * 2);
                    file.Write(System.Text.Encoding.ASCII.GetBytes("WAVEfmt "));
                    file.Write(16);
                    file.Write((short)1);
                    file.Write((short)1);
                    file.Write(rate);
                    file.Write(rate * 2);
                    file.Write((short)2);
                    file.Write((short)16);
                    file.Write(System.Text.Encoding.ASCII.GetBytes("data"));
                    file.Write(count * 2);
                    for (int i = 0; i < count; i++)
                    {
                        float v = wave(i / (float)rate, (float)noise.NextDouble() * 2f - 1f);
                        file.Write((short)(Mathf.Clamp(v, -1f, 1f) * 20000f));
                    }
                }
                AssetDatabase.ImportAsset(path);
                AudioSource source = Spot(_ship, name, at).gameObject.AddComponent<AudioSource>();
                source.clip = AssetDatabase.LoadAssetAtPath<AudioClip>(path);
                source.playOnAwake = false;
                source.spatialBlend = 1f;
                source.minDistance = 2f;
                source.maxDistance = 20f;
                // VRChat wants its own falloff beside every 3D sound.
                Type spatial = FindType("VRC.SDK3.Components.VRCSpatialAudioSource");
                if (spatial != null)
                {
                    Component falloff = source.gameObject.AddComponent(spatial);
                    Put(falloff, 0f, "Gain");
                    Put(falloff, source.maxDistance, "Far");
                    Put(falloff, source.minDistance, "Near");
                }
                return source;
            }

            private void BuildBeacon()
            {
                // A downward arrow in white: it points, it is not something to grab.
                Transform beacon = Spot(_ship, "Beacon", new Vector3(0, 1.5f, 9f));
                for (int i = 0; i < 3; i++)
                {
                    float w = 0.05f + i * 0.05f;
                    Box(beacon, "Step", new Vector3(0, i * 0.05f, 0), new Vector3(w, 0.045f, w), _glow);
                }
                _view.beacon = beacon;
            }

            private void BuildWorld()
            {
                GameObject world = new GameObject("VRCWorld");
                VRCSceneDescriptor descriptor = world.AddComponent<VRCSceneDescriptor>();
                Transform spawn = Spot(world.transform, "Spawn", new Vector3(L.SPAWN_X, 0, L.SPAWN_Z), 180f);
                Put(descriptor, new[] { spawn }, "spawns");
                Put(descriptor, -10f, "RespawnHeightY");

                GameObject eye = new GameObject("Reference camera");
                eye.transform.SetParent(world.transform, false);
                eye.transform.localPosition = new Vector3(0, 1.6f, 2.3f);
                Camera camera = eye.AddComponent<Camera>();
                camera.clearFlags = CameraClearFlags.SolidColor;
                camera.backgroundColor = new Color(0.02f, 0.02f, 0.04f);
                camera.nearClipPlane = 0.02f; // you will put your face in the scope
                camera.farClipPlane = 100f;
                eye.tag = "MainCamera";
                Put(descriptor, eye, "ReferenceCamera");

                Type pipeline = FindType("VRC.Core.PipelineManager");
                if (pipeline != null && world.GetComponent(pipeline) == null) world.AddComponent(pipeline);

                RenderSettings.skybox = null;
                RenderSettings.ambientMode = UnityEngine.Rendering.AmbientMode.Flat;
                RenderSettings.ambientLight = new Color(0.62f, 0.63f, 0.66f);
            }
        }
    }
}
