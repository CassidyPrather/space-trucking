// Plays one short haul by itself in Play mode, through ClientSim's own raycasts
// and hands, and writes what happened to Temp/playcheck/. It checks that the
// world works. It cannot say whether hauling feels good.

using System;
using System.Collections;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using UdonSharpEditor;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;
using VRC.SDKBase;
using VRC.Udon;
using VRC.Udon.Common;
using Wirenook.SpaceTrucking;
using R = Wirenook.SpaceTrucking.HaulRules;

[InitializeOnLoad]
public static class PlayCheck
{
    private const string Flag = "SpaceTrucking.PlayCheck";
    private const string Folder = "Temp/playcheck";
    private const string ScenePath = "Assets/SpaceTrucking/SpaceTrucking.unity";
    private const int FlightSeconds = 24;

    private static readonly Stack<IEnumerator> Running = new Stack<IEnumerator>();
    private static double _resumeAt;
    private static int _bad;
    private static int _shots;
    private static int _errors;
    private static bool _partner;

    private static HaulGame _game;
    private static HaulView _view;
    private static UdonBehaviour _udon;
    private static object _input;

    static PlayCheck()
    {
        EditorApplication.playModeStateChanged += Changed;
    }

    [MenuItem("Tools/Space Trucking/Check by playing (with partner)", false, 40)]
    private static void WithPartner() { Begin("partner"); }

    [MenuItem("Tools/Space Trucking/Check by playing (alone)", false, 41)]
    private static void Alone() { Begin("alone"); }

    [MenuItem("Tools/Space Trucking/Rebuild, then check (with partner)", false, 42)]
    private static void RebuildWithPartner() { Rebuild(); Begin("partner"); }

    [MenuItem("Tools/Space Trucking/Rebuild, then check (alone)", false, 43)]
    private static void RebuildAlone() { Rebuild(); Begin("alone"); }

    /// <summary>The menu's builder asks questions; this one overwrites the generated scene without asking.</summary>
    private static void Rebuild()
    {
        if (EditorApplication.isPlaying) return;
        Type builder = typeof(Wirenook.SpaceTrucking.Editor.GreyBoxBuilder);
        object trouble = builder.GetMethod("Build", BindingFlags.Static | BindingFlags.NonPublic).Invoke(null, null);
        if (trouble != null) throw new InvalidOperationException((string)trouble);
    }

    private static void Begin(string mode)
    {
        if (EditorApplication.isPlaying) return;
        Directory.CreateDirectory(Folder);
        foreach (string old in Directory.GetFiles(Folder)) File.Delete(old);
        EditorSceneManager.OpenScene(ScenePath);
        SessionState.SetString(Flag, mode);
        EditorApplication.EnterPlaymode();
    }

    private static void Changed(PlayModeStateChange change)
    {
        string mode = SessionState.GetString(Flag, "");
        if (change != PlayModeStateChange.EnteredPlayMode || mode == "") return;
        SessionState.SetString(Flag, "");
        _partner = mode == "partner";
        _bad = _shots = _errors = 0;
        Application.runInBackground = true;
        Application.logMessageReceived += Heard;
        Running.Clear();
        Running.Push(Haul());
        _resumeAt = 0;
        EditorApplication.update += Step;
    }

    private static void Heard(string text, string trace, LogType type)
    {
        if (type != LogType.Error && type != LogType.Exception && type != LogType.Assert) return;
        _errors++;
        if (_errors <= 12) Write("  LOG " + type + ": " + text.Split('\n')[0]);
    }

    private static void Step()
    {
        if (!EditorApplication.isPlaying) { Finish("stopped early"); return; }
        if (EditorApplication.timeSinceStartup < _resumeAt) return;
        try
        {
            if (Running.Count == 0) { Finish("finished"); return; }
            IEnumerator top = Running.Peek();
            if (!top.MoveNext()) { Running.Pop(); return; }
            if (top.Current is IEnumerator inner) Running.Push(inner);
            else if (top.Current is float seconds) _resumeAt = EditorApplication.timeSinceStartup + seconds;
        }
        catch (Exception e)
        {
            _bad++;
            Write("  FAIL the check itself threw: " + e);
            Finish("aborted");
        }
    }

