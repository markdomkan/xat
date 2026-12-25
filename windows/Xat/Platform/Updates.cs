using System;
using System.Diagnostics;
using System.IO;
using System.Threading.Tasks;
using Velopack;
using Velopack.Sources;

namespace Xat.Platform;

/// <summary>Downloads new versions from GitHub Releases. They install on "Restart" or the next time Xat opens.</summary>
sealed class Updates
{
    const string Repository = "https://github.com/markdomkan/xat";
    static readonly TimeSpan Interval = TimeSpan.FromHours(6);

    readonly UpdateManager _manager = new(Source());
    VelopackAsset? _ready;

    /// <summary>Raised from a background thread with the version that is ready to install.</summary>
    public event Action<string>? Ready;

    /// <summary>A folder in XAT_UPDATE_FEED replaces GitHub, to test an update without publishing it.</summary>
    static IUpdateSource Source() =>
        Environment.GetEnvironmentVariable("XAT_UPDATE_FEED") is { Length: > 0 } folder
            ? new SimpleFileSource(new DirectoryInfo(folder))
            : new GithubSource(Repository, null, false);

    public void Start()
    {
        // Builds that did not come from the installer cannot update themselves.
        if (_manager.IsInstalled) _ = Task.Run(CheckForever);
    }

    async Task CheckForever()
    {
        while (true)
        {
            try
            {
                if (await _manager.CheckForUpdatesAsync() is { } update)
                {
                    await _manager.DownloadUpdatesAsync(update);
                    _ready = update.TargetFullRelease;
                    Ready?.Invoke(_ready.Version.ToString());
                }
            }
            catch (Exception ex)
            {
                // Offline or GitHub is down: the next check tries again.
                Debug.WriteLine(ex);
            }
            await Task.Delay(Interval);
        }
    }

    /// <summary>Closes Xat, installs the downloaded version and opens it again.</summary>
    public void Restart()
    {
        if (_ready != null) _manager.ApplyUpdatesAndRestart(_ready);
    }
}
