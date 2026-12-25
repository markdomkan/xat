using System;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;

namespace Xat.Views;

/// <summary>The round buttons of the row of quick reactions.</summary>
static class EmojiButton
{
    const double IconSize = 14, EmojiSize = 20;

    public static readonly FontFamily Font = new("Segoe UI Emoji");

    public static Button WithEmoji(string emoji, Action onClick) =>
        Create(new TextBlock { Text = emoji, FontFamily = Font, FontSize = EmojiSize }, emoji, onClick);

    public static Button WithIcon(string glyph, string name, Action onClick) =>
        Create(new FontIcon { Glyph = glyph, FontSize = IconSize }, name, onClick);

    static Button Create(UIElement content, string name, Action onClick)
    {
        var button = new Button
        {
            Content = content,
            Style = (Style)Application.Current.Resources["RoundButtonStyle"],
            BorderThickness = new Thickness(0),
            Background = Theme.Transparent,
        };
        button.Click += (_, _) => onClick();
        ToolTipService.SetToolTip(button, name);
        AutomationProperties.SetName(button, name);
        return button;
    }
}