    private static void Finish(string how)
    {
        EditorApplication.update -= Step;
        Application.logMessageReceived -= Heard;
        Write("DONE " + how + ": " + _bad + " failed, " + _errors + " errors logged");
        if (EditorApplication.isPlaying) EditorApplication.ExitPlaymode();
    }

    private static void Write(string line)
    {
        File.AppendAllText(Folder + "/log.txt", line + "\n");
    }

    private static bool Check(bool ok, string what)
    {
        if (!ok) _bad++;
        Write((ok ? "  ok   " : "  FAIL ") + what);
        return ok;
    }

    // ---- The haul ----------------------------------------------------------------

    private static IEnumerator Haul()
    {
        Write("mode " + (_partner ? "with practice partner" : "alone"));
        yield return 1.0f;
        _game = UnityEngine.Object.FindObjectOfType<HaulGame>();
        _view = UnityEngine.Object.FindObjectOfType<HaulView>();
        _udon = UdonSharpEditorUtility.GetBackingUdonBehaviour(_game);
        _udon.SetProgramVariable("flightSeconds", FlightSeconds);
        _udon.SetProgramVariable("practicePartner", _partner);

        for (int i = 0; i < 20 && (Networking.LocalPlayer == null || S() == null || S().Length == 0); i++) yield return 0.5f;
        if (!Check(Networking.LocalPlayer != null, "a player spawned")) yield break;
        if (!Check(S() != null && S().Length == R.STATE_LENGTH, "the haul was dealt")) yield break;
        CloseMenu();
        _input = FindInput();
        if (!Check(_input != null, "ClientSim's input was found")) yield break;
        yield return 0.5f;

        Vector3 feet = Networking.LocalPlayer.GetPosition();
        Check(feet.y > -0.2f && feet.y < 0.4f, "standing on the cabin floor at " + feet);
        Check(S()[R.S_FLIGHT_SECONDS] == FlightSeconds, "flight set to " + S()[R.S_FLIGHT_SECONDS] + " s");
        yield return Shot("spawn");
        yield return Look(new Vector3(-0.85f, 0f, 1.1f), new Vector3(-0.85f, 1.4f, -0.4f));
        yield return Shot("scope");

        yield return Press(_view.leverButton.transform, "lever", false);
        Check(S()[R.S_ARMED] == 0, "the lever is stiff with an empty hold");

        // Every good can be picked up off the quay, and every cell can be filled and emptied.
        int offQuay = 0;
        for (int p = 0; p < R.GOODS; p++)
        {
            yield return Take(p);
            if (R.Loc(S(), p) != R.HELD) continue;
            offQuay++;
            yield return LetGo();
            if (R.Loc(S(), p) != R.DOCK) Check(false, "piece " + p + " put back on the quay went to " + R.Loc(S(), p));
        }
        Check(offQuay == R.GOODS, "picked up " + offQuay + " of " + R.GOODS + " goods off the quay");
        yield return Carry(0, 0);
        for (int c = 1; c < R.CELLS; c++) yield return Carry(0, c);
        yield return Take(0);
        yield return Look(StandFor(_game.dock[0].position), _game.dock[0].position);
        yield return LetGo();
        Check(R.Loc(S(), 0) == R.DOCK, "and goes back to the quay");

        // Load the best this trader wants, where it rides safely.
        yield return Look(new Vector3(0f, 0f, 8.6f), new Vector3(-2.1f, 0.8f, 10.5f));
        yield return Shot("quay");
        List<int> wanted = Enumerable.Range(0, R.GOODS)
            .OrderByDescending(p => S()[R.S_WANT + R.KindOf(p)] * (R.IsLong(p) ? 1.25f : 1f)).ToList();
        bool floorRow = false, topRow = false, longOne = false;
        foreach (int p in wanted)
        {
            int cell = SafeCell(p);
            if (cell < 0) continue;
            yield return Carry(p, cell);
            if (R.Loc(S(), p) != cell) continue;
            if (R.IsLong(p)) longOne = true;
            else if (cell < R.COLUMNS) floorRow = true;
            else topRow = true;
        }
        Check(topRow, "a desktop player can stow on the top row");
        Check(floorRow || longOne, "a desktop player can stow on the floor row (crate " + floorRow + ", long " + longOne + ")");
        yield return Look(new Vector3(0.3f, 0f, 5.6f), new Vector3(-1.4f, 0.7f, 6.2f));
        yield return Shot("rack");
        Write("  stowed " + R.GoodsStowed(S()) + ", worth " + R.WorthAboard(S()));

        yield return Press(_view.leverButton.transform, "lever", true);
        Check(S()[R.S_ARMED] == 1, "the lever arms");
        yield return 6.5f;
        if (!Check(S()[R.S_PHASE] == R.FLIGHT, "the ship launches")) yield break;
        yield return Look(new Vector3(0.1f, 0f, 5.0f), new Vector3(0f, 1.2f, 8f));
        yield return Shot("flight");

        int seen = 0;
        while (S()[R.S_PHASE] == R.FLIGHT)
        {
            if (S()[R.S_JOLTS] > seen)
            {
                seen = S()[R.S_JOLTS];
                yield return 0.6f;
                int loose = Enumerable.Range(0, R.GOODS).Where(p => R.Loc(S(), p) == R.DECK).DefaultIfEmpty(-1).First();
                Check(loose >= 0, "jolt " + seen + " shook a piece loose (" + loose + ")");
                if (loose >= 0)
                {
                    Vector3 at = _view.bodies[loose].transform.position;
                    Check(at.x > -0.7f && at.x < 1.4f && at.z > 3.7f && at.z < 7.4f, "it lies in the aisle at " + at);
                    if (seen == 1) { yield return Look(new Vector3(0.3f, 0f, 4.0f), at); yield return Shot("loose"); }
                    int cell = SafeCell(loose);
                    if (cell >= 0) yield return Carry(loose, cell);
                }
            }
            yield return 0.2f;
        }
        Check(S()[R.S_PHASE] == R.TRADING, "they arrive");
        yield return 1.0f;
        yield return Look(new Vector3(0f, 0f, 8.7f), new Vector3(0f, 1.1f, 12.6f));
        yield return Shot("trader");

        // Barter for the cheapest prize, then the dearest within reach.
        int won = 0;
        foreach (int prize in new[] { 1, 0, 2, 3 })
        {
            if (R.WorthAboard(S()) < R.Cost(S(), prize)) continue;
            yield return Barter(prize);
            if (R.Loc(S(), R.GOODS + prize) == R.SHELF + prize) won++;
        }
        Check(won > 0, "won and shelved " + won + " of 4 prizes");
        yield return Look(new Vector3(0f, 0f, 1.7f), new Vector3(1.4f, 1.1f, 1.7f));
        yield return Shot("shelves");

        yield return Press(_view.leverButton.transform, "lever", true);
        yield return 6.5f;
        Check(S()[R.S_PHASE] == R.DONE, "casts off from the trader");
        yield return Press(_view.leverButton.transform, "lever", true);
        yield return 6.5f;
        Check(S()[R.S_PHASE] == R.LOADING, "a new haul begins");
        yield return Shot("again");
    }

