using Microsoft.UI.Xaml.Controls;
using Xat.ViewModels;

namespace Xat.Views;

/// <summary>The voice note that is being recorded, in place of the text.</summary>
public sealed partial class VoiceBar : UserControl
{
    public VoiceBar() => InitializeComponent();

    /// <summary>The composer sets it before the view loads.</summary>
    public MainViewModel Model { get; set; } = null!;
}
