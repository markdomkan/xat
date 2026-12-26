using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Windows.System;
using Xat.ViewModels;

namespace Xat.Views;

/// <summary>What is new, after an update.</summary>
public sealed partial class NewsView : UserControl
{
    public NewsView()
    {
        InitializeComponent();
        // Keys only reach a window that has the focus somewhere. The button has no size until it is shown.
        Close.SizeChanged += (_, _) => Close.Focus(FocusState.Programmatic);
    }

    /// <summary>The window sets it before the view loads.</summary>
    public MainViewModel Model { get; set; } = null!;

    void OnKeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key != VirtualKey.Escape) return;
        e.Handled = true;
        Model.News.Dismiss();
    }
}
