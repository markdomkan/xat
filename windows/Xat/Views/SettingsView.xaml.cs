using System;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using uniffi.xat_core;
using Xat.ViewModels;

namespace Xat.Views;

/// <summary>The version of Xat and its updates, its language, and the channels.</summary>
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

    /// <summary>The one of the row of a button.</summary>
    static ChannelRow ChannelOf(object button) => (ChannelRow)((FrameworkElement)button).Tag;

    void OnAdd(object sender, RoutedEventArgs e) => Model.Accounts.Link(ChannelOf(sender));

    async void OnLogOut(object sender, RoutedEventArgs e)
    {
        var channel = ChannelOf(sender);
        var dialog = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = Texts.T(TextKey.LogOutTitle, channel.Name),
            Content = channel.Item.LogOutWarning,
            PrimaryButtonText = Texts.T(TextKey.LogOut),
            CloseButtonText = Texts.T(TextKey.Cancel),
            DefaultButton = ContentDialogButton.Close,
        };
        if (await dialog.ShowAsync() == ContentDialogResult.Primary) Model.Accounts.LogOut(channel);
    }
}
