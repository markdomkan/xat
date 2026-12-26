using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using CommunityToolkit.Mvvm.ComponentModel;
using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>What is new, after an update.</summary>
public sealed partial class NewsViewModel(ICore core) : ObservableObject
{
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(HasNews))]
    public partial IReadOnlyList<ReleaseItem> Releases { get; private set; } = [];

    public bool HasNews => Releases.Count > 0;

    [ObservableProperty]
    public partial bool CanRecall { get; private set; } = true;

    [ObservableProperty]
    public partial bool HasFailed { get; private set; }

    /// <summary>Show again the notes of this version.</summary>
    public async Task RecallAsync()
    {
        CanRecall = false;
        HasFailed = !await Task.Run(core.RecallNews);
        CanRecall = true;
        Refresh();
    }

    public void Refresh()
    {
        var releases = core.News();
        // The same news stay as they are, or the view would draw them again and lose its place.
        if (!releases.Select(r => r.Version).SequenceEqual(Releases.Select(r => r.Version))) Releases = [.. releases];
    }

    public void Dismiss()
    {
        core.DismissNews();
        Refresh();
    }
}
