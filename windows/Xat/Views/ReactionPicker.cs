using System;
using System.Linq;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using uniffi.xat_core;
using Xat.ViewModels;

namespace Xat.Views;

/// <summary>The most common emojis to react with, and all the others behind the plus button.</summary>
sealed class ReactionPicker
{
    const double AllWidth = 340, AllHeight = 260;
    const double CellSize = 38, CellFontSize = 22;

    readonly Flyout _flyout = new() { Placement = FlyoutPlacementMode.Top };
    readonly StackPanel _content = new() { Spacing = 10 };
    readonly StackPanel _quick = new() { Orientation = Orientation.Horizontal, Spacing = 4 };
    readonly ConversationViewModel _conversation;
    readonly Action<string> _choose;

    ReactionPicker(ConversationViewModel conversation, MessageRow message, Action<string> choose)
    {
        _conversation = conversation;
        _choose = choose;
        foreach (var emoji in conversation.QuickReactions)
        {
            var button = EmojiButton.WithEmoji(emoji, () => Choose(emoji));
            if (message.IsMyReaction(emoji)) button.Background = Theme.Accent;
            _quick.Children.Add(button);
        }
        _quick.Children.Add(EmojiButton.WithIcon(Glyphs.Add, Texts.T(TextKey.MoreEmojis), ShowAll));
        _content.Children.Add(_quick);
        _flyout.Content = _content;
    }

    /// <summary>`choose` runs once the flyout is closed.</summary>
    public static void Show(FrameworkElement target, ConversationViewModel conversation, MessageRow message, Action<string> choose) =>
        new ReactionPicker(conversation, message, choose)._flyout.ShowAt(target);

    void Choose(string emoji)
    {
        _flyout.Closed += (_, _) => _choose(emoji);
        _flyout.Hide();
    }

    /// <summary>In place of the plus button, which is the last one.</summary>
    void ShowAll()
    {
        _quick.Children.RemoveAt(_quick.Children.Count - 1);
        var search = new TextBox { PlaceholderText = Texts.T(TextKey.SearchEmoji) };
        var all = EmojiGrid();
        var nothing = new TextBlock
        {
            Text = Texts.T(TextKey.NoEmojiFound),
            Foreground = Theme.SecondaryText,
            HorizontalAlignment = HorizontalAlignment.Center,
            VerticalAlignment = VerticalAlignment.Center,
        };
        void Find()
        {
            var found = _conversation.Emojis(search.Text).SelectMany(g => g.Emojis).Select(e => e.Emoji).ToList();
            all.ItemsSource = found;
            nothing.Visibility = found.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
        }
        all.Loaded += (_, _) => Find();
        search.TextChanged += (_, _) => Find();
        _content.Children.Add(search);
        _content.Children.Add(new Grid { Children = { all, nothing } });
        search.Focus(FocusState.Programmatic);
    }

    GridView EmojiGrid()
    {
        var grid = new GridView
        {
            Width = AllWidth,
            Height = AllHeight,
            ItemContainerStyle = EmojiCell(),
            // Hundreds of cells coming in at once flicker, and can stay blank.
            ItemContainerTransitions = [],
            SelectionMode = ListViewSelectionMode.None,
            IsItemClickEnabled = true,
        };
        grid.ItemClick += (_, e) => Choose((string)e.ClickedItem);
        return grid;
    }

    /// <summary>The cells have their own font, so they don't take the one of the grid.</summary>
    static Style EmojiCell() => new(typeof(GridViewItem))
    {
        BasedOn = (Style)Application.Current.Resources["DefaultGridViewItemStyle"],
        Setters =
        {
            new Setter(Control.FontFamilyProperty, EmojiButton.Font),
            new Setter(Control.FontSizeProperty, CellFontSize),
            new Setter(Control.PaddingProperty, new Thickness(0)),
            new Setter(Control.HorizontalContentAlignmentProperty, HorizontalAlignment.Center),
            new Setter(Control.VerticalContentAlignmentProperty, VerticalAlignment.Center),
            new Setter(FrameworkElement.WidthProperty, CellSize),
            new Setter(FrameworkElement.HeightProperty, CellSize),
            new Setter(FrameworkElement.MinWidthProperty, 0.0),
            new Setter(FrameworkElement.MinHeightProperty, 0.0),
            new Setter(FrameworkElement.MarginProperty, new Thickness(0, 0, 2, 2)),
        },
    };
}
