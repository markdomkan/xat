using Microsoft.UI.Xaml.Controls;
using Xat.ViewModels;

namespace Xat.Views;

/// <summary>The open chat: who it is with, its messages and the box to write.</summary>
public sealed partial class ConversationView : UserControl
{
    public ConversationView()
    {
        InitializeComponent();
        Messages.Reacted += Composer.FocusDraft;
    }

    /// <summary>The window sets it before the view loads.</summary>
    public MainViewModel Model
    {
        get;
        set
        {
            field = value;
            Messages.Model = value;
            Composer.Model = value;
        }
    } = null!;
}
