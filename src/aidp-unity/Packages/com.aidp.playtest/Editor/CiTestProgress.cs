using System;
using System.IO;
using Newtonsoft.Json;
using Newtonsoft.Json.Linq;
using UnityEditor;
using UnityEditor.TestTools.TestRunner.Api;
using UnityEngine;

namespace Aidp.Playtest.Editor
{
    /// <summary>
    /// Avancement en direct des tests : une ligne JSON par evenement dans le fichier AIDP_TEST_PROGRESS (inactif sans la variable).
    /// Les callbacks sont reenregistres a chaque domain reload. Une erreur d'ecriture n'atteint jamais les tests.
    /// </summary>
    [InitializeOnLoad]
    public static class CiTestProgress
    {
        private const string FileVariable = "AIDP_TEST_PROGRESS";
        private const int MaxMessageLength = 2000;
        private const int MaxStackLength = 4000;

        static CiTestProgress()
        {
            string file = Environment.GetEnvironmentVariable(FileVariable);
            if (string.IsNullOrEmpty(file))
                return;
            var api = ScriptableObject.CreateInstance<TestRunnerApi>();
            api.RegisterCallbacks(new Callbacks(file));
        }

        private sealed class Callbacks : ICallbacks
        {
            private readonly string _file;

            public Callbacks(string file)
            {
                _file = file;
            }

            public void RunStarted(ITestAdaptor testsToRun)
            {
                Append("run_started", line =>
                {
                    var tests = new JArray();
                    Collect(testsToRun, tests);
                    line["tests"] = tests;
                });
            }

            public void TestStarted(ITestAdaptor test)
            {
                if (!test.IsSuite)
                    Append("test_started", line => line["name"] = test.FullName);
            }

            public void TestFinished(ITestResultAdaptor result)
            {
                if (result.Test.IsSuite)
                    return;
                Append("test_finished", line =>
                {
                    line["name"] = result.Test.FullName;
                    line["seconds"] = result.Duration;
                    switch (result.TestStatus)
                    {
                        case TestStatus.Passed:
                            line["status"] = "passed";
                            break;
                        case TestStatus.Failed:
                            line["status"] = "failed";
                            line["message"] = Truncate(result.Message, MaxMessageLength);
                            line["stack"] = Truncate(result.StackTrace, MaxStackLength);
                            break;
                        default:
                            line["status"] = "skipped";
                            break;
                    }
                });
            }

            public void RunFinished(ITestResultAdaptor result)
            {
                Append("run_finished", line => { });
            }

            private static void Collect(ITestAdaptor node, JArray tests)
            {
                if (node.HasChildren)
                {
                    foreach (ITestAdaptor child in node.Children)
                        Collect(child, tests);
                    return;
                }

                if (node.IsSuite)
                    return;
                string suffix = "." + node.Name;
                string group = node.FullName.EndsWith(suffix, StringComparison.Ordinal)
                    ? node.FullName.Substring(0, node.FullName.Length - suffix.Length)
                    : node.Parent?.FullName ?? string.Empty;
                tests.Add(new JObject { ["name"] = node.FullName, ["group"] = group });
            }

            private static string Truncate(string text, int length)
            {
                return text == null || text.Length <= length ? text : text.Substring(0, length);
            }

            private void Append(string eventName, Action<JObject> fill)
            {
                try
                {
                    var line = new JObject { ["event"] = eventName, ["at"] = DateTimeOffset.UtcNow.ToUnixTimeMilliseconds() };
                    fill(line);
                    File.AppendAllText(_file, line.ToString(Formatting.None) + "\n");
                }
                catch (Exception e)
                {
                    Debug.LogWarning("[Aidp] test progress not written: " + e.Message);
                }
            }
        }
    }
}
