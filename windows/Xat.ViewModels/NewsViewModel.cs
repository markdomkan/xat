using System.Collections.Generic;
using System.Linq;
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

    public void Refresh()
    {
        var releases = core.News();
        // The same news stay as they are, or the view would draw them again and lose its place.
        if (!releases.Select(r => r.Version).SequenceEqual(Releases.Select(r => r.Version))) Releases = releases.ToList();
    }

    public void Dismiss()
    {
        core.DismissNews();
        Refresh();
    }
}
