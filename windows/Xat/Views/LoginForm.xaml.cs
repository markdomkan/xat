using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Windows.System;
using Xat.ViewModels;

namespace Xat.Views;

/// <summary>The form that a channel asks to fill in to log in.</summary>
public sealed partial class LoginForm : UserControl
{
    public LoginForm() => InitializeComponent();

    /// <summary>Set before the view loads.</summary>
    public LoginFormViewModel Model { get; set; } = null!;

    // The fields are drawn after the form is asked for, so each one says when it is there.
    void OnFieldLoaded(object sender, RoutedEventArgs e)
    {
        if (sender is not Control { Visibility: Visibility.Visible, DataContext: LoginFieldRow row } field) return;
        // Later, or what is closing meanwhile takes the focus back.
        if (Model.Fields.Count > 0 && row == Model.Fields[0]) DispatcherQueue.TryEnqueue(() => field.Focus(FocusState.Programmatic));
    }

    void OnKeyDown(object sender, KeyRoutedEventArgs e)
    {
        // On the button, Enter already presses it.
        if (e.Key != VirtualKey.Enter || e.OriginalSource is Button) return;
        e.Handled = true;
        Model.Submit();
    }
}
