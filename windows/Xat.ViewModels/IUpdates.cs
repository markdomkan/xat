using System.Threading.Tasks;

namespace Xat.ViewModels;

/// <summary>Where new versions of Xat come from.</summary>
public interface IUpdates
{
    /// <summary>False for a copy that can't update itself, because it did not come from the installer.</summary>
    bool CanUpdate { get; }

    /// <summary>Downloads the newest version and returns it, or null when this one is the newest.</summary>
    Task<string?> DownloadNewestAsync();
}
