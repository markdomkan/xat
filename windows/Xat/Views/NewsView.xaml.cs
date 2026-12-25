using Microsoft.UI.Xaml.Controls;
using Xat.ViewModels;

namespace Xat.Views;

/// <summary>What is new, after an update.</summary>
public sealed partial class NewsView : UserControl
{
    public NewsView() => InitializeComponent();

    /// <summary>The window sets it before the view loads.</summary>
    public MainViewModel Model { get; set; } = null!;
}
