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

    /// The most common emojis, and all the others behind the plus button.
    public static void Pick(FrameworkElement target, MainViewModel model, MessageRow message)
    {
        var flyout = new Flyout { Placement = FlyoutPlacementMode.Top };
        void Choose(string emoji)
        {
            flyout.Hide();
            model.React(message, emoji);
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
        var more = RoundButton(new FontIcon { Glyph = "\uE710", FontSize = 14 }, "More emojis");
        more.Click += (_, _) =>
        {
            quick.Children.Remove(more);
            var search = new TextBox { PlaceholderText = "Search emoji" };
            var all = new GridView
            {
                Width = 340,
                Height = 260,
                FontFamily = EmojiFont,
                FontSize = 22,
                SelectionMode = ListViewSelectionMode.None,
                IsItemClickEnabled = true,
            };
            void Show() => all.ItemsSource = model.Emojis(search.Text).SelectMany(g => g.Emojis).Select(e => e.Emoji).ToList();
            Show();
            search.TextChanged += (_, _) => Show();
            all.ItemClick += (_, e) => Choose((string)e.ClickedItem);
            content.Children.Add(search);
            content.Children.Add(all);
            search.Focus(FocusState.Programmatic);
        };
        quick.Children.Add(more);
        flyout.Content = content;
        flyout.ShowAt(target);
    }

    /// Who reacted with each emoji. Ours can be removed.
    public static void ShowPeople(FrameworkElement target, MainViewModel model, MessageRow message)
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
                var remove = new Button { Content = "Remove", VerticalAlignment = VerticalAlignment.Top };
                remove.Click += (_, _) =>
                {
                    flyout.Hide();
                    model.React(message, reaction.Emoji);
                };
                row.Children.Add(remove);
            }
            list.Children.Add(row);
        }
        flyout.Content = new ScrollViewer { Content = list, MaxHeight = 320 };
        flyout.ShowAt(target);
    }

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
