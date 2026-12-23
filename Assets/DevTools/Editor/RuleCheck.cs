// Runs the package's rules tests inside this editor's own runtime from one menu
// command and writes the result to Temp/rulecheck.txt, for when nobody is there to
// click through the Test Runner window.

using System;
using System.IO;
using System.Linq;
using System.Reflection;
using UnityEditor;
using UnityEngine;

public static class RuleCheck
{
    [MenuItem("Tools/Space Trucking/Check the rules", false, 44)]
    private static void Run()
    {
        int passed = 0, failed = 0;
        StringWriter report = new StringWriter();
        Assembly tests = AppDomain.CurrentDomain.GetAssemblies().First(a => a.GetName().Name == "Wirenook.SpaceTrucking.Tests");
        foreach (Type type in tests.GetTypes().Where(t => t.IsClass))
        {
            foreach (MethodInfo method in type.GetMethods(BindingFlags.Public | BindingFlags.Instance | BindingFlags.Static | BindingFlags.DeclaredOnly))
            {
                object[] marks = method.GetCustomAttributes(false);
                object[][] cases = marks.Where(m => m.GetType().Name == "TestCaseAttribute")
                    .Select(m => (object[])m.GetType().GetProperty("Arguments").GetValue(m)).ToArray();
                if (cases.Length == 0 && marks.Any(m => m.GetType().Name == "TestAttribute")) cases = new[] { new object[0] };
                foreach (object[] arguments in cases)
                {
                    string name = type.Name + "." + method.Name + "(" + string.Join(", ", arguments) + ")";
                    try
                    {
                        object target = method.IsStatic ? null : Activator.CreateInstance(type);
                        method.Invoke(target, arguments);
                        passed++;
                    }
                    catch (TargetInvocationException e)
                    {
                        if (e.InnerException.GetType().Name == "SuccessException") { passed++; continue; }
                        failed++;
                        report.WriteLine("FAIL " + name + ": " + e.InnerException.Message);
                    }
                }
            }
        }
        report.WriteLine(passed + " passed, " + failed + " failed on " + Environment.Version + ", Unity " + Application.unityVersion);
        File.WriteAllText("Temp/rulecheck.txt", report.ToString());
        Debug.Log("[Space Trucking] " + report);
    }
}
