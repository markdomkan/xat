using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Xat.ViewModels;

namespace Xat.Views;

/// <summary>The initial of a channel on its colour.</summary>
public sealed partial class ChannelIcon : UserControl
{
    public static readonly DependencyProperty ChannelProperty =
        DependencyProperty.Register(nameof(Channel), typeof(ChannelRow), typeof(ChannelIcon), new PropertyMetadata(null));

    public ChannelIcon() => InitializeComponent();

    public ChannelRow Channel
    {
        get => (ChannelRow)GetValue(ChannelProperty);
        set => SetValue(ChannelProperty, value);
    }
}
