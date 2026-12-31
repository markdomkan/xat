using System.ComponentModel;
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
    public LoginFormViewModel Model
    {
        get;
        set
        {
            field = value;
            value.PropertyChanged += OnFormChanged;
        }
    } = null!;

    void OnFormChanged(object? sender, PropertyChangedEventArgs e)
    {
        // The fields are drawn later.
        if (e.PropertyName == nameof(Model.Fields) && Model.IsActive) DispatcherQueue.TryEnqueue(FocusFirstField);
    }

    void FocusFirstField() => (FocusManager.FindFirstFocusableElement(FieldList) as Control)?.Focus(FocusState.Programmatic);

    void OnKeyDown(object sender, KeyRoutedEventArgs e)
    {
        // On the button, Enter already presses it.
        if (e.Key != VirtualKey.Enter || e.OriginalSource is Button) return;
        e.Handled = true;
        Model.Submit();
    }
}
