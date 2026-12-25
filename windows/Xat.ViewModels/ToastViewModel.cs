using System;
using System.Threading.Tasks;
using CommunityToolkit.Mvvm.ComponentModel;

namespace Xat.ViewModels;

/// <summary>A notice that goes away by itself.</summary>
public sealed partial class ToastViewModel : ObservableObject
{
    static readonly TimeSpan Duration = TimeSpan.FromSeconds(4);

    int _shown;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsVisible))]
    public partial string Text { get; private set; } = "";

    public bool IsVisible => Text.Length > 0;

    public void Show(string text)
    {
        Text = text;
        _ = HideLater(++_shown);
    }

    async Task HideLater(int toast)
    {
        await Task.Delay(Duration);
        if (toast == _shown) Text = "";
    }
}