    private static IEnumerator Barter(int prize)
    {
        yield return Press(_view.prizeButtons[prize].transform, "prize " + prize, true);
        if (!Check(S()[R.S_CHOSEN] == prize, "prize " + prize + " goes on the pan")) yield break;
        for (int spot = 0; spot < R.TRAY_SPOTS && R.Lean(S()) < 0; spot++)
        {
            int missing = R.Cost(S(), prize) - R.Offered(S());
            List<int> aboard = Enumerable.Range(0, R.GOODS)
                .Where(p => (R.Loc(S(), p) < R.CELLS || R.Loc(S(), p) == R.DECK) && R.Worth(S(), p) > 0)
                .OrderBy(p => R.Worth(S(), p)).ToList();
            if (aboard.Count == 0) break;
            int pick = aboard.Any(p => R.Worth(S(), p) >= missing) ? aboard.First(p => R.Worth(S(), p) >= missing) : aboard.Last();
            int tray = R.TRAY;
            while (tray < R.TRAY + R.TRAY_SPOTS && !R.CanPlace(S(), pick, tray)) tray++;
            if (tray == R.TRAY + R.TRAY_SPOTS) break;
            yield return Carry(pick, tray);
        }
        Write("  lean " + R.Lean(S()) + " for prize " + prize);
        yield return Look(new Vector3(1.5f, 0f, 8.8f), new Vector3(0f, 0.9f, 12f));
        yield return Shot("barter" + prize);
        if (R.Lean(S()) < 0) { Write("  not enough for prize " + prize); yield break; }
        yield return Press(_view.bellButton.transform, "bell", true);
        if (!Check(R.Loc(S(), R.GOODS + prize) == R.WON, "the bell seals the deal")) yield break;
        yield return Carry(R.GOODS + prize, R.SHELF + prize);
    }

