using Microsoft.UI.Xaml.Controls;
using Xat.ViewModels;

namespace Xat.Views;

/// <summary>The preview of the link that is being typed.</summary>
public sealed partial class DraftLinkCard : UserControl
{
    public DraftLinkCard() => InitializeComponent();

    /// <summary>The composer sets it before the view loads.</summary>
    public DraftLinkViewModel Model { get; set; } = null!;
}
