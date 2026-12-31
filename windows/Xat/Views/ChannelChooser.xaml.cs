using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Xat.ViewModels;

namespace Xat.Views;

/// <summary>The first screen without any account: where to get in.</summary>
public sealed partial class ChannelChooser : UserControl
{
    public ChannelChooser() => InitializeComponent();

    /// <summary>The window sets it before the view loads.</summary>
    public AccountsViewModel Model { get; set; } = null!;

    void OnContinue(object sender, RoutedEventArgs e) => Model.Link((ChannelRow)((FrameworkElement)sender).Tag);
}
