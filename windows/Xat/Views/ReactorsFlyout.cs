using System;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using uniffi.xat_core;
using Xat.ViewModels;

namespace Xat.Views;

/// <summary>Who reacted to a message with each emoji.</summary>
static class ReactorsFlyout
{
    const double MinWidth = 180, MaxHeight = 320, EmojiSize = 18;

    /// <summary>Ours can be removed: `remove` runs once the flyout is closed.</summary>
    public static void Show(FrameworkElement target, MessageRow message, Action<string> remove)
    {
        var flyout = new Flyout { Placement = FlyoutPlacementMode.Bottom };
        var list = new StackPanel { Spacing = 10, MinWidth = MinWidth };
        foreach (var reaction in message.Reactions)
        {
            var row = RowOf(reaction);
            if (reaction.Mine) row.Children.Add(RemoveButton(flyout, () => remove(reaction.Emoji)));
            list.Children.Add(row);
        }
        flyout.Content = new ScrollViewer { Content = list, MaxHeight = MaxHeight };
        flyout.ShowAt(target);
    }

    static StackPanel RowOf(ReactionItem reaction) => new()
    {
        Orientation = Orientation.Horizontal,
        Spacing = 12,
        Children =
        {
            new TextBlock { Text = reaction.Emoji, FontFamily = EmojiButton.Font, FontSize = EmojiSize },
            new TextBlock { Text = string.Join('\n', reaction.Names), VerticalAlignment = VerticalAlignment.Center },
        },
    };

    static Button RemoveButton(Flyout flyout, Action remove)
    {
        var button = new Button { Content = Texts.T(TextKey.Remove), VerticalAlignment = VerticalAlignment.Top };
        button.Click += (_, _) =>
        {
            flyout.Closed += (_, _) => remove();
            flyout.Hide();
        };
        return button;
    }
}
