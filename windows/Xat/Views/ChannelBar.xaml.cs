using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Xat.ViewModels;

namespace Xat.Views;

/// <summary>Beside the chats: all of them, or only the ones of a channel.</summary>
public sealed partial class ChannelBar : UserControl
{
    public ChannelBar() => InitializeComponent();

    /// <summary>The sidebar sets it before the view loads.</summary>
    public ChatListViewModel Model { get; set; } = null!;

    void OnChosen(object sender, RoutedEventArgs e) => Model.Filter((FilterRow)((FrameworkElement)sender).Tag);
}
