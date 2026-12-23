// Copies what the Console says to Logs/console.txt, so it can be read without the editor.

using System;
using System.IO;
using UnityEditor;
using UnityEditor.Compilation;
using UnityEngine;

namespace Wirenook.SpaceTrucking.DevTools
{
    [InitializeOnLoad]
    internal static class LogTap
    {
        private const string Path = "Logs/console.txt";

        static LogTap()
        {
            Application.logMessageReceived -= Heard;
            Application.logMessageReceived += Heard;
            CompilationPipeline.assemblyCompilationFinished += (assembly, messages) =>
            {
                foreach (CompilerMessage m in messages)
                {
                    if (m.type == CompilerMessageType.Error) Write("COMPILE " + m.file + ":" + m.line + " " + m.message);
                }
            };
            Write("---- scripts loaded");
        }

        private static void Heard(string text, string stack, LogType type)
        {
            bool bad = type == LogType.Error || type == LogType.Exception || type == LogType.Assert;
            Write(type + " " + text + (bad ? "\n" + stack : ""));
        }

        private static void Write(string line)
        {
            try { File.AppendAllText(Path, DateTime.Now.ToString("HH:mm:ss ") + line + "\n"); }
            catch (IOException) { }
        }
    }
}
