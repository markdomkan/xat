using System;
using System.Diagnostics;
using System.IO;
using System.Threading;
using System.Threading.Tasks;
using Velopack;
using Velopack.Sources;
using Xat.ViewModels;

namespace Xat.Platform;

/// <summary>Downloads new versions from GitHub Releases. They install on "Restart" or the next time Xat opens.</summary>
sealed class Updates : IUpdates
{
    const string Repository = "https://github.com/markdomkan/xat";
    static readonly TimeSpan Interval = TimeSpan.FromHours(6);

    readonly UpdateManager _manager = new(Source());
    /// <summary>The user can ask while the periodic check is downloading: both get the same search.</summary>
    readonly Lock _gate = new();
    Task<string?>? _search;
    VelopackAsset? _ready;

    /// <summary>Raised from a background thread with a version that the periodic check downloaded.</summary>
    public event Action<string>? Ready;

    /// <summary>A folder in XAT_UPDATE_FEED replaces GitHub, to test an update without publishing it.</summary>
    static IUpdateSource Source() =>
        Environment.GetEnvironmentVariable("XAT_UPDATE_FEED") is { Length: > 0 } folder
            ? new SimpleFileSource(new DirectoryInfo(folder))
            : new GithubSource(Repository, null, false);

    public bool CanUpdate => _manager.IsInstalled;

    public void Start()
    {
        if (CanUpdate) _ = Task.Run(CheckForever);
    }

    public Task<string?> DownloadNewestAsync()
    {
        lock (_gate)
        {
            if (_search is not { IsCompleted: false }) _search = Task.Run(Download);
            return _search;
        }
    }

    async Task<string?> Download()
    {
        if (await _manager.CheckForUpdatesAsync() is not { } update) return null;
        await _manager.DownloadUpdatesAsync(update);
        _ready = update.TargetFullRelease;
        return _ready.Version.ToString();
    }

    async Task CheckForever()
    {
        while (true)
        {
            try
            {
                if (await DownloadNewestAsync() is { } version) Ready?.Invoke(version);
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
