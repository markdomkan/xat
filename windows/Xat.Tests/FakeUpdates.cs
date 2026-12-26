using System.Threading.Tasks;
using Xat.ViewModels;

namespace Xat.Tests;

/// <summary>Finds whatever the test says.</summary>
sealed class FakeUpdates : IUpdates
{
    public bool CanUpdate { get; set; } = true;
    public Task<string?> Newest { get; set; } = Task.FromResult<string?>(null);

    public Task<string?> DownloadNewestAsync() => Newest;
}
