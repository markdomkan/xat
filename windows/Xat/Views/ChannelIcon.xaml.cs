using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Xat.Views;

/// <summary>The initial of a channel on its colour.</summary>
public sealed partial class ChannelIcon : UserControl
{
    public static readonly DependencyProperty InitialProperty =
        DependencyProperty.Register(nameof(Initial), typeof(string), typeof(ChannelIcon), new PropertyMetadata(""));

    public static readonly DependencyProperty ColorProperty =
        DependencyProperty.Register(nameof(Color), typeof(uint), typeof(ChannelIcon), new PropertyMetadata(0u));

    public ChannelIcon() => InitializeComponent();

    public string Initial
    {
        get => (string)GetValue(InitialProperty);
        set => SetValue(InitialProperty, value);
    }

    /// <summary>0xRRGGBB.</summary>
    public uint Color
    {
        get => (uint)GetValue(ColorProperty);
        set => SetValue(ColorProperty, value);
    }
}
