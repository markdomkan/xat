using System;
using System.Threading.Tasks;
using Velopack;
using Velopack.Sources;

namespace Xat;

/// Downloads new versions from GitHub Releases. They install on "Restart" or the next time Xat opens.
sealed class Updates
{
    const string Repository = "https://github.com/markdomkan/xat";
    static readonly TimeSpan Interval = TimeSpan.FromHours(6);

    readonly UpdateManager manager = new(Source());
    VelopackAsset? ready;

    /// Raised from a background thread with the version that is ready to install.
    public event Action<string>? Ready;

    /// A folder in XAT_UPDATE_FEED replaces GitHub, to test an update without publishing it.
    static IUpdateSource Source() =>
        Environment.GetEnvironmentVariable("XAT_UPDATE_FEED") is { Length: > 0 } folder
            ? new SimpleFileSource(new System.IO.DirectoryInfo(folder))
            : new GithubSource(Repository, null, false);

    public void Start()
    {
        // Builds that did not come from the installer cannot update themselves.
        if (manager.IsInstalled) _ = Task.Run(CheckForever);
    }

    async Task CheckForever()
    {
        while (true)
        {
            try
            {
                if (await manager.CheckForUpdatesAsync() is { } update)
                {
                    await manager.DownloadUpdatesAsync(update);
                    ready = update.TargetFullRelease;
                    Ready?.Invoke(ready.Version.ToString());
                }
            }
            catch (Exception ex)
            {
                // Offline or GitHub is down: the next check tries again.
                System.Diagnostics.Debug.WriteLine(ex);
            }
            await Task.Delay(Interval);
        }
    }

    /// Closes Xat, installs the downloaded version and opens it again.
    public void Restart()
    {
        if (ready != null) manager.ApplyUpdatesAndRestart(ready);
    }
}
