using System;
using System.Linq;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using uniffi.xat_core;
using Windows.System;
using Xat.ViewModels;

namespace Xat.Views;

/// <summary>The messages of the open chat.</summary>
public sealed partial class MessageList : UserControl
{
    /// <summary>Pixels from the end that still count as being there.</summary>
    const double EndMargin = 2;

    ScrollViewer? _scroller;

    public MessageList() => InitializeComponent();

    /// <summary>The conversation sets it before the view loads.</summary>
    public MainViewModel Model
    {
        get;
        set
        {
            field = value;
            value.Conversation.ScrollRequested += row => Messages.ScrollIntoView(row, ScrollIntoViewAlignment.Leading);
        }
    } = null!;

    /// <summary>The user has just reacted to a message: the focus was in the flyout of the emojis.</summary>
    public event Action? Reacted;

    static MessageRow? RowOf(object source) => (source as FrameworkElement)?.DataContext as MessageRow;

    void OnContainerChanging(ListViewBase sender, ContainerContentChangingEventArgs args)
    {
        FollowTheEnd();
        if (!args.InRecycleQueue && args.Item is MessageRow message) Model.Files.Seen(message);
        // Another message will use this container, and the pointer may not have left it.
        else if ((args.ItemContainer.ContentTemplateRoot as Panel)?.Children.OfType<Grid>().FirstOrDefault() is Grid row) ShowReactButton(row, false);
    }

    /// <summary>
    /// `KeepLastItemInView` follows the new messages, but it also scrolls down when a message gets a new row (a reaction,
    /// an edit) and only a part of the last one is on screen. So it is only for when the end is on screen.
    /// </summary>
    void FollowTheEnd()
    {
        if (_scroller != null || ScrollerOf(Messages) is not ScrollViewer scroller) return;
        _scroller = scroller;
        scroller.ViewChanged += (_, _) =>
        {
            if (Messages.ItemsPanelRoot is not ItemsStackPanel panel) return;
            var isAtEnd = scroller.ScrollableHeight - scroller.VerticalOffset < EndMargin;
            panel.ItemsUpdatingScrollMode = isAtEnd ? ItemsUpdatingScrollMode.KeepLastItemInView : ItemsUpdatingScrollMode.KeepItemsInView;
        };
    }

    static ScrollViewer? ScrollerOf(DependencyObject parent)
    {
        for (var i = 0; i < VisualTreeHelper.GetChildrenCount(parent); i++)
        {
            var child = VisualTreeHelper.GetChild(parent, i);
            if ((child as ScrollViewer ?? ScrollerOf(child)) is ScrollViewer found) return found;
        }
        return null;
    }

    void OnVisualTapped(object sender, TappedRoutedEventArgs e) => OpenFileOf(sender);

    void OnDocumentClicked(object sender, RoutedEventArgs e) => OpenFileOf(sender);

    void OpenFileOf(object sender)
    {
        if (RowOf(sender) is MessageRow message) Model.Files.Open(message);
    }

    void OnPlayClicked(object sender, RoutedEventArgs e)
    {
        if (RowOf(sender) is MessageRow message) Model.Player.PlayOrPause(message);
    }

    void OnWaveformSeek(Waveform sender, double fraction)
    {
        if (RowOf(sender) is MessageRow message) Model.Player.PlayFrom(message, fraction);
    }

    async void OnLinkTapped(object sender, TappedRoutedEventArgs e)
    {
        if (RowOf(sender)?.Link is not LinkItem link) return;
        e.Handled = true;
        if (Uri.TryCreate(link.Url, UriKind.Absolute, out var uri)) await Launcher.LaunchUriAsync(uri);
    }

    void OnQuoteTapped(object sender, TappedRoutedEventArgs e)
    {
        if (RowOf(sender)?.Quote is not QuoteItem quote) return;
        e.Handled = true;
        Model.Conversation.ShowQuoted(quote.Id);
    }

    void OnPointerEntered(object sender, PointerRoutedEventArgs e) => ShowReactButton((Grid)sender, true);

    void OnPointerExited(object sender, PointerRoutedEventArgs e) => ShowReactButton((Grid)sender, false);

    static void ShowReactButton(Grid row, bool isVisible)
    {
        var button = row.Children.OfType<Button>().First();
        button.Opacity = isVisible ? 1 : 0;
    }

    void OnReactClicked(object sender, RoutedEventArgs e)
    {
        if (RowOf(sender) is MessageRow message) PickReaction((Button)sender, message);
    }

    void OnReactionsClicked(object sender, RoutedEventArgs e)
    {
        if (RowOf(sender) is MessageRow message) ReactorsFlyout.Show((Button)sender, message, emoji => React(message, emoji));
    }

    void PickReaction(FrameworkElement target, MessageRow message) =>
        ReactionPicker.Show(target, Model.Conversation, message, emoji => React(message, emoji));

    void React(MessageRow message, string emoji)
    {
        Reacted?.Invoke();
        Model.Conversation.React(message, emoji);
    }

    void OnRightTapped(object sender, RightTappedRoutedEventArgs e)
    {
        if (RowOf(e.OriginalSource) is not MessageRow message || e.OriginalSource is not FrameworkElement target) return;
        // After the menu closes, or it would take the emojis with it.
        void React() => DispatcherQueue.TryEnqueue(() => PickReaction(target, message));
        void Delete() => _ = DeleteDialog.Ask(XamlRoot, Model.Conversation, message);
        var menu = new MessageMenu(Model, message, React, Delete);
        menu.Build().ShowAt(target, e.GetPosition(target));
        e.Handled = true;
    }
}