    // ---- Doing things the way a desktop player does ---------------------------------

    private static IEnumerator Carry(int piece, int dest)
    {
        string what = "piece " + piece + " (" + (R.IsPrize(piece) ? "prize" : R.IsLong(piece) ? "long" : "crate") + ") from " + R.Loc(S(), piece) + " to " + dest;
        yield return Take(piece);
        if (R.Loc(S(), piece) != R.HELD) yield break;

        Transform anchor = Anchor(dest);
        Vector3 goal = anchor.position;
        if (dest < R.CELLS && R.IsLong(piece)) goal += anchor.right * (ShipLayout.CELL_PITCH * 0.5f);
        yield return Look(StandFor(goal), goal);
        yield return 0.4f;
        yield return LetGo();
        int landed = R.Loc(S(), piece);
        bool ok = Check(landed == dest, "carry " + what + (landed == dest ? "" : "; landed at " + landed));
        if (ok && !R.IsPrize(piece))
        {
            float off = Vector3.Distance(_view.bodies[piece].transform.position, goal);
            if (off > 0.05f) Check(false, "it sits " + off.ToString("0.00") + " m away from its place");
        }
    }

    private static IEnumerator Take(int piece)
    {
        CargoGrip grip = Grip(piece, 0);
        Vector3 hold = grip.transform.position;
        int from = R.Loc(S(), piece);
        yield return Look(StandFor(hold), hold);
        Fire("_grabEvent", true);
        yield return 0.15f;
        Fire("_grabEvent", false);
        yield return 0.7f;
        if (R.Loc(S(), piece) == R.HELD) yield break;
        Check(false, "take piece " + piece + " from " + from + "; held by hand " + grip.pickup.IsHeld + ", offered " + grip.pickup.pickupable
            + ", reach " + Vector3.Distance(Eye(), hold).ToString("0.00") + " m, aim " + AimedAt());
    }

    private static IEnumerator LetGo()
    {
        Fire("_dropEvent", true);
        yield return 0.1f;
        Fire("_dropEvent", false);
        yield return 0.9f;
    }

    private static IEnumerator Press(Transform button, string what, bool expected)
    {
        yield return Look(StandFor(button.position), button.position);
        int events = S()[R.S_EVENT_COUNT];
        int chosen = S()[R.S_CHOSEN];
        Fire("_useEvent", true);
        yield return 0.1f;
        Fire("_useEvent", false);
        yield return 0.7f;
        bool moved = S()[R.S_EVENT_COUNT] != events || S()[R.S_CHOSEN] != chosen;
        if (expected && !moved) Check(false, "pressing the " + what + " did nothing; aim " + AimedAt());
    }

    private static IEnumerator Look(Vector3 stand, Vector3 at)
    {
        Vector3 flat = at - stand;
        flat.y = 0f;
        Networking.LocalPlayer.TeleportTo(stand, Quaternion.LookRotation(flat));
        yield return 0.15f;
        for (int i = 0; i < 3; i++)
        {
            MonoBehaviour tracking = Named("ClientSimDesktopTrackingProvider");
            tracking.GetType().GetMethod("LookTowardsPoint").Invoke(tracking, new object[] { at });
            yield return 0.05f;
        }
        yield return 0.1f;
    }

    /// <summary>Where a person would stand to deal with something at this spot.</summary>
    private static Vector3 StandFor(Vector3 at)
    {
        if (at.z > 12.2f) return new Vector3(Mathf.Clamp(at.x, -1.9f, 1.9f), 0f, 11.75f);     // the counter
        if (at.z < 0.6f) return new Vector3(at.x, 0f, 1.25f);                                  // the lever
        if (at.z < 3.0f) return new Vector3(0.35f, 0f, at.z);                                  // the shelves
        if (at.z > 8.4f && Mathf.Abs(at.x) > 1.5f) return new Vector3(Mathf.Sign(at.x) * 1.0f, 0f, at.z); // the quay
        if (at.z > 8.4f) return new Vector3(1.35f, 0f, at.z);                                  // the pallets
        if (at.x < -0.9f) return new Vector3(-0.1f, 0f, at.z);                                 // the rack
        return new Vector3(at.x > 0.35f ? at.x - 1.0f : at.x + 1.0f, 0f, at.z);                // the aisle
    }

