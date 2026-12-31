using System;
using System.Linq;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using uniffi.xat_core;
using Xat.ViewModels;

namespace Xat.Views;

/// <summary>The version of Xat and its updates, its language, and logging out.</summary>
public sealed partial class SettingsView : UserControl
{
    public SettingsView() => InitializeComponent();

    /// <summary>The window sets it before the view loads.</summary>
    public MainViewModel Model { get; set; } = null!;

    /// <summary>The window sets it before the view loads.</summary>
    public LanguageViewModel Languages { get; set; } = null!;

    /// <summary>The user wants to install the new version now.</summary>
    public event Action? RestartRequested;

    /// <summary>The user wants to start Xat again now, in the chosen language.</summary>
    public event Action? LanguageRestartRequested;

    async void OnCheckForUpdates(object sender, RoutedEventArgs e) => await Model.Updates.CheckAsync();

    async void OnShowNews(object sender, RoutedEventArgs e) => await Model.News.RecallAsync();

    void OnRestart(object sender, RoutedEventArgs e) => RestartRequested?.Invoke();

    void OnRestartForLanguage(object sender, RoutedEventArgs e) => LanguageRestartRequested?.Invoke();

    async void OnLogOut(object sender, RoutedEventArgs e)
    {
        if (Model.Accounts.Linked.FirstOrDefault() is not { } account) return;
        var dialog = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = Texts.T(TextKey.LogOutTitle),
            Content = account.LogOutWarning,
            PrimaryButtonText = Texts.T(TextKey.LogOut),
            CloseButtonText = Texts.T(TextKey.Cancel),
            DefaultButton = ContentDialogButton.Close,
        };
        if (await dialog.ShowAsync() == ContentDialogResult.Primary) Model.Accounts.LogOut(account);
    }
}
