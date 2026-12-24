using System.Collections;
using NUnit.Framework;
using UnityEngine.TestTools;

namespace Aidp.Playtest.TestSupport
{
    /// <summary>
    /// Base des tests PlayMode de non-regression : un test par fichier de scenario. Dans le jeu :
    /// <c>public class ScenarioPlayModeTests : PlaytestScenarioTestBase { }</c> dans un asmdef de tests PlayMode.
    /// </summary>
    public abstract class PlaytestScenarioTestBase
    {
        [UnityTest]
        public IEnumerator RunScenario([ValueSource(typeof(PlaytestScenarioSource), nameof(PlaytestScenarioSource.Paths))] string path)
        {
            if (path == PlaytestScenarioSource.NoScenario)
                Assert.Ignore("no scenario file under " + PlaytestScenarioSource.Directory);

            string root = PlaytestPaths.ProjectRoot;
            string json = AidpFileStore.ReadText(System.IO.Path.Combine(root, path));
            Scenario scenario = ScenarioParser.Parse(json, System.IO.Path.GetFileNameWithoutExtension(path));

            var options = new PlaytestOptions { ProjectRoot = root };
            PlaytestResult result = null;
            if (string.IsNullOrEmpty(System.Environment.GetEnvironmentVariable(PlaytestConstants.FilmEnvironmentVariable)))
            {
                var runner = new PlaytestRunner(PlaytestRegistry.FromLoadedAssemblies(), options);
                result = new PlaytestResult(scenario.Id);
                yield return runner.Run(scenario, result);
            }
            else
            {
                options.GifFrameIntervalMs = PlaytestConstants.GifFrameIntervalMs;
                PlaytestRunnerHost.Launch(scenario, options, done => result = done);
                while (result == null)
                    yield return null;
            }

            Assert.That(result.Error, Is.Null, "scenario " + scenario.Id + " failed: " + result.Error);
            Assert.That(result.Passed, Is.True, "scenario " + scenario.Id + ":\n" + result.Summary());
        }
    }
}
