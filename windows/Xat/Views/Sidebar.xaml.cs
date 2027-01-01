using System;
using System.Linq;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using uniffi.xat_core;
using Xat.ViewModels;

namespace Xat.Views;

/// <summary>The search box, the notices and the chats, at the left of the conversation.</summary>
public sealed partial class Sidebar : UserControl
{
    public Sidebar()
    {
        InitializeComponent();
        // The chat of a notification may have opened before the list was on screen.
        Loaded += (_, _) => SelectOpenChat();
    }

    /// <summary>The window sets it before the view loads.</summary>
    public MainViewModel Model
    {
        get;
        set
        {
            field = value;
            value.ChatList.Synced += SelectOpenChat;
            value.PropertyChanged += (_, e) =>
            {
                if (e.PropertyName == nameof(value.Selected)) SelectOpenChat();
            };
        }
    } = null!;

    /// <summary>The user wants to install the new version now.</summary>
    public event Action? RestartRequested;

    void OnRestart(object sender, RoutedEventArgs e) => RestartRequested?.Invoke();

    void SelectOpenChat() => Chats.SelectedItem = Model.ChatList.Chats.FirstOrDefault(c => c.Id == Model.Selected);

    void OnChatSelected(object sender, SelectionChangedEventArgs e)
    {
        if (!Model.ChatList.IsSyncing && Chats.SelectedItem is ChatRow chat) Model.Select(chat.Id);
    }

    void OnNameSomeone(object sender, RoutedEventArgs e)
    {
        Model.ChatList.NameSomeone();
        SearchBox.Focus(FocusState.Programmatic);
    }

    void OnSearchLeft(object sender, RoutedEventArgs e) => Model.ChatList.IsNamingSomeone = false;

    void OnNewChat(object sender, RoutedEventArgs e) => Model.Start((NewChat)((FrameworkElement)sender).Tag);

    void OnChatContainerChanging(ListViewBase sender, ContainerContentChangingEventArgs args)
    {
        if (!args.InRecycleQueue && args.Item is ChatRow chat) Model.ChatList.Seen(chat);
    }
}
