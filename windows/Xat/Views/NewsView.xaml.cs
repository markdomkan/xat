using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Xat.ViewModels;

namespace Xat.Views;

/// <summary>What is new, after an update.</summary>
public sealed partial class NewsView : UserControl
{
    public NewsView()
    {
        InitializeComponent();
        RegisterPropertyChangedCallback(VisibilityProperty, (_, _) => TakeFocus());
    }

    /// <summary>The window sets it before the view loads.</summary>
    public MainViewModel Model { get; set; } = null!;

    /// <summary>Keys only reach a window that has the focus somewhere. It waits for the layout, which shows the button.</summary>
    void TakeFocus()
    {
        if (Visibility == Visibility.Visible) DispatcherQueue.TryEnqueue(() => Close.Focus(FocusState.Programmatic));
    }
}
