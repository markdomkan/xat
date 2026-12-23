using System;
using System.Linq;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;
using uniffi.xat_core;
using Xat.ViewModels;

namespace Xat;

/// What opens to react to a message, and to see who reacted.
static class ReactionFlyouts
{
    static readonly FontFamily EmojiFont = new("Segoe UI Emoji");

    /// The most common emojis, and all the others behind the plus button. `choose` runs once the flyout is closed.
    public static void Pick(FrameworkElement target, MainViewModel model, MessageRow message, Action<string> choose)
    {
        var flyout = new Flyout { Placement = FlyoutPlacementMode.Top };
        void Choose(string emoji)
        {
            flyout.Closed += (_, _) => choose(emoji);
            flyout.Hide();
        }

        var quick = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 4 };
        foreach (var emoji in model.QuickReactions)
        {
            var choice = RoundButton(new TextBlock { Text = emoji, FontFamily = EmojiFont, FontSize = 20 }, emoji);
            if (message.IsMyReaction(emoji)) choice.Background = Ui.Accent;
            choice.Click += (_, _) => Choose(emoji);
            quick.Children.Add(choice);
        }
        var content = new StackPanel { Spacing = 10, Children = { quick } };
        var more = RoundButton(new FontIcon { Glyph = "\uE710", FontSize = 14 }, Texts.T(TextKey.MoreEmojis));
        more.Click += (_, _) =>
        {
            quick.Children.Remove(more);
            var search = new TextBox { PlaceholderText = Texts.T(TextKey.SearchEmoji) };
            var all = new GridView
            {
                Width = 340,
                Height = 260,
                ItemContainerStyle = EmojiCell(),
                // Hundreds of cells coming in at once flicker, and can stay blank.
                ItemContainerTransitions = [],
                SelectionMode = ListViewSelectionMode.None,
                IsItemClickEnabled = true,
            };
            var nothing = new TextBlock
            {
                Text = Texts.T(TextKey.NoEmojiFound),
                Foreground = Ui.Res("TextFillColorSecondaryBrush"),
                HorizontalAlignment = HorizontalAlignment.Center,
                VerticalAlignment = VerticalAlignment.Center,
            };
            void Show()
            {
                var found = model.Emojis(search.Text).SelectMany(g => g.Emojis).Select(e => e.Emoji).ToList();
                all.ItemsSource = found;
                nothing.Visibility = found.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
            }
            all.Loaded += (_, _) => Show();
            search.TextChanged += (_, _) => Show();
            all.ItemClick += (_, e) => Choose((string)e.ClickedItem);
            content.Children.Add(search);
            content.Children.Add(new Grid { Children = { all, nothing } });
            search.Focus(FocusState.Programmatic);
        };
        quick.Children.Add(more);
        flyout.Content = content;
        flyout.ShowAt(target);
    }

    /// Who reacted with each emoji. Ours can be removed: `remove` runs once the flyout is closed.
    public static void ShowPeople(FrameworkElement target, MessageRow message, Action<string> remove)
    {
        var flyout = new Flyout { Placement = FlyoutPlacementMode.Bottom };
        var list = new StackPanel { Spacing = 10, MinWidth = 180 };
        foreach (var reaction in message.Reactions)
        {
            var row = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 12 };
            row.Children.Add(new TextBlock { Text = reaction.Emoji, FontFamily = EmojiFont, FontSize = 18 });
            row.Children.Add(new TextBlock { Text = string.Join('\n', reaction.Names), VerticalAlignment = VerticalAlignment.Center });
            if (reaction.Mine)
            {
                var button = new Button { Content = Texts.T(TextKey.Remove), VerticalAlignment = VerticalAlignment.Top };
                button.Click += (_, _) =>
                {
                    flyout.Closed += (_, _) => remove(reaction.Emoji);
                    flyout.Hide();
                };
                row.Children.Add(button);
            }
            list.Children.Add(row);
        }
        flyout.Content = new ScrollViewer { Content = list, MaxHeight = 320 };
        flyout.ShowAt(target);
    }

    /// The cells have their own font, so they don't take the one of the grid.
    static Style EmojiCell() => new(typeof(GridViewItem))
    {
        BasedOn = (Style)Application.Current.Resources["DefaultGridViewItemStyle"],
        Setters =
        {
            new Setter(Control.FontFamilyProperty, EmojiFont),
            new Setter(Control.FontSizeProperty, 22.0),
            new Setter(Control.PaddingProperty, new Thickness(0)),
            new Setter(Control.HorizontalContentAlignmentProperty, HorizontalAlignment.Center),
            new Setter(Control.VerticalContentAlignmentProperty, VerticalAlignment.Center),
            new Setter(FrameworkElement.WidthProperty, 38.0),
            new Setter(FrameworkElement.HeightProperty, 38.0),
            new Setter(FrameworkElement.MinWidthProperty, 0.0),
            new Setter(FrameworkElement.MinHeightProperty, 0.0),
            new Setter(FrameworkElement.MarginProperty, new Thickness(0, 0, 2, 2)),
        },
    };

    static Button RoundButton(UIElement content, string name)
    {
        var button = new Button
        {
            Content = content,
            Width = 40,
            Height = 40,
            Padding = new Thickness(0),
            CornerRadius = new CornerRadius(20),
            BorderThickness = new Thickness(0),
            Background = Ui.Transparent,
        };
        ToolTipService.SetToolTip(button, name);
        Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(button, name);
        return button;
    }
}
