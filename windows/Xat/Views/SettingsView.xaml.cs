using System;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using uniffi.xat_core;
using Xat.ViewModels;

namespace Xat.Views;

/// <summary>The version of Xat, and logging out.</summary>
public sealed partial class SettingsView : UserControl
{
    public SettingsView() => InitializeComponent();

    /// <summary>The window sets it before the view loads.</summary>
    public MainViewModel Model { get; set; } = null!;

    async void OnLogOut(object sender, RoutedEventArgs e)
    {
        var dialog = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = Texts.T(TextKey.LogOutTitle),
            Content = Model.Account.LogOutWarning,
            PrimaryButtonText = Texts.T(TextKey.LogOut),
            CloseButtonText = Texts.T(TextKey.Cancel),
            DefaultButton = ContentDialogButton.Close,
        };
        if (await dialog.ShowAsync() == ContentDialogResult.Primary) Model.Account.LogOut();
    }
}
