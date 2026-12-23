// Compiled and played alone in ClientSim with SDK 3.10.7; not yet with two real players.
//
// Builds the whole world from code: Tools > Space Trucking > Build
// the world. Run it again after any change to ShipLayout; it rebuilds from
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
    public static class WorldBuilder
    {
        private const string Runtime = "Packages/net.wirenook.space-trucking/Runtime/";
        private const string Output = "Assets/SpaceTrucking/";
        private const string ScenePath = Output + "SpaceTrucking.unity";
        private const string Menu = "Tools/Space Trucking/";

        private const int PickupLayer = 13;

        private static readonly string[] Kinds = { "rations", "gas", "cryo", "seedlings", "scrap", "idol" };

        private static readonly Type[] Behaviours =
        {
            typeof(HaulGame), typeof(CargoGrip), typeof(LongBody), typeof(HaulButton), typeof(HaulView),
            typeof(TraderFace), typeof(Scenery)
        };

        // ---- Entry points ------------------------------------------------------

        [MenuItem(Menu + "Build the world", false, 0)]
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
        /// Wirenook.SpaceTrucking.Editor.WorldBuilder.BuildFromCommandLine -quit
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
            AssetDatabase.Refresh();

            UnityEngine.SceneManagement.Scene scene =
                EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Single);
            ArtKit.Forget();
            LightKit.Forget();
            new Yard().Raise();
            List<string> gaps = MissingReferences();
            foreach (string gap in gaps) Debug.LogError("[Space Trucking] Not wired: " + gap);

            EditorSceneManager.SaveScene(scene, ScenePath);
            AssetDatabase.SaveAssets();
            LightKit.Bake();
            EditorSceneManager.SaveScene(scene, ScenePath);
            if (gaps.Count > 0) return gaps.Count + " references are missing. The Console lists them.";
            Debug.Log("[Space Trucking] World built: " + ScenePath);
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
            private Transform _ship;
            private HaulGame _game;
            private HaulView _view;
            private readonly List<CargoGrip> _grips = new List<CargoGrip>();
            private readonly SetKit _set = new SetKit();
            private Scenery _scenery;

            public void Raise()
            {
                HangLamps();
                _ship = new GameObject("Ship").transform;

                GameObject haul = new GameObject("Haul");
                haul.transform.SetParent(_ship, false);
                _game = haul.AddUdonSharpComponent<HaulGame>();
                GameObject eyes = new GameObject("View");
                eyes.transform.SetParent(_ship, false);
                _view = eyes.AddUdonSharpComponent<HaulView>();
                _game.view = _view;
                _view.game = _game;
                _scenery = eyes.AddUdonSharpComponent<Scenery>();
                _view.scenery = _scenery;

                BuildHull();
                BuildCabin();
                BuildRack();
                BuildQuay();
                BuildTrader();
                BuildCargo();
                BuildSounds();
                BuildBeacon();
                BuildWorld();
                BuildSky();
                BuildOutside();
                foreach (SetKit.Bulb b in _set.Lamps)
                {
                    LightKit.Lamp(_ship, b.at, new Color(b.tint.x, b.tint.y, b.tint.z), Mathf.Sqrt(Mathf.Min(b.watts, 45f)) / 3.2f, b.watts < 5f ? 1.6f : 6f);
                }

                _view.grips = _grips.ToArray();
                foreach (UdonSharpBehaviour b in UnityEngine.Object.FindObjectsOfType<UdonSharpBehaviour>(true))
                {
                    UdonSharpEditorUtility.CopyProxyToUdon(b);
                    EditorUtility.SetDirty(b);
                }
            }

            /// <summary>The lamps in the pictures of light, again, for metal to catch.</summary>
            private void HangLamps()
            {
                foreach (SetKit.Bulb b in _set.Lamps)
                {
                    ArtKit.Lamp(b.room, b.at, new Color(b.tint.x, b.tint.y, b.tint.z), Mathf.Min(b.watts, 40f) / 10f, 6f);
                }
                Color warm = new Color(1f, 0.72f, 0.42f);
                ArtKit.Lamp("view", new Vector3(0, 40f, -200f), new Color(1f, 0.62f, 0.34f), 9000f, 1000f);
                ArtKit.Lamp("flight", new Vector3(0, 60f, -200f), new Color(1f, 0.70f, 0.45f), 6000f, 1000f);
                // Whatever moves may be anywhere: the cabin, the bay, and two in the room that calls.
                ArtKit.Lamp(ArtKit.Moving, new Vector3(0, 2.17f, 1.75f), warm, 2.6f, 4f);
                ArtKit.Lamp(ArtKit.Moving, new Vector3(0.30f, 2.08f, 5.60f), warm, 3f, 4f);
                ArtKit.Lamp(ArtKit.Moving, new Vector3(0.20f, 2.30f, 9.60f), warm, 3f, 4.5f);
                ArtKit.Lamp(ArtKit.Moving, new Vector3(-0.60f, 1.95f, 12.30f), warm, 3f, 4f);
            }

            /// <summary>A wall nobody sees: the model beside it is what they see.</summary>
            private static GameObject Solid(Transform parent, string name, Vector3 at, Vector3 size)
            {
                BoxCollider wall = Spot(parent, name, at).gameObject.AddComponent<BoxCollider>();
                wall.size = size;
                return wall.gameObject;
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

            // ---- Hull ----------------------------------------------------------------

            private void BuildHull()
            {
                Transform hull = Spot(_ship, "Hull", Vector3.zero);
                ArtKit.Add(hull, "ship", "ship", still: true);
                ArtKit.Add(hull, "bow-glass", ArtKit.Moving);
                ArtKit.Add(hull, "bay-glass", ArtKit.Moving);
                ArtKit.Add(hull, "bottle-glass", ArtKit.Moving);

                float w = 2 * L.HALF_WIDTH;
                float mid = L.BAY_END / 2;
                float h = L.HEIGHT;
                Solid(hull, "Floor", new Vector3(0, -0.05f, mid), new Vector3(w + 0.2f, 0.1f, L.BAY_END));
                Solid(hull, "Ceiling", new Vector3(0, h + 0.05f, mid), new Vector3(w + 0.2f, 0.1f, L.BAY_END));
                Solid(hull, "Wall left", new Vector3(-L.HALF_WIDTH - 0.05f, h / 2, mid), new Vector3(0.1f, h, L.BAY_END));
                foreach (int side in new[] { -1, 1 })
                {
                    // The hull curves in overhead.
                    GameObject curve = Solid(hull, "Curve", new Vector3(side * 1.46f, 2.22f, mid), new Vector3(0.1f, 0.95f, L.BAY_END));
                    curve.transform.localRotation = Quaternion.Euler(0, 0, side * 38f);
                }

                // The bow, with its window over the dash.
                Solid(hull, "Bow below", new Vector3(0, 0.60f, -0.05f), new Vector3(w + 0.2f, 1.20f, 0.1f));
                Solid(hull, "Bow port", new Vector3(-0.99f, 1.85f, -0.05f), new Vector3(1.32f, 1.30f, 0.1f));
                Solid(hull, "Window", new Vector3(0.63f, 1.85f, -0.05f), new Vector3(1.94f, 1.30f, 0.1f));

                float x = L.HALF_WIDTH + 0.05f;
                const float from = 4.27f, to = 6.88f, sill = 1.0f, head = 1.88f;
                Solid(hull, "Wall right fore", new Vector3(x, h / 2, from / 2), new Vector3(0.1f, h, from));
                Solid(hull, "Wall right aft", new Vector3(x, h / 2, (to + L.BAY_END) / 2), new Vector3(0.1f, h, L.BAY_END - to));
                Solid(hull, "Wall right sill", new Vector3(x, sill / 2, (from + to) / 2), new Vector3(0.1f, sill, to - from));
                Solid(hull, "Wall right head", new Vector3(x, (head + h) / 2, (from + to) / 2), new Vector3(0.1f, h - head, to - from));
                Solid(hull, "Window", new Vector3(x, (sill + head) / 2, (from + to) / 2), new Vector3(0.1f, head - sill, to - from));

                Solid(hull, "Rib left", new Vector3(-L.HALF_WIDTH + 0.06f, h / 2, L.CABIN_END), new Vector3(0.14f, h, 0.17f));
                Solid(hull, "Rib right", new Vector3(L.HALF_WIDTH - 0.06f, h / 2, L.CABIN_END), new Vector3(0.14f, h, 0.17f));

                BuildDoorWall(hull, "Aft", L.HALF_WIDTH);
                _game.doorway = Spot(_ship, "Doorway", new Vector3(0, 0, L.BAY_END + 0.1f));
                GameObject shutter = Solid(_ship, "Shutter", new Vector3(0, L.DOOR_HEIGHT / 2, L.BAY_END + 0.05f),
                    new Vector3(2 * L.DOOR_HALF_WIDTH, L.DOOR_HEIGHT, 0.08f));
                shutter.SetActive(false);
                _view.shutter = shutter;
                _view.doorPort = ArtKit.Add(_ship, "stern-door-port", "ship");
                _view.doorStarboard = ArtKit.Add(_ship, "stern-door-starboard", "ship");
                _view.doorBell = ArtKit.Add(_ship, "door-bell", ArtKit.Moving, new Vector3(0, 2.345f, L.BAY_END - 0.13f));
                _view.aboard = Spot(_ship, "Aboard", new Vector3(0.35f, 0, 6.2f), 180f);

                _view.lamp = ArtKit.Add(_ship, "bay-lamp", ArtKit.Moving, new Vector3(0.30f, 2.34f, 5.60f));
                _view.cabinLamp = ArtKit.Add(_ship, "cabin-lamp", ArtKit.Moving, new Vector3(0f, 2.44f, 1.75f));

                LightKit.Probes(new Vector3(-1.45f, 0.10f, 0.25f), new Vector3(1.45f, 2.10f, 7.85f), 4, 4, 11);
                LightKit.Mirror(_ship, "Mirror cabin", new Vector3(0, 1.4f, 1.7f), new Vector3(-1.6f, 0, 0), new Vector3(1.6f, 2.5f, 3.2f));
                LightKit.Mirror(_ship, "Mirror bay", new Vector3(0, 1.4f, 5.4f), new Vector3(-1.6f, 0, 3.2f), new Vector3(1.6f, 2.5f, 8.0f));
            }

            private void BuildDoorWall(Transform parent, string name, float halfWidth)
            {
                float side = halfWidth + 0.1f - L.DOOR_HALF_WIDTH;
                float x = L.DOOR_HALF_WIDTH + side / 2;
                float z = L.BAY_END + 0.05f;
                Solid(parent, name + " wall left", new Vector3(-x, L.HEIGHT / 2, z), new Vector3(side, L.HEIGHT, 0.1f));
                Solid(parent, name + " wall right", new Vector3(x, L.HEIGHT / 2, z), new Vector3(side, L.HEIGHT, 0.1f));
                Solid(parent, name + " lintel", new Vector3(0, (L.DOOR_HEIGHT + L.HEIGHT) / 2, z),
                    new Vector3(2 * L.DOOR_HALF_WIDTH, L.HEIGHT - L.DOOR_HEIGHT, 0.1f));
            }

            // ---- Cabin ----------------------------------------------------------------

            private void BuildCabin()
            {
                Transform cabin = Spot(_ship, "Cabin", Vector3.zero);
                Solid(cabin, "Bunk", new Vector3(-1.31f, 0.25f, 1.86f), new Vector3(0.62f, 0.50f, 2.16f));
                Solid(cabin, "Chart chest", new Vector3(1.43f, 0.72f, 1.75f), new Vector3(0.36f, 1.44f, 2.12f));
                Solid(cabin, "Dash", new Vector3(0.59f, 0.42f, 0.14f), new Vector3(1.94f, 0.84f, 0.40f));
                BuildScope(cabin);
                BuildLever(cabin);
                BuildTrack(cabin);

                _game.shelves = new Transform[R.PRIZES];
                for (int i = 0; i < R.PRIZES; i++)
                {
                    _game.shelves[i] = Spot(cabin, "Shelf " + i, new Vector3(L.SHELF_X, L.SHELF_Y, L.ShelfZ(i)), -90f);
                    // A flat black gap in the shape of the thing that belongs there.
                    if (ArtKit.Has("gap-" + i)) ArtKit.Add(cabin, "gap-" + i, ArtKit.Moving, new Vector3(L.HALF_WIDTH - 0.026f, L.SHELF_Y, L.ShelfZ(i)), -90f);
                }
            }

            private void BuildScope(Transform cabin)
            {
                Transform booth = Spot(cabin, "Scope", new Vector3(L.SCOPE_X, 0, 0));
                float h = L.SCOPE_TOP - L.SCOPE_BOTTOM;
                float midY = (L.SCOPE_TOP + L.SCOPE_BOTTOM) / 2;
                float d = L.SCOPE_DEPTH;
                float x = L.SCOPE_HALF_WIDTH;
                Solid(booth, "Cheek left", new Vector3(-x, midY, d / 2), new Vector3(0.04f, h, d));
                Solid(booth, "Cheek right", new Vector3(x, midY, d / 2), new Vector3(0.04f, h, d));
                Solid(booth, "Lid", new Vector3(0, L.SCOPE_TOP + 0.02f, d / 2), new Vector3(2 * x, 0.04f, d));
                Solid(booth, "Cupboard", new Vector3(0, L.SCOPE_BOTTOM / 2, d / 2), new Vector3(2 * x, L.SCOPE_BOTTOM, d));

                LightKit.Probes(new Vector3(L.SCOPE_X - 0.36f, 1.02f, 0.10f), new Vector3(L.SCOPE_X + 0.36f, 1.72f, 0.46f), 3, 3, 2);
                Transform stage = Spot(booth, "Stage", new Vector3(0, L.SCOPE_BOTTOM + 0.09f, 0.16f));
                _view.scopeKinds = new Transform[R.KINDS];
                float[] across = { -0.305f, -0.195f, -0.085f, 0.025f, 0.155f, 0.300f };
                for (int k = 0; k < R.KINDS; k++)
                {
                    // Each on a rail of its own, so that a wide one can pass behind its neighbour.
                    _view.scopeKinds[k] = ArtKit.Add(stage, "puppet-" + Kinds[k], ArtKit.Moving, new Vector3(across[k], 0, k % 2 == 0 ? 0.03f : -0.02f));
                }

                Transform cue = ArtKit.Add(booth, "eye-sign", ArtKit.Moving, new Vector3(0, L.SCOPE_TOP + 0.36f, d + 0.03f));
                _view.scopeCue = cue;
            }

            private void BuildLever(Transform cabin)
            {
                Transform stand = Spot(cabin, "Lever", new Vector3(L.LEVER_X, 0, L.LEVER_Z));
                Transform press = Spot(stand, "Press", new Vector3(0, L.LEVER_Y - 0.05f, 0));
                press.gameObject.AddComponent<BoxCollider>().size = new Vector3(0.3f, 0.5f, 0.45f);
                _view.leverButton = Button(press.gameObject, 0, 0);

                Transform pivot = ArtKit.Add(stand, "lever", ArtKit.Moving, new Vector3(0, L.LEVER_Y - 0.28f, 0));
                _view.lever = pivot;

                _view.countdown = new GameObject[R.COUNTDOWN_SECONDS];
                for (int i = 0; i < R.COUNTDOWN_SECONDS; i++)
                {
                    Vector3 at = new Vector3(L.LEVER_X - 0.24f + i * 0.12f, 1.228f, 0.055f);
                    GameObject bulb = ArtKit.Add(cabin, "bulb", ArtKit.Moving, at).gameObject;
                    bulb.SetActive(false);
                    _view.countdown[i] = bulb;
                }
            }

            /// <summary>The flight as a bead on a wire, with a bump where each jolt will come.</summary>
            private void BuildTrack(Transform cabin)
            {
                const float y = 1.95f, z = 0.07f, from = -0.2f, to = 1.35f;
                _view.trackStart = Spot(cabin, "Track start", new Vector3(from + 0.07f, y, z));
                _view.trackEnd = Spot(cabin, "Track end", new Vector3(to - 0.10f, y, z));
                _view.shipMarker = ArtKit.Add(cabin, "ship-bead", ArtKit.Moving, new Vector3(from, y, z));
                _view.tube = ArtKit.Add(cabin, "tube", ArtKit.Moving).GetComponentInChildren<MeshRenderer>();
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
                KeepOut(rack, L.CellX(), midZ, length);
                float front = L.CellX() + L.RACK_DEPTH / 2 + 0.02f;
                for (int c = 0; c < R.CELLS; c++)
                {
                    Vector3 at = new Vector3(L.CellX(), L.CellY(c), L.CellZ(c));
                    _game.cells[c] = Spot(rack, "Cell " + c, at, 90f);

                    GameObject good = ArtKit.Add(rack, "cell-good", ArtKit.Moving, new Vector3(front, at.y, at.z)).gameObject;
                    good.SetActive(false);
                    _view.cellGood[c] = good;

                    GameObject bad = ArtKit.Add(rack, "cell-bad", ArtKit.Moving, new Vector3(front, at.y, at.z)).gameObject;
                    bad.SetActive(false);
                    _view.cellBad[c] = bad;
                }

                Transform crate = ArtKit.Add(_ship, "ghost-crate", ArtKit.Moving);
                Transform beam = ArtKit.Add(_ship, "ghost-long", ArtKit.Moving);
                crate.gameObject.SetActive(false);
                beam.gameObject.SetActive(false);
                _view.ghostCrate = crate;
                _view.ghostLong = beam;
            }

            // ---- Rooms that call ------------------------------------------------------------

            /// <summary>What you cannot walk through. What you see is in the models.</summary>
            private Transform BuildRoom(string name)
            {
                Transform room = Spot(_ship, name, Vector3.zero);
                float w = 2 * L.ROOM_HALF_WIDTH;
                float from = L.BAY_END + 0.1f;
                float length = L.ROOM_END - from;
                float mid = (L.ROOM_END + from) / 2;
                float h = L.HEIGHT;
                Solid(room, "Floor", new Vector3(0, -0.05f, mid), new Vector3(w + 0.2f, 0.1f, length));
                Solid(room, "Ceiling", new Vector3(0, h + 0.65f, mid), new Vector3(w + 0.2f, 0.1f, length));
                Solid(room, "Wall left", new Vector3(-L.ROOM_HALF_WIDTH - 0.05f, h / 2, mid), new Vector3(0.1f, h, length));
                Solid(room, "Wall right", new Vector3(L.ROOM_HALF_WIDTH + 0.05f, h / 2, mid), new Vector3(0.1f, h, length));
                Solid(room, "Wall far", new Vector3(0, h / 2, L.ROOM_END + 0.05f), new Vector3(w + 0.2f, h, 0.1f));
                // The room is wider than the ship, so close the corners beside the door.
                float side = L.ROOM_HALF_WIDTH - L.HALF_WIDTH;
                foreach (int s in new[] { -1, 1 })
                {
                    Solid(room, "Shoulder", new Vector3(s * (L.HALF_WIDTH + 0.1f + side / 2), h / 2, from - 0.05f), new Vector3(side, h, 0.1f));
                }
                return room;
            }

            private void BuildQuay()
            {
                Transform quay = BuildRoom("Quay");
                _set.Raise("quay", quay);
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
                    KeepOut(quay, at.x, at.z, isLong ? L.LONG_LENGTH + 0.1f : L.CELL_PITCH);
                }
                LightKit.Probes(new Vector3(-2.3f, 0.10f, 8.4f), new Vector3(2.3f, 2.3f, 13.1f), 6, 4, 7);
                LightKit.Mirror(quay, "Mirror quay", new Vector3(0, 1.5f, 10.4f), new Vector3(-9f, -3f, 8.05f), new Vector3(9f, 8f, 20f));
            }

            private void BuildTrader()
            {
                Transform den = BuildRoom("Trader");
                Dictionary<string, Transform> made = _set.Raise("den", den);
                _view.trader = den.gameObject;
                Transform places = Spot(_ship, "Trader places", Vector3.zero);

                _game.tray = new Transform[R.TRAY_SPOTS];
                for (int i = 0; i < R.TRAY_SPOTS; i++)
                {
                    float z = L.TrayZ(i);
                    Solid(den, "Pallet", new Vector3(0, L.PALLET_TOP / 2, z), new Vector3(2 * L.PALLET_HALF_WIDTH, L.PALLET_TOP, L.PALLET_DEPTH));
                    _game.tray[i] = Spot(places, "Tray " + i, new Vector3(0, L.TrayY(), z));
                }

                float depth = L.ROOM_END - L.COUNTER_FRONT;
                Solid(den, "Counter", new Vector3(0, L.COUNTER_TOP / 2, L.COUNTER_FRONT + depth / 2),
                    new Vector3(2 * L.ROOM_HALF_WIDTH, L.COUNTER_TOP, depth));

                _game.stands = new Transform[R.PRIZES];
                _view.prizeButtons = new HaulButton[R.PRIZES];
                for (int i = 0; i < R.PRIZES; i++)
                {
                    Vector3 at = new Vector3(L.StandX(i), L.PAN_Y, 12.85f);
                    _game.stands[i] = Spot(places, "Stand " + i, at, 180f);
                    Transform press = Spot(den, "Pick prize " + i, at);
                    press.gameObject.AddComponent<BoxCollider>().size = Vector3.one * 0.42f;
                    _view.prizeButtons[i] = Button(press.gameObject, 2, i);
                }
                _game.pan = Spot(places, "Pan", new Vector3(0, L.PAN_Y, L.PAN_Z), 180f);
                _view.atPrizes = Spot(_ship, "Beacon at prizes", new Vector3(1.45f, 1.2f, 12.7f));
                _view.atBay = Spot(_ship, "Beacon at bay", new Vector3(-0.9f, 1.3f, 6.2f));

                // Your offer on the left, their prize on the right. Level is a fair price.
                _view.beam = made["balance-beam"];
                _view.dishes = new[] { made["balance-dish-left"], made["balance-dish-right"] };

                Transform bell = Spot(den, "Bell", new Vector3(L.BELL_X, L.BELL_Y, 12.62f));
                bell.gameObject.AddComponent<BoxCollider>().size = new Vector3(0.24f, 0.36f, 0.24f);
                _view.bellButton = Button(bell.gameObject, 1, 0);
                GameObject ring = ArtKit.Add(den, "bell-cue", ArtKit.Moving, new Vector3(L.BELL_X, L.COUNTER_TOP + 0.02f, 12.62f)).gameObject;
                ring.SetActive(false);
                _view.bellCue = ring;
                _view.bellTop = made["bell-button"];

                // Somebody is home.
                TraderFace face = Spot(den, "The trader", Vector3.zero).gameObject.AddUdonSharpComponent<TraderFace>();
                SetKit.Raise(face);
                face.pan = _game.pan;
                face.tray = _game.tray[1];
                _view.face = face;
                LightKit.Mirror(den, "Mirror den", new Vector3(0, 1.5f, 10.8f), new Vector3(-2.4f, 0, 8.05f), new Vector3(2.4f, 3.1f, 13.2f));
            }

            // ---- Outside the windows ---------------------------------------------------------

            private void BuildOutside()
            {
                Transform outside = Spot(_ship, "Outside", Vector3.zero);
                Transform harbour = Spot(outside, "Harbour", Vector3.zero);
                _set.Raise("view", harbour);
                _scenery.harbour = harbour.gameObject;

                Transform flight = Spot(outside, "Flight", Vector3.zero);
                _scenery.flight = flight.gameObject;
                Transform loop = Spot(flight, "Loop", Vector3.zero);
                // One loop ahead of us and one behind, so that the wrap is never in the window.
                for (int copy = -2; copy <= 1; copy++)
                {
                    _set.Raise("loop", Spot(loop, "Loop " + copy, new Vector3(0, 0, copy * _scenery.loopLength)), false);
                }
                _scenery.loop = loop;
                _scenery.leviathan = Spot(flight, "Leviathan path", new Vector3(15f, -1.2f, 45f));
                Transform beast = _set.Raise("leviathan", _scenery.leviathan, false)["leviathan"];
                beast.localPosition = Vector3.zero;
                _scenery.leviathanFrom = new Vector3(15f, -1.2f, 45f);
                _scenery.leviathanTo = new Vector3(15f, -0.4f, -60f);
                _scenery.behind = _set.Raise("behind", flight, false)["harbour-far"];
                _scenery.ahead = Spot(flight, "Ahead", Vector3.zero);
                Transform far = _set.Raise("ahead", _scenery.ahead, false)["trader-far"];
                _scenery.ahead.localPosition = far.localPosition;
                far.localPosition = Vector3.zero;
                _set.Hand(_scenery);
            }

            // ---- Cargo -------------------------------------------------------------------------

            private void BuildCargo()
            {
                Transform cargo = Spot(_ship, "Cargo", Vector3.zero);
                _view.bodies = new GameObject[R.PIECES];
                _view.scuffs = new GameObject[R.GOODS];
                _view.ruins = new GameObject[R.GOODS];
                _view.wholes = new GameObject[R.GOODS];

                for (int p = 0; p < R.PIECES; p++)
                {
                    bool prize = R.IsPrize(p);
                    string name = prize ? "Prize " + (p - R.GOODS) : Kinds[R.KindOf(p)] + " " + p % 2;
                    Transform start = prize ? _game.stands[p - R.GOODS] : _game.dock[p];
                    if (R.IsLong(p)) BuildLong(cargo, p, name, start);
                    else BuildCrate(cargo, p, name, start);
                }
            }

            private void BuildCrate(Transform cargo, int p, string name, Transform start)
            {
                bool prize = R.IsPrize(p);
                CargoGrip grip = Grip(cargo, name, p, 0, start.position, start.rotation, Vector3.one * (L.CRATE + 0.02f));
                Transform model = ArtKit.Add(grip.transform, prize ? "prize-" + (p - R.GOODS) : Kinds[R.KindOf(p)] + "-" + p % 2, ArtKit.Moving);
                if (!prize) Dress(model, p);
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

                Transform body = ArtKit.Add(cargo, Kinds[R.KindOf(p)] + "-" + p % 2, ArtKit.Moving, start.position);
                body.rotation = start.rotation;
                Dress(body, p);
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

            /// <summary>Finds the damage among a good's pieces, and puts it out of sight for now.</summary>
            private void Dress(Transform model, int p)
            {
                foreach (Transform piece in model)
                {
                    if (piece.name == "Scuffed") _view.scuffs[p] = piece.gameObject;
                    else if (piece.name == "Ruined") _view.ruins[p] = piece.gameObject;
                    else if (piece.name == "Whole") _view.wholes[p] = piece.gameObject;
                }
                if (_view.wholes[p] == null) _view.wholes[p] = Spot(model, "Whole", Vector3.zero).gameObject;
                _view.scuffs[p].SetActive(false);
                _view.ruins[p].SetActive(false);
            }

            // ---- Sound, beacon and world -------------------------------------------------------------

            private void BuildSounds()
            {
                _view.hands = new AudioSource[3];
                for (int i = 0; i < _view.hands.Length; i++) _view.hands[i] = Speaker(_ship, "Hands " + i, new Vector3(0, 1f, 5.6f), 1f, 14f);
                _view.lifts = Takes("lift", 3);
                _view.stows = Takes("stow", 3);
                _view.stowLongs = Takes("stow-long", 3);
                _view.hull = Speaker(_ship, "Hull noises", new Vector3(0, 1.2f, 4.5f), 3f, 25f);
                _view.jolt = Clip("jolt");
                _view.launch = Clip("launch");
                _view.arrive = Clip("arrive");
                _view.shipsBell = Clip("ships-bell");
                _view.door = Speaker(_ship, "Door noises", new Vector3(0, 1.2f, L.BAY_END), 1.5f, 20f);
                _view.doorShut = Clip("door-shut");
                _view.doorOpen = Clip("door-open");
                _view.dash = Speaker(_ship, "Dash noises", new Vector3(L.LEVER_X, 1f, 0.2f), 1f, 15f);
                _view.leverThrown = Clip("lever");
                _view.tick = Clip("tick");
                _view.counter = Speaker(_ship, "Counter noises", new Vector3(L.BELL_X, 1f, 12.6f), 1.5f, 20f);
                _view.bell = Clip("bell");
                _view.deal = Clip("deal");

                TraderFace face = _view.face;
                face.mouth = Speaker(face.head, "Voice", Vector3.zero, 1.2f, 16f);
                face.hello = Clip("trader-hello");
                face.hums = Takes("trader-hm", 2);
                face.counts = Takes("trader-count", 2);
                face.glad = Clip("trader-glad");
                face.cross = Clip("trader-cross");
                face.snore = Clip("trader-snore");

                // Air. Each belongs to its room, so it leaves with it.
                Loop(_ship, "Ship air", "ship", new Vector3(0, 1.6f, 3.6f), 3f, 14f, 1f);
                _view.engine = Loop(_ship, "Engine", "engine", new Vector3(0, 0.6f, 7.4f), 2.5f, 22f, 0f);
                Loop(_view.quay.transform, "Quay air", "quay", new Vector3(0, 2f, 11f), 4f, 20f, 1f);
                Loop(_view.trader.transform, "Den air", "den", new Vector3(-0.62f, 0.3f, 12.7f), 1.5f, 12f, 1f);
            }

            private static AudioClip Clip(string name)
            {
                AudioClip clip = AssetDatabase.LoadAssetAtPath<AudioClip>("Packages/net.wirenook.space-trucking/Sound/" + name + ".ogg");
                if (clip == null) throw new FileNotFoundException("No sound " + name + ". Run art/sound.py.");
                return clip;
            }

            private static AudioClip[] Takes(string name, int count)
            {
                AudioClip[] takes = new AudioClip[count];
                for (int i = 0; i < count; i++) takes[i] = Clip(name + "-" + (i + 1));
                return takes;
            }

            private AudioSource Loop(Transform parent, string name, string clip, Vector3 at, float near, float far, float volume)
            {
                AudioSource source = Speaker(parent, name, at, near, far);
                source.clip = Clip(clip);
                source.loop = true;
                source.playOnAwake = true;
                source.volume = volume;
                return source;
            }

            private AudioSource Speaker(Transform parent, string name, Vector3 at, float near, float far)
            {
                AudioSource source = Spot(parent, name, at).gameObject.AddComponent<AudioSource>();
                source.playOnAwake = false;
                source.spatialBlend = 1f;
                source.minDistance = near;
                source.maxDistance = far;
                source.dopplerLevel = 0f;
                // VRChat wants its own falloff beside every 3D sound.
                Type spatial = FindType("VRC.SDK3.Components.VRCSpatialAudioSource");
                if (spatial != null)
                {
                    Component falloff = source.gameObject.AddComponent(spatial);
                    Put(falloff, 0f, "Gain");
                    Put(falloff, far, "Far");
                    Put(falloff, near, "Near");
                }
                return source;
            }

            private void BuildBeacon()
            {
                // A lit brass hand that points: it is not something to grab.
                Transform beacon = ArtKit.Add(_ship, "beacon", ArtKit.Moving, new Vector3(0, 1.5f, 9f));
                _view.beacon = beacon;
            }

            private void BuildSky()
            {
                string path = Output + "Materials/Sky.mat";
                Material sky = AssetDatabase.LoadAssetAtPath<Material>(path);
                if (sky == null)
                {
                    sky = new Material(Shader.Find("Space Trucking/Sky"));
                    AssetDatabase.CreateAsset(sky, path);
                }
                sky.SetTexture("_Sky", ArtKit.Picture("Textures/sky.png"));
                sky.SetTexture("_Deep", ArtKit.Picture("Textures/sky_deep.png"));
                EditorUtility.SetDirty(sky);
                RenderSettings.skybox = sky;
                _view.sky = sky;
                RenderSettings.ambientMode = UnityEngine.Rendering.AmbientMode.Flat;
                RenderSettings.ambientLight = new Color(0.10f, 0.11f, 0.15f);
                RenderSettings.defaultReflectionMode = UnityEngine.Rendering.DefaultReflectionMode.Skybox;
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
                camera.clearFlags = CameraClearFlags.Skybox;
                camera.backgroundColor = new Color(0.02f, 0.02f, 0.04f);
                camera.nearClipPlane = 0.02f; // you will put your face in the scope
                camera.allowHDR = true;
                camera.farClipPlane = 400f;
                eye.tag = "MainCamera";
                LightKit.Lens(eye, world.transform, Output + "Lens.asset");
                Put(descriptor, eye, "ReferenceCamera");

                Type pipeline = FindType("VRC.Core.PipelineManager");
                if (pipeline != null && world.GetComponent(pipeline) == null) world.AddComponent(pipeline);
            }
        }
    }
}