    // ---- Reading the world ------------------------------------------------------------

    private static int[] S() { return _udon.GetProgramVariable("_state") as int[]; }

    private static CargoGrip Grip(int piece, int end)
    {
        return _view.grips.First(g => g.piece == piece && g.end == end);
    }

    private static int SafeCell(int piece)
    {
        for (int c = R.CELLS - 1; c >= 0; c--)
        {
            // Leave the cold column to what needs it.
            if (R.IsColdCell(c) && R.KindOf(piece) != R.CRYO && !R.IsLong(piece)) continue;
            if (R.CanPlace(S(), piece, c) && R.FaultInCell(S(), piece, c) == R.SAFE) return c;
        }
        return -1;
    }

    private static Transform Anchor(int loc)
    {
        if (loc < R.CELLS) return _game.cells[loc];
        if (loc >= R.TRAY && loc < R.TRAY + R.TRAY_SPOTS) return _game.tray[loc - R.TRAY];
        return _game.shelves[loc - R.SHELF];
    }

    private static Vector3 Eye()
    {
        return Networking.LocalPlayer.GetTrackingData(VRCPlayerApi.TrackingDataType.Head).position;
    }

    private static string AimedAt()
    {
        Quaternion turn = Networking.LocalPlayer.GetTrackingData(VRCPlayerApi.TrackingDataType.Head).rotation;
        RaycastHit[] hits = Physics.RaycastAll(Eye(), turn * Vector3.forward, 4f, ~0, QueryTriggerInteraction.Collide);
        return string.Join(" > ", hits.OrderBy(h => h.distance).Take(4)
            .Select(h => h.collider.name + " " + h.distance.ToString("0.00") + (h.collider.isTrigger ? "t" : "")));
    }

    private static MonoBehaviour Named(string type)
    {
        // ClientSim marks its parts DontSave, and FindObjectsOfType skips those.
        return Resources.FindObjectsOfTypeAll<MonoBehaviour>()
            .FirstOrDefault(m => m.GetType().Name == type && m.gameObject.scene.IsValid());
    }

    private static void CloseMenu()
    {
        MonoBehaviour menu = Named("ClientSimMenu");
        if (menu != null) menu.GetType().GetMethod("CloseMenu").Invoke(menu, null);
    }

    private static object FindInput()
    {
        MonoBehaviour caster = Named("ClientSimPlayerRaycaster");
        return caster == null ? null : caster.GetType().GetField("_input", Private).GetValue(caster);
    }

    private const BindingFlags Private = BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public;

    private static void Fire(string which, bool down)
    {
        for (Type t = _input.GetType(); t != null; t = t.BaseType)
        {
            FieldInfo field = t.GetField(which, Private | BindingFlags.DeclaredOnly);
            if (field == null) continue;
            Action<bool, HandType> handlers = field.GetValue(_input) as Action<bool, HandType>;
            if (handlers != null) handlers(down, HandType.RIGHT);
            return;
        }
    }

    private static IEnumerator Shot(string name)
    {
        yield return 0.15f;
        Camera camera = Camera.allCameras.OrderByDescending(c => c.depth).FirstOrDefault(c => c.targetTexture == null && Vector3.Distance(c.transform.position, Eye()) < 0.3f) ?? Camera.main;
        if (camera == null) { Write("  no camera for " + name); yield break; }
        RenderTexture target = new RenderTexture(1280, 720, 24);
        Texture2D image = new Texture2D(1280, 720, TextureFormat.RGB24, false);
        camera.targetTexture = target;
        camera.Render();
        RenderTexture.active = target;
        image.ReadPixels(new Rect(0, 0, 1280, 720), 0, 0);
        camera.targetTexture = null;
        RenderTexture.active = null;
        File.WriteAllBytes(Folder + "/" + (_shots++).ToString("00") + "-" + name + ".jpg", image.EncodeToJPG(85));
        UnityEngine.Object.Destroy(target);
        UnityEngine.Object.Destroy(image);
    }
}
